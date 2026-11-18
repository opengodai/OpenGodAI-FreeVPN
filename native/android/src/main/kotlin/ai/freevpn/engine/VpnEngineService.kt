package ai.freevpn.engine

import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.content.Intent
import android.net.VpnService
import android.os.Build
import android.os.ParcelFileDescriptor
import libXray.LibXray
import org.json.JSONObject
import java.util.concurrent.Executors
import java.util.concurrent.ScheduledFuture
import java.util.concurrent.TimeUnit

/** OS TUN -> official Xray-core TUN inbound. No tun2socks binary or second Go runtime. */
class VpnEngineService : VpnService() {
    private val worker = engineWorker
    private var tun: ParcelFileDescriptor? = null
    private var monitor: ScheduledFuture<*>? = null
    private var activeName: String? = null
    private var activeRequest: StartRequest? = null
    private var retry: ScheduledFuture<*>? = null
    private var retryCount = 0
    @Volatile private var stopRequested = false


    override fun onCreate() { super.onCreate(); EngineState.initialize(this) }

    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
        if (intent?.action == ACTION_STOP) {
            stopRequested = true
            PendingStart.request = null
            worker.execute { shutdown("disconnected") }
            return START_NOT_STICKY
        }
        val request = PendingStart.take()
        if (request == null) {
            // Android always-on restarts the service without an Activity or pending in-memory request.
            startForeground(NOTIFICATION_ID, notification("OpenGodAI FreeVPN"))
            stopRequested = false
            worker.execute {
                try {
                    val cached = JSONObject(SecretStore.invoke(this,"get","__vpn_session","").getString("value"))
                    start(StartRequest(cached.getString("config"),cached.getString("name"),cached.getJSONObject("options")))
                } catch (_: Exception) { shutdown("error", "Open OpenGodAI FreeVPN and connect a profile before using always-on VPN.") }
            }
            return START_STICKY
        }
        stopRequested = false
        startForeground(NOTIFICATION_ID, notification(request.profileName))
        worker.execute { start(request) }
        return START_STICKY
    }

    private fun start(request: StartRequest) {
        if (stopRequested) { shutdown("disconnected"); return }
        if (tun != null) {
            EngineState.emit("connected", profileName = activeName)
            return
        }
        EngineState.generation = android.os.SystemClock.elapsedRealtimeNanos()
        EngineState.failure = emptyMap()
        val inbound = JSONObject(request.configJson).optJSONArray("inbounds")
        EngineState.statsPort = (0 until (inbound?.length() ?: 0)).map { inbound!!.getJSONObject(it) }
            .firstOrNull { it.optString("tag") == "ai-free-vpn-stats-in" }?.optInt("port")
        activeRequest = request

        retryCount = 0
        activeName = request.profileName
        EngineState.emit("connecting", profileName = activeName)
        var stage="SESSION"
        try {
            SecretStore.invoke(this,"set","__vpn_session", JSONObject().put("config",request.configJson)
                .put("name",request.profileName).put("options",request.options).toString())
            stage="DIALER"
            XrayNative.bind(this)

            // The platform owns routes and DNS. Core receives a borrowed fd and duplicates it.
            stage="TUN"
            val builder = Builder().setSession("OpenGodAI FreeVPN — ${request.profileName}")
                .setMtu(request.options.optInt("mtu",1500)).addAddress("172.19.0.1", 30)
                .addAddress("fd66:6169:6672::1", 126)
                .addRoute("0.0.0.0", 0).addRoute("::", 0)
                .addDnsServer("1.1.1.1").addDnsServer("2606:4700:4700::1111")
            if (Build.VERSION.SDK_INT >= 29) builder.setMetered(false)
            tun = builder.establish() ?: error("VPN permission was not granted.")
            // Bootstrap DNS for the core uses a protected socket; device DNS still enters TUN.
            stage="DNS"
            LibXray.setDNS(XrayNative.protector, "1.1.1.1:53")
            stage="ASSETS"
            val assetDirectory = XrayNative.assets(this)
            stage="CONFIG"
            val config = XrayNative.configForTunnel(request.configJson, tun!!.fd, assetDirectory, request.options)
            stage="CORE_START"
            XrayNative.invoke("runXray", JSONObject().put("xrayJson", config))
            stage="CORE_STATE"
            check(XrayNative.invoke("getXrayState").optBoolean("running")) { "Xray did not start." }
            EngineState.emit("connected", profileName = activeName)
            monitor = worker.scheduleWithFixedDelay({
                try {
                    if (!XrayNative.invoke("getXrayState").optBoolean("running")) {
                        reconnect()
                    }
                } catch (_: Exception) { reconnect() }
            }, 2, 2, TimeUnit.SECONDS)
        } catch (failure: Exception) {
            EngineState.failure=mapOf("stage" to stage,"type" to failure.javaClass.simpleName,"androidSdk" to Build.VERSION.SDK_INT)
            shutdown("error", "E_ANDROID_$stage")
        }
    }

    private fun reconnect() {
        monitor?.cancel(false)
        monitor = null
        val request = activeRequest
        if (stopRequested || request == null) { shutdown("disconnected"); return }
        if (!request.options.optBoolean("autoReconnect", true) || retryCount >= 8) {
            shutdown("error", "The VPN engine stopped. Reconnect or enable Android's always-on VPN blocking.")
            return
        }
        try { XrayNative.invoke("stopXray") } catch (_: Exception) { }
        EngineState.emit("reconnecting", profileName = activeName)
        val delay = minOf(30L, 1L shl retryCount++)
        retry = worker.schedule({
            if (stopRequested || tun == null) { shutdown("disconnected"); return@schedule }
            try {
                val config = XrayNative.configForTunnel(request.configJson, tun!!.fd, XrayNative.assets(this), request.options)
                XrayNative.invoke("runXray", JSONObject().put("xrayJson",config))
                check(XrayNative.invoke("getXrayState").optBoolean("running"))
                EngineState.generation = android.os.SystemClock.elapsedRealtimeNanos()
                EngineState.emit("connected",profileName=activeName)
                monitor = worker.scheduleWithFixedDelay({
                    try { if (!XrayNative.invoke("getXrayState").optBoolean("running")) reconnect() }
                    catch (_: Exception) { reconnect() }
                },2,2,TimeUnit.SECONDS)
            } catch (_: Exception) { reconnect() }
        },delay,TimeUnit.SECONDS)
    }

    private fun shutdown(finalState: String, error: String? = null) {
        sendBroadcast(Intent(VirtualBrowserActivity.CLOSE).setPackage(packageName))
        retry?.cancel(false)
        retry = null
        activeRequest = null
        if (stopRequested) try { SecretStore.invoke(this,"delete","__vpn_session","") } catch (_: Exception) { }

        monitor?.cancel(false)
        monitor = null
        if (tun != null) EngineState.emit("disconnecting", profileName = activeName)
        try { XrayNative.invoke("stopXray") } catch (_: Exception) { }
        LibXray.resetDNS()
        try { tun?.close() } catch (_: Exception) { }
        tun = null
        activeName = null
        EngineState.statsPort = null
        EngineState.emit(finalState, error)
        stopForeground(STOP_FOREGROUND_REMOVE)
        stopSelf()
    }

    override fun onRevoke() {
        stopRequested = true
        worker.execute { shutdown("error", "VPN permission was revoked by Android.") }
    }

    override fun onDestroy() {
        stopRequested = true
        retry?.cancel(false)
        worker.execute {
            monitor?.cancel(false)
            val ownsEngine = XrayNative.isBoundTo(this)
            if (ownsEngine) {
                try { XrayNative.invoke("stopXray") } catch (_: Exception) { }
                LibXray.resetDNS()
            }
            try { tun?.close() } catch (_: Exception) { }
            tun = null
            XrayNative.unbind(this)
            if (ownsEngine && EngineState.value["state"] != "error") EngineState.emit("disconnected")
        }
        super.onDestroy()
    }

    private fun notification(name: String): Notification {
        val manager = getSystemService(NotificationManager::class.java)
        if (Build.VERSION.SDK_INT >= 26) {
            manager.createNotificationChannel(NotificationChannel(CHANNEL, Localized.text(this,"VPN 连接"), NotificationManager.IMPORTANCE_LOW))
        }
        val disconnect = PendingIntent.getService(this, 0,
            Intent(this, VpnEngineService::class.java).setAction(ACTION_STOP),
            PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE)
        val b = if (Build.VERSION.SDK_INT >= 26) Notification.Builder(this, CHANNEL) else Notification.Builder(this)
        val open = packageManager.getLaunchIntentForPackage(packageName)?.let {
            PendingIntent.getActivity(this,1,it,PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE)
        }
        return b.setContentIntent(open).setSmallIcon(R.drawable.ic_vpn_status).setContentTitle("OpenGodAI FreeVPN")
            .setContentText(name.take(80)).setOngoing(true)
            .addAction(Notification.Action.Builder(null, Localized.text(this,"断开连接"), disconnect).build()).build()
    }

    companion object {
        // Serialize teardown and startup across service instances sharing one Go runtime.
        private val engineWorker = Executors.newSingleThreadScheduledExecutor()
        const val ACTION_STOP = "ai.freevpn.engine.STOP"
        private const val CHANNEL = "ai_freevpn_connection"
        private const val NOTIFICATION_ID = 6137
    }
}

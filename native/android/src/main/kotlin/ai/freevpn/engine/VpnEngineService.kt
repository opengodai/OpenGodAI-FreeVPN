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
    @Volatile private var appliedBypass: List<String> = emptyList()
    private var tun: ParcelFileDescriptor? = null
    private var monitor: ScheduledFuture<*>? = null
    private var activeName: String? = null
    private var activeRequest: StartRequest? = null
    private var retry: ScheduledFuture<*>? = null
    private var retryCount = 0
    private var lineCheck: ScheduledFuture<*>? = null
    private var silentCount = 0
    private var silenceShown = false
    @Volatile private var stopRequested = false
    private var activeTicket = 0L
    @Volatile private var serviceStartId = 0


    override fun onCreate() {
        super.onCreate()
        current=java.lang.ref.WeakReference(this)
        EngineState.initialize(this)
    }

    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
        serviceStartId=startId
        if (intent?.action == ACTION_STOP) {
            val ticket = if (intent.hasExtra(TICKET)) intent.getLongExtra(TICKET,0) else PendingStart.cancel()
            if (!PendingStart.current(ticket)) return START_STICKY
            stopRequested = true
            EngineState.emit("disconnecting")
            worker.execute { if (PendingStart.current(ticket)) shutdown("disconnected") }
            return START_NOT_STICKY
        }
        startForeground(NOTIFICATION_ID, notification("OpenGodAI FreeVPN"))
        if (intent?.action == ACTION_START) {
            val ticket = intent.getLongExtra(TICKET,0)
            val request = PendingStart.take(ticket)
            if (request == null) {
                // A canceled explicit request must never revive the recovery session.
                worker.execute { if (tun == null && EngineState.value["state"] !in VpnControlProvider.ACTIVE) stopSelfResult(startId) }
                return START_NOT_STICKY
            }
            stopRequested=false
            startForeground(NOTIFICATION_ID,notification(request.profileName))
            worker.execute { start(request,ticket) }
            return START_STICKY
        } else {
            // Android always-on restarts the service without an Activity or pending in-memory request.
            if (EngineState.value["state"] in VpnControlProvider.ACTIVE) return START_STICKY
            val ticket = PendingStart.cancel { EngineState.emit("connecting") }
            stopRequested = false
            worker.execute {
                try {
                    if (!PendingStart.current(ticket)) return@execute
                    val cached = JSONObject(SecretStore.invoke(this,"get","__vpn_session","").getString("value"))
                    val options=cached.getJSONObject("options")
                    check(options.optBoolean("autoReconnect",true) || (Build.VERSION.SDK_INT>=29 && isAlwaysOn))
                    start(StartRequest(cached.getString("config"),cached.getString("name"),options),ticket)
                } catch (_: Exception) { if (PendingStart.current(ticket)) shutdown("error", "E_ANDROID_RECOVERY") }
            }
            return START_STICKY
        }
    }

    private fun start(request: StartRequest, ticket: Long) {
        if (stopRequested || !PendingStart.current(ticket)) return
        if (tun != null) {
            PendingStart.whileCurrent(ticket) { EngineState.emit("connected", profileName = activeName) }
            return
        }
        EngineState.generation = android.os.SystemClock.elapsedRealtimeNanos()
        activeTicket=ticket
        EngineState.failure = emptyMap()
        val inbound = JSONObject(request.configJson).optJSONArray("inbounds")
        EngineState.statsPort = (0 until (inbound?.length() ?: 0)).map { inbound!!.getJSONObject(it) }
            .firstOrNull { it.optString("tag") == "ai-free-vpn-stats-in" }?.optInt("port")
        activeRequest = request

        retryCount = 0
        silentCount = 0
        silenceShown = false
        activeName = request.profileName
        if (!PendingStart.whileCurrent(ticket) { EngineState.emit("connecting", profileName = activeName) }) return
        var stage="SESSION"
        try {
            if (!PendingStart.whileCurrent(ticket) {
                SecretStore.invoke(this,"set","__vpn_session", JSONObject().put("config",request.configJson)
                    .put("name",request.profileName).put("options",request.options).toString())
            }) return
            stage="DIALER"
            XrayNative.bind(this)

            // The platform owns routes and DNS. Core receives a borrowed fd and duplicates it.
            stage="TUN"
            val managedDns = XrayNative.usesManagedDns(JSONObject(request.configJson), request.options)
            val builder = Builder().setSession("OpenGodAI FreeVPN — ${request.profileName}")
                .setMtu(request.options.optInt("mtu",1500)).addAddress("172.19.0.1", 30)
                .addAddress("fd66:6169:6672::1", 126)
                .addRoute("0.0.0.0", 0).addRoute("::", 0)
                .addDnsServer(if (managedDns) XrayNative.MANAGED_DNS_V4 else "1.1.1.1")
                .addDnsServer(if (managedDns) XrayNative.MANAGED_DNS_V6 else "2606:4700:4700::1111")
            val accepted = mutableListOf<String>()
            if (request.options.optBoolean("financeBypass", false)) {
                fun packages(key: String): Set<String> {
                    val items = request.options.optJSONArray(key) ?: return emptySet()
                    return (0 until items.length()).map { items.getString(it) }.toSet()
                }
                val bypass = (FinancePackages.known.toSet() + packages("bypassAdd")) - packages("bypassRemove")
                for (pkg in bypass) {
                    try {
                        builder.addDisallowedApplication(pkg)
                        accepted.add(pkg)
                    } catch (_: android.content.pm.PackageManager.NameNotFoundException) {
                        // A future connection will include newly installed catalog entries.
                    }
                }
            }
            if (Build.VERSION.SDK_INT >= 29) builder.setMetered(false)
            tun = builder.establish() ?: error("VPN permission was not granted.")
            appliedBypass = accepted.sorted()
            // Bootstrap DNS for the core uses a protected socket; device DNS still enters TUN.
            stage="DNS"
            LibXray.setDNS(XrayNative.protector, "1.1.1.1:53")
            stage="ASSETS"
            val assetDirectory = XrayNative.assetsForConfig(this, JSONObject(request.configJson))
            stage="CONFIG"
            val config = XrayNative.configForTunnel(request.configJson, tun!!.fd, assetDirectory, request.options)
            stage="CORE_START"
            XrayNative.invoke("runXray", JSONObject().put("xrayJson", config))
            stage="CORE_STATE"
            check(XrayNative.invoke("getXrayState").optBoolean("running")) { "Xray did not start." }
            if (stopRequested || !PendingStart.current(ticket)) { shutdown("disconnected"); return }
            if (!PendingStart.whileCurrent(ticket) { EngineState.emit("connected", profileName = activeName) }) {
                shutdown("disconnected"); return
            }
            watchCore()
        } catch (failure: Exception) {
            EngineState.failure=mapOf("stage" to stage,"type" to failure.javaClass.simpleName,"androidSdk" to Build.VERSION.SDK_INT)
            shutdown("error", "E_ANDROID_$stage")
        }
    }

    private fun watchCore() {
        monitor = worker.scheduleWithFixedDelay({
            try { if (!XrayNative.invoke("getXrayState").optBoolean("running")) reconnect() }
            catch (_: Exception) { reconnect() }
        }, 2, 2, TimeUnit.SECONDS)
        watchLine()
    }

    /**
     * A line can die while the core keeps running. Ask through the tunnel once a minute while the
     * screen is on, and replace only the core when nothing answers twice: the TUN stays open, so
     * no traffic leaves outside the VPN. Without automatic reconnection the person decides, so the
     * silence is only named. Requests wait on their own thread, never on [worker].
     */
    private fun watchLine() {
        lineCheck?.cancel(false)
        lineCheck = null
        val options = activeRequest?.options ?: return
        val recovers = options.optBoolean("autoReconnect", true) || options.optBoolean("automatic", false)
        val ticket = activeTicket
        val generation = EngineState.generation
        val pause = longArrayOf(60, 60, 120, 300)[minOf(silentCount, 3)]
        lineCheck = lineWorker.schedule({
            val interactive = getSystemService(android.os.PowerManager::class.java).isInteractive
            val silent = interactive && !lineAnswers() && !lineAnswers()
            worker.execute {
                if (!stopRequested && PendingStart.current(ticket) && tun != null && monitor != null &&
                    EngineState.generation == generation) {
                    if (silent && recovers) { silentCount++; reconnect(renew = true) }
                    else {
                        if (interactive && silent != silenceShown) {
                            silenceShown = silent
                            PendingStart.whileCurrent(ticket) {
                                EngineState.emit("connected", if (silent) "E_ANDROID_LINE_SILENT" else null, activeName)
                            }
                        }
                        if (interactive && !silent) silentCount = 0
                        watchLine()
                    }
                }
            }
        }, pause, TimeUnit.SECONDS)
    }

    /** Any HTTP status from either service is an answer; no body is read. */
    private fun lineAnswers(): Boolean =
        listOf("https://speed.cloudflare.com/__down?bytes=0", "https://github.com/").any { address ->
            try {
                val connection = java.net.URL(address).openConnection() as java.net.HttpURLConnection
                try {
                    connection.requestMethod = "HEAD"
                    connection.connectTimeout = 6000
                    connection.readTimeout = 6000
                    connection.instanceFollowRedirects = false
                    connection.useCaches = false
                    connection.responseCode > 0
                } finally { connection.disconnect() }
            } catch (_: Exception) { false }
        }

    /** With [renew] the running core is replaced at once and the crash budget is left alone. */
    private fun reconnect(renew: Boolean = false) {
        monitor?.cancel(false)
        monitor = null
        lineCheck?.cancel(false)
        lineCheck = null
        val request = activeRequest
        if (stopRequested || !PendingStart.current(activeTicket) || request == null) { shutdown("disconnected"); return }
        if (!renew && (!request.options.optBoolean("autoReconnect", true) || retryCount >= 8)) {
            shutdown("error", "E_ANDROID_STOPPED")
            return
        }
        try { XrayNative.invoke("stopXray") } catch (_: Exception) { }
        if (!PendingStart.whileCurrent(activeTicket) { EngineState.emit("reconnecting", profileName = activeName) }) {
            shutdown("disconnected"); return
        }
        val delay = if (renew) 0L else minOf(30L, 1L shl retryCount++)
        retry = worker.schedule({
            if (stopRequested || !PendingStart.current(activeTicket) || tun == null) { shutdown("disconnected"); return@schedule }
            try {
                val config = XrayNative.configForTunnel(request.configJson, tun!!.fd, XrayNative.assetsForConfig(this, JSONObject(request.configJson)), request.options)
                XrayNative.invoke("runXray", JSONObject().put("xrayJson",config))
                check(XrayNative.invoke("getXrayState").optBoolean("running"))
                if (stopRequested || !PendingStart.current(activeTicket)) { shutdown("disconnected"); return@schedule }
                EngineState.generation = android.os.SystemClock.elapsedRealtimeNanos()
                if (!PendingStart.whileCurrent(activeTicket) { EngineState.emit("connected",profileName=activeName) }) {
                    shutdown("disconnected"); return@schedule
                }
                silenceShown = false
                watchCore()
            } catch (_: Exception) { reconnect() }
        },delay,TimeUnit.SECONDS)
    }

    private fun shutdown(finalState: String, error: String? = null) {
        val completedStartId=serviceStartId
        sendBroadcast(Intent(VirtualBrowserActivity.CLOSE).setPackage(packageName))
        retry?.cancel(false)
        retry = null
        lineCheck?.cancel(false)
        lineCheck = null
        appliedBypass = emptyList()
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
        stopSelfResult(completedStartId)
    }

    override fun onRevoke() {
        PendingStart.cancel()
        stopRequested = true
        worker.execute { shutdown("error", "E_ANDROID_REVOKED") }
    }

    override fun onDestroy() {
        if (current.get() === this) current.clear()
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
        @Volatile private var current=java.lang.ref.WeakReference<VpnEngineService>(null)
        fun currentBypass(): List<String> = current.get()?.appliedBypass.orEmpty()
        fun refreshNotificationLanguage() {
            android.os.Handler(android.os.Looper.getMainLooper()).post {
                val service=current.get() ?: return@post
                val state=EngineState.value
                if (!service.stopRequested && state["state"] in VpnControlProvider.ACTIVE) {
                    val name=state["profileName"] as? String ?: "OpenGodAI FreeVPN"
                    service.getSystemService(NotificationManager::class.java).notify(NOTIFICATION_ID,service.notification(name))
                }
            }
        }
        // Serialize teardown and startup across service instances sharing one Go runtime.
        private val engineWorker = Executors.newSingleThreadScheduledExecutor()
        private val lineWorker = Executors.newSingleThreadScheduledExecutor()
        const val ACTION_STOP = "ai.freevpn.engine.STOP"
        const val ACTION_START = "ai.freevpn.engine.START"
        const val TICKET = "requestTicket"
        private const val CHANNEL = "ai_freevpn_connection"
        private const val NOTIFICATION_ID = 6137
    }
}

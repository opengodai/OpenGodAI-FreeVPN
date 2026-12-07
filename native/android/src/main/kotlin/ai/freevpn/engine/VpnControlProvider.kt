package ai.freevpn.engine

import android.content.ContentProvider
import android.content.ContentValues
import android.content.Context
import android.content.Intent
import android.database.Cursor
import android.net.Uri
import android.os.Binder
import android.os.Build
import android.os.Bundle
import android.os.ParcelFileDescriptor
import android.os.Process
import org.json.JSONArray
import org.json.JSONObject

/** Private same-UID RPC endpoint. Core calls and VPN admission stay in :vpn_engine. */
class VpnControlProvider : ContentProvider() {
    private val admission = Any()
    private var newestCommand = 0L
    override fun onCreate(): Boolean {
        val owner = context ?: return false
        EngineState.initialize(owner)
        EngineState.emit("disconnected")
        EngineState.listener = { owner.contentResolver.notifyChange(uri(owner), null) }
        return true
    }

    override fun call(method: String, arg: String?, extras: Bundle?): Bundle {
        check(Binder.getCallingUid() == Process.myUid()) { "E_ANDROID_CALLER" }
        return try { dispatch(method,extras) }
        catch (failure: Exception) {
            val message=failure.message?.takeIf { Regex("^E_[A-Z0-9_]{1,40}$").matches(it) }
                ?: if (method == "validate") "E_ANDROID_CONFIG" else "E_ANDROID_SERVICE"
            Bundle().apply { putString("error",message) }
        }
    }

    private fun admit(order: Long) {
        check(order > newestCommand) { "E_ANDROID_SUPERSEDED" }
        newestCommand=order
    }

    private fun dispatch(method: String, extras: Bundle?): Bundle {
        val owner = context ?: error("E_ANDROID_SERVICE")
        return when (method) {
            "bypass" -> reply(JSONObject().put("packages", JSONArray(VpnEngineService.currentBypass())))
            "state" -> reply(JSONObject(EngineState.value))
            "version" -> reply(JSONObject().put("version", XrayNative.invoke("xrayVersion").optString("version","unknown")))
            "language" -> {
                Localized.setProcessLanguage(readRequest(extras).getString("language"))
                VpnEngineService.refreshNotificationLanguage()
                reply(JSONObject())
            }
            "start", "validate" -> {
                val order=extras?.getLong("order") ?: 0
                val fence = if (method == "start") synchronized(admission) {
                    admit(order)
                    PendingStart.revision()
                } else 0L
                val payload = readRequest(extras)
                synchronized(admission) {
                    if (method == "start") check(order == newestCommand && PendingStart.current(fence)) { "E_ANDROID_SUPERSEDED" }
                    check(EngineState.value["state"] !in ACTIVE) { "E_ANDROID_BUSY" }
                    val config = payload.getString("config")
                    require(config.toByteArray().size <= MAX_CONFIG) { "E_ANDROID_CONFIG_SIZE" }
                    val root = JSONObject(config)
                    require(root.optJSONArray("outbounds")?.length()?.let { it > 0 } == true) { "E_ANDROID_CONFIG" }
                    if (method == "validate") {
                        root.put("log",JSONObject().put("loglevel","none"))
                        root.put("inbounds", JSONArray())
                        root.put("env",JSONObject().put("xray.location.asset",XrayNative.assetsForConfig(owner,root)))
                        XrayNative.invoke("testXray",JSONObject().put("xrayJson",root.toString()))
                        reply(JSONObject())
                    } else {
                        check(MobileEngine.permissionIntent(owner) == null) { "E_ANDROID_PERMISSION" }
                        val options = payload.getJSONObject("options")
                        require(options.toString().toByteArray().size <= 65536) { "E_ANDROID_CONFIG_SIZE" }
                        val name = payload.getString("name").take(80)
                        check(PendingStart.submit(fence,StartRequest(config,name,options)) { ticket ->
                            EngineState.failure=emptyMap()
                            EngineState.emit("connecting",profileName=name)
                            try {
                                val intent = Intent(owner,VpnEngineService::class.java)
                                    .setAction(VpnEngineService.ACTION_START).putExtra(VpnEngineService.TICKET,ticket)
                                if (Build.VERSION.SDK_INT >= 26) owner.startForegroundService(intent) else owner.startService(intent)
                            } catch (_: Exception) {
                                PendingStart.cancel()
                                EngineState.emit("error","E_ANDROID_SERVICE")
                                throw IllegalStateException("E_ANDROID_SERVICE")
                            }
                        }) { "E_ANDROID_SUPERSEDED" }
                        reply(JSONObject(EngineState.value))
                    }
                }
            }
            "stop" -> synchronized(admission) {
                admit(extras?.getLong("order") ?: 0)
                val ticket = PendingStart.cancel()
                // Clearing the encrypted recovery session also prevents an old sticky restart.
                try { SecretStore.invoke(owner,"delete","__vpn_session","") }
                finally {
                    // Recovery-file failure must never prevent closing the live tunnel.
                    if (EngineState.value["state"] in ACTIVE) {
                        EngineState.emit("disconnecting")
                        owner.startService(Intent(owner,VpnEngineService::class.java)
                            .setAction(VpnEngineService.ACTION_STOP).putExtra(VpnEngineService.TICKET,ticket))
                    } else EngineState.emit("disconnected")
                }
                reply(JSONObject(EngineState.value))
            }
            else -> throw IllegalArgumentException("E_ANDROID_COMMAND")
        }
    }

    @Suppress("DEPRECATION")
    private fun readRequest(extras: Bundle?): JSONObject {
        val fd = extras?.getParcelable<ParcelFileDescriptor>("input") ?: error("E_ANDROID_INPUT")
        val bytes = ParcelFileDescriptor.AutoCloseInputStream(fd).use { stream ->
            val output = java.io.ByteArrayOutputStream()
            val buffer = ByteArray(16384)
            while (true) {
                val n = stream.read(buffer)
                if (n < 0) break
                require(output.size() <= MAX_WIRE - n) { "E_ANDROID_CONFIG_SIZE" }
                output.write(buffer,0,n)
            }
            output.toByteArray()
        }
        return try { JSONObject(String(bytes,Charsets.UTF_8)) } finally { bytes.fill(0) }
    }

    private fun reply(value: JSONObject) = Bundle().apply { putString("result",value.toString()) }
    override fun query(uri: Uri, p: Array<out String>?, s: String?, a: Array<out String>?, o: String?): Cursor? = null
    override fun getType(uri: Uri): String? = null
    override fun insert(uri: Uri, values: ContentValues?): Uri? = throw UnsupportedOperationException()
    override fun delete(uri: Uri, selection: String?, args: Array<out String>?): Int = throw UnsupportedOperationException()
    override fun update(uri: Uri, values: ContentValues?, selection: String?, args: Array<out String>?): Int = throw UnsupportedOperationException()

    companion object {
        const val MAX_CONFIG = 8*1024*1024
        const val MAX_WIRE = 18*1024*1024
        val ACTIVE = setOf("connecting","connected","reconnecting","disconnecting")
        fun uri(context: Context): Uri = Uri.parse("content://${context.packageName}.vpn.control/runtime")
    }
}

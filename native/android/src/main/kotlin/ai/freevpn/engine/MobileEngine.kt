package ai.freevpn.engine

import android.content.Context
import android.content.Intent
import android.net.VpnService
import android.os.Build
import org.json.JSONObject

/** Host-neutral API: a Tauri plugin can call these methods without loading another Go runtime. */
object MobileEngine {
    /** Host presents this intent with Android's Activity Result API before calling start. */
    @JvmStatic fun permissionIntent(context: Context): Intent? = VpnService.prepare(context)

    @JvmStatic fun start(context: Context, configJson: String, profileName: String, networkOptions: String = "{}"): String {
        check(permissionIntent(context) == null) { "E_ANDROID_PERMISSION" }
        check(EngineState.value["state"] !in listOf("connecting", "connected", "reconnecting", "disconnecting")) {
            "Stop the current VPN before starting another profile."
        }
        require(configJson.toByteArray().size <= 8 * 1024 * 1024) { "Configuration is too large." }
        require(JSONObject(configJson).optJSONArray("outbounds")?.length()?.let { it > 0 } == true) {
            "A valid Xray configuration is required."
        }
        PendingStart.request = StartRequest(configJson, profileName.take(80), JSONObject(networkOptions))
        EngineState.emit("connecting", profileName = profileName.take(80))
        try {
            val intent = Intent(context.applicationContext, VpnEngineService::class.java)
            if (Build.VERSION.SDK_INT >= 26) context.startForegroundService(intent) else context.startService(intent)
        } catch (e: Exception) {
            PendingStart.request = null
            EngineState.failure=mapOf("stage" to "SERVICE","type" to e.javaClass.simpleName,"androidSdk" to Build.VERSION.SDK_INT)
            EngineState.emit("error", "E_ANDROID_SERVICE")
            throw IllegalStateException("E_ANDROID_SERVICE", e)
        }
        return status()
    }

    @JvmStatic fun stop(context: Context): String {
        PendingStart.request = null
        if (EngineState.value["state"] in listOf("connecting", "connected", "reconnecting", "disconnecting")) {
            context.startService(Intent(context.applicationContext, VpnEngineService::class.java)
                .setAction(VpnEngineService.ACTION_STOP))
        } else EngineState.emit("disconnected")
        return status()
    }

    @JvmStatic fun status(): String = JSONObject(EngineState.value).toString()
    @JvmStatic fun version(): String = XrayNative.invoke("xrayVersion").optString("version", "unknown")
    /** Invoke callback on the Android main thread; clear with null when host is destroyed. */
    @JvmStatic fun setStatusListener(listener: EngineStatusListener?) {
        EngineState.listener = listener?.let { callback -> { state -> callback.onStatus(JSONObject(state).toString()) } }
        listener?.onStatus(status())
    }
}

fun interface EngineStatusListener { fun onStatus(json: String) }

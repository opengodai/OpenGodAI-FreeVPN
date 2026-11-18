package ai.freevpn.engine

import android.os.Handler
import android.os.Looper

/** Shared only within this app process. Never contains configuration or credentials. */
internal object EngineState {
    private val main = Handler(Looper.getMainLooper())
    private var statusFile: java.io.File? = null
    @Synchronized fun initialize(context: android.content.Context) { statusFile = java.io.File(context.filesDir, "ai-vpn-status.json") }
    @Volatile var value: Map<String, Any> = mapOf("state" to "disconnected")
        private set
    @Volatile var listener: ((Map<String, Any>) -> Unit)? = null

    @Volatile var statsPort: Int? = null
    @Volatile var generation: Long = 0
    @Volatile var failure: Map<String, Any> = emptyMap()

    @Synchronized fun emit(state: String, error: String? = null, profileName: String? = null) {
        val next = mutableMapOf<String, Any>("state" to state)
        statsPort?.let { next["statsPort"] = it }
        next["generation"] = generation
        error?.let { next["error"] = it; next["diagnostics"]=failure }
        profileName?.let { next["profileName"] = it }
        statusFile?.let { file ->
            next["statusFile"] = file.path
            val atomic = android.util.AtomicFile(file)
            try {
                val output=atomic.startWrite()
                try { output.write(org.json.JSONObject(next).toString().toByteArray());atomic.finishWrite(output) }
                catch(error:Exception){atomic.failWrite(output);throw error}
            } catch(_:Exception){ next["error"]="Could not persist VPN lifecycle state." }
        }
        value = next.toMap()

        main.post { listener?.invoke(next) }
    }
}

internal data class StartRequest(val configJson: String, val profileName: String, val options: org.json.JSONObject)

/** Avoids both persisting secrets and Android's Binder transaction size limit. */
internal object PendingStart {
    @Volatile var request: StartRequest? = null
    @Synchronized fun take(): StartRequest? = request.also { request = null }
}

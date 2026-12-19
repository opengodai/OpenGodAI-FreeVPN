package ai.freevpn.engine

import android.os.Handler
import android.os.Looper

/** Latest lifecycle only; the UI alone writes the private status journal. */
internal object EngineState {
    private val main = Handler(Looper.getMainLooper())
    private var statusFile: java.io.File? = null
    @Synchronized fun initialize(context: android.content.Context, persist: Boolean = false) {
        statusFile = if (persist) java.io.File(context.filesDir, "ai-vpn-status.json") else null
    }
    private val instance = android.os.SystemClock.elapsedRealtimeNanos()
    private var emission = 0L
    private var remoteInstance = 0L
    private var remoteEmission = 0L
    // A failed initial write must not resurrect an older process's journal.
    private val journalNonce by lazy { java.util.UUID.randomUUID().toString() }
    private var publication = 0L
    private val errorCode = Regex("^E_[A-Z0-9_]{1,40}$")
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
        next["enginePid"] = android.os.Process.myPid()
        next["instance"] = instance
        next["revision"] = PendingStart.revision()
        // One command can emit connecting, connected and multiple recovery transitions.
        if (statusFile == null) next["emission"] = ++emission
        error?.let { next["error"] = it; next["diagnostics"]=failure }
        profileName?.let { next["profileName"] = it }
        publish(next)
    }

    @Synchronized fun accept(remote: org.json.JSONObject) {
        require(remote.toString().toByteArray().size <= 16384)
        val epoch = remote.getLong("instance")
        val sequence = remote.getLong("emission")
        require(sequence > 0)
        if (epoch < remoteInstance || (epoch == remoteInstance && sequence < remoteEmission)) return
        val state = remote.getString("state")
        require(state in setOf("disconnected","connecting","connected","reconnecting","disconnecting","error"))
        val next = mutableMapOf<String,Any>("state" to state,"instance" to epoch,"revision" to remote.getLong("revision"),
            "enginePid" to remote.getInt("enginePid"),"generation" to remote.optLong("generation"))
        if (remote.has("statsPort")) {
            val port = remote.getInt("statsPort")
            require(port in 1024..65535)
            next["statsPort"] = port
        }
        if (remote.has("error")) next["error"] = remote.getString("error").take(256)
        if (remote.has("profileName")) next["profileName"] = remote.getString("profileName").take(80)
        remoteInstance = epoch
        remoteEmission = sequence
        publish(next)
    }

    // The statistics reader needs only the live state. Keep labels, diagnostics,
    // process metadata and the private file path out of the on-disk payload.
    private fun journal(next: Map<String, Any>): ByteArray {
        val data = org.json.JSONObject()
        for (key in listOf("state", "generation", "statsPort", "publication", "nonce")) {
            next[key]?.let { data.put(key, it) }
        }
        (next["error"] as? String)?.takeIf { errorCode.matches(it) }?.let { data.put("error", it) }
        return data.toString().toByteArray()
    }

    private fun publish(next: MutableMap<String,Any>) {
        statusFile?.let { file ->
            next["statusFile"] = file.path
            next["nonce"] = journalNonce
            next["publication"] = publication
            val unchanged = next == value
            if (!unchanged) next["publication"] = ++publication
            val bytes = journal(next)
            try {
                // A repeated sample can still repair a missing or damaged journal.
                if (unchanged && file.length() == bytes.size.toLong() && file.readBytes().contentEquals(bytes)) return
                val atomic = android.util.AtomicFile(file)
                val output=atomic.startWrite()
                try { output.write(bytes);atomic.finishWrite(output) }
                catch(error:Exception){atomic.failWrite(output);throw error}
                if (unchanged) return
            } catch(_:Exception){
                if (unchanged) next["publication"] = ++publication
                next["error"]="Could not persist VPN lifecycle state."
            }
        }
        value = next.toMap()

        val snapshot = value
        main.post { listener?.invoke(snapshot) }
    }
}

internal data class StartRequest(val configJson: String, val profileName: String, val options: org.json.JSONObject)

/** Engine-process admission tickets invalidate queued work when Stop is accepted. */
internal object PendingStart {
    @Volatile private var ticket = android.os.SystemClock.elapsedRealtimeNanos()
    private var request: StartRequest? = null
    @Synchronized fun submit(expected: Long, value: StartRequest, action: (Long) -> Unit): Boolean {
        if (expected != ticket) return false
        ticket++
        request=value
        action(ticket)
        return true
    }
    @Synchronized fun cancel(action: ((Long) -> Unit)? = null): Long {
        ticket++
        request=null
        action?.invoke(ticket)
        return ticket
    }
    fun revision(): Long = ticket
    @Synchronized fun current(value: Long): Boolean = value == ticket
    @Synchronized fun whileCurrent(value: Long, action: () -> Unit): Boolean {
        if (value != ticket) return false
        action()
        return true
    }
    @Synchronized fun take(value: Long): StartRequest? = if (value == ticket) request.also { request=null } else null
}

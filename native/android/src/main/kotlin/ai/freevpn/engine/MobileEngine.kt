package ai.freevpn.engine

import android.content.Context
import android.content.Intent
import android.net.VpnService
import android.os.Bundle
import android.os.Handler
import android.os.Looper
import android.os.ParcelFileDescriptor
import org.json.JSONObject
import java.util.concurrent.ArrayBlockingQueue
import java.util.concurrent.Executors
import java.util.concurrent.ThreadPoolExecutor
import java.util.concurrent.TimeUnit
import java.util.concurrent.atomic.AtomicBoolean

/** UI-side control; only the engine process loads the protocol runtime. */
object MobileEngine {
    private val rpc = ThreadPoolExecutor(2,2,30,TimeUnit.SECONDS,ArrayBlockingQueue(8))
    private val pipes = ThreadPoolExecutor(1,1,30,TimeUnit.SECONDS,ArrayBlockingQueue(2))
    private val monitor = Executors.newSingleThreadScheduledExecutor()
    private var epoch = 0L
    private val refreshing = AtomicBoolean()
    @Volatile private var owner: Context? = null

    @Synchronized @JvmStatic fun initialize(context: Context) {
        if (owner != null) return
        val app = context.applicationContext
        owner = app
        EngineState.initialize(app,persist=true)
        // An on-disk status never proves that a previous process is still alive.
        EngineState.emit("disconnected")
        app.contentResolver.registerContentObserver(VpnControlProvider.uri(app),false,
            object : android.database.ContentObserver(Handler(Looper.getMainLooper())) {
                override fun onChange(selfChange: Boolean) { refresh() }
            })
        monitor.scheduleWithFixedDelay({ refresh() },0,1,TimeUnit.SECONDS)
    }

    private fun refresh() {
        if (!refreshing.compareAndSet(false,true)) return
        monitor.execute {
            try { status() } catch (_: Exception) { }
            finally { refreshing.set(false) }
        }
    }

    private class Rejected(code: String) : IllegalStateException(code)
    private fun request(method: String, payload: JSONObject? = null, order: Long = 0): JSONObject {
        check(Looper.myLooper() != Looper.getMainLooper()) { "E_ANDROID_UI_THREAD" }
        val context = owner ?: error("E_ANDROID_SERVICE")
        var read: ParcelFileDescriptor? = null
        var write: ParcelFileDescriptor? = null
        var writer: java.util.concurrent.Future<*>? = null
        val extras = Bundle().apply { putLong("order",order) }
        try {
            if (payload != null) {
                val bytes = payload.toString().toByteArray(Charsets.UTF_8)
                require(bytes.size <= VpnControlProvider.MAX_WIRE) { "E_ANDROID_CONFIG_SIZE" }
                val ends = ParcelFileDescriptor.createPipe()
                read=ends[0]; write=ends[1]
                extras.putParcelable("input",read)
                writer=pipes.submit {
                    try { ParcelFileDescriptor.AutoCloseOutputStream(ends[1]).use { it.write(bytes) } }
                    finally { bytes.fill(0) }
                }
            }
            val task = rpc.submit<JSONObject> {
                val client = context.contentResolver.acquireUnstableContentProviderClient(VpnControlProvider.uri(context))
                    ?: error("E_ANDROID_SERVICE")
                client.use {
                    val response=it.call(method,null,extras) ?: error("E_ANDROID_RESPONSE")
                    response.getString("error")?.let { code ->
                        require(Regex("^E_[A-Z0-9_]{1,40}$").matches(code))
                        throw Rejected(code)
                    }
                    val result = response.getString("result") ?: error("E_ANDROID_RESPONSE")
                    require(result.toByteArray().size <= 16384) { "E_ANDROID_RESPONSE" }
                    JSONObject(result)
                }
            }
            return try { task.get(5,TimeUnit.SECONDS) }
            catch (error: java.util.concurrent.ExecutionException) {
                val cause=error.cause
                if (cause is Rejected) throw cause
                throw error
            } catch (error: Exception) { task.cancel(true); throw error }
        } finally {
            try { read?.close() } catch (_: Exception) { }
            try { write?.close() } catch (_: Exception) { }
            writer?.cancel(true)
        }
    }

    @Synchronized private fun beginCommand(): Long = ++epoch

    @Synchronized private fun accept(revision: Long, state: JSONObject) {
        if (revision == epoch) EngineState.accept(state)
    }

    @Synchronized private fun unavailable(revision: Long, observed: Map<String, Any>? = null): Nothing {
        // A slow monitor failure cannot invalidate a newer command or lifecycle change.
        if (revision == epoch && (observed == null || observed === EngineState.value)) {
            epoch++
            EngineState.statsPort=null
            EngineState.generation=0
            EngineState.failure=mapOf("stage" to "IPC")
            EngineState.emit("error","E_ANDROID_ENGINE_PROCESS")
        }
        throw IllegalStateException("E_ANDROID_ENGINE_PROCESS")
    }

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
        initialize(context)
        val revision = beginCommand()
        try {
            val state=request("start",JSONObject().put("config",configJson).put("name",profileName.take(80))
                .put("options",JSONObject(networkOptions)),android.os.SystemClock.elapsedRealtimeNanos())
            accept(revision, state)
        } catch (error: Rejected) {
            try { status() } catch (_: Exception) { }
            throw error
        } catch (e: Exception) {
            unavailable(revision)
        }
        return JSONObject(EngineState.value).toString()
    }

    @JvmStatic fun stop(context: Context): String {
        initialize(context)
        val revision=beginCommand()
        try { accept(revision, request("stop",order=android.os.SystemClock.elapsedRealtimeNanos())) }
        catch (error: Rejected) { throw error }
        catch (_: Exception) { unavailable(revision) }
        return JSONObject(EngineState.value).toString()
    }

    @JvmStatic fun status(): String {
        val (revision, observed) = synchronized(this) { epoch to EngineState.value }
        try { accept(revision, request("state")) }
        catch (_: Exception) { unavailable(revision, observed) }
        return JSONObject(EngineState.value).toString()
    }
    @JvmStatic fun appliedBypass(): String = request("bypass").toString()
    @JvmStatic fun version(): String = request("version").getString("version")
    @JvmStatic fun language(value: String) { request("language",JSONObject().put("language",value)) }
    @JvmStatic fun validate(config: String) {
        request("validate",JSONObject().put("config",config))
    }
    /** Invoke callback on the Android main thread; clear with null when host is destroyed. */
    @JvmStatic fun setStatusListener(listener: EngineStatusListener?) {
        EngineState.listener = listener?.let { callback -> { state -> callback.onStatus(JSONObject(state).toString()) } }
        listener?.onStatus(JSONObject(EngineState.value).toString())
    }
}

fun interface EngineStatusListener { fun onStatus(json: String) }

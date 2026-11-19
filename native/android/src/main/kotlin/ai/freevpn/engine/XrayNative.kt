package ai.freevpn.engine

import libXray.LibXray
import libXray.DialerController
import android.net.VpnService
import java.lang.ref.WeakReference
import org.json.JSONArray
import org.json.JSONObject

internal object XrayNative {
    @Volatile private var service = WeakReference<VpnService>(null)
    private var controllersRegistered = false
    val protector = object : DialerController {
        override fun protectFd(fd: Long): Boolean = fd in 0..Int.MAX_VALUE.toLong() &&
            service.get()?.protect(fd.toInt()) == true
    }

    @Synchronized fun bind(service: VpnService) {
        this.service = WeakReference(service)
        if (!controllersRegistered) {
            LibXray.registerDialerController(protector)
            LibXray.registerListenerController(protector)
            controllersRegistered = true
        }
    }
    @Synchronized fun unbind(service: VpnService) {
        if (this.service.get() === service) this.service.clear()
    }
    fun isBoundTo(service: VpnService): Boolean = this.service.get() === service

    fun invoke(method: String, payload: JSONObject = JSONObject()): JSONObject {
        val request = JSONObject().put("apiVersion", 3).put("method", method).put("payload", payload)
        val response = JSONObject(LibXray.invoke(request.toString()))
        check(response.optBoolean("success")) {
            // The library may include configuration details in diagnostics. Do not log them.
            "Xray $method failed; check the selected profile configuration."
        }
        return response.optJSONObject("data") ?: JSONObject()
    }

    @Synchronized fun assets(context: android.content.Context): String {
        val directory = java.io.File(context.filesDir, "xray-assets-26.11.9")
        check(directory.isDirectory || directory.mkdirs())
        for (name in listOf("geoip.dat", "geosite.dat")) {
            val destination = java.io.File(directory, name)
            if (!destination.isFile || destination.length() == 0L) {
                val temporary = java.io.File(directory, "$name.tmp")
                context.assets.open("xray/$name").use { source -> temporary.outputStream().use { source.copyTo(it) } }
                check(temporary.length() in 1..67108864 && temporary.renameTo(destination))
            }
        }
        return directory.path
    }

    fun configForTunnel(config: String, fd: Int, assetDir: String, options: JSONObject): String {
        val root = JSONObject(config)
        root.put("log", JSONObject().put("loglevel", "none"))
        require(root.optJSONArray("outbounds")?.length()?.let { it > 0 } == true) {
            "The profile has no Xray outbound."
        }
        val env = root.optJSONObject("env") ?: JSONObject()
        env.put("xray.tun.fd", fd.toString()).put("xray.location.asset", assetDir)
        root.put("env", env)
        val tun = JSONObject().put("tag", "vpn-in").put("protocol", "tun").put("port", 0)
            .put("settings", JSONObject().put("name", "ai-free-vpn").put("mtu", options.optInt("mtu",1500)))
            .put("sniffing", JSONObject().put("enabled", options.optBoolean("sniffing", true))
                .put("destOverride", JSONArray(listOf("http", "tls", "quic"))))
        val owned = root.optJSONArray("inbounds") ?: JSONArray()
        val inbounds = JSONArray().put(tun)
        var hasProxy = false
        for (i in 0 until owned.length()) {
            val inbound = owned.getJSONObject(i)
            // Rust's proxy-mode template uses vpn-in; the platform owns the real TUN tag.
            if (inbound.optString("tag") == "vpn-in" && inbound.optString("protocol") == "socks") {
                inbound.put("tag", "proxy-in")
            }
            if (inbound.optString("tag") == "proxy-in") hasProxy = true
            if (inbound.optString("tag") in listOf("proxy-in", "ai-free-vpn-stats-in")) inbounds.put(inbound)
        }
        root.put("inbounds", inbounds)
        // Also repair encrypted sessions created before Rust included this mapping.
        if (hasProxy) {
            val rules = root.optJSONObject("routing")?.optJSONArray("rules")
            if (rules != null) for (i in 0 until rules.length()) {
                val tags = rules.optJSONObject(i)?.optJSONArray("inboundTag") ?: continue
                val values = (0 until tags.length()).map { tags.optString(it) }
                if ("vpn-in" in values && "proxy-in" !in values) tags.put("proxy-in")
            }
        }

        return root.toString()
    }
}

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
        val directory = java.io.File(context.filesDir, "xray-assets-26.12.22")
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

    @Synchronized fun assetsForConfig(context: android.content.Context, root: JSONObject): String {
        val bundled=assets(context)
        val requested=root.optJSONObject("env")?.optString("xray.location.asset", "").orEmpty()
        if (requested.isEmpty()) return bundled
        val directory=java.io.File(requested).canonicalFile
        val appRoot=java.io.File(context.applicationInfo.dataDir).canonicalFile
        require(directory.path.startsWith(appRoot.path+java.io.File.separator) && directory.name=="routing-data" && directory.parentFile?.name=="runtime" && directory.isDirectory) { "E_ROUTE_ASSET_STORAGE" }
        val names=mutableSetOf<String>()
        fun visit(value: Any?) {
            when(value) {
                is JSONObject -> value.keys().forEach { visit(value.opt(it)) }
                is JSONArray -> (0 until value.length()).forEach { visit(value.opt(it)) }
                is String -> if(value.startsWith("ext:")) {
                    val fields=value.split(':')
                    require(fields.size==3 && fields[1].matches(Regex("route-[0-9a-f]{64}\\.dat")) && fields[2].matches(Regex("[A-Za-z0-9_-]{1,80}"))) { "E_ROUTE_ASSET_REFERENCE" }
                    names.add(fields[1])
                }
            }
        }
        visit(root)
        require(names.size in 1..8) { "E_ROUTE_ASSET_MANIFEST" }
        var total=0L
        for(name in names) {
            val file=java.io.File(directory,name)
            require(file.canonicalFile.parentFile==directory && file.isFile && file.length() in 1..33554432L) { "E_ROUTE_ASSET_SIZE" }
            total+=file.length()
            require(total<=67108864L) { "E_ROUTE_ASSET_SIZE" }
            val digest=java.security.MessageDigest.getInstance("SHA-256")
            file.inputStream().use { input -> val buffer=ByteArray(65536);while(true){val count=input.read(buffer);if(count<0)break;digest.update(buffer,0,count)} }
            val hash=digest.digest().joinToString(""){"%02x".format(it)}
            require(name=="route-$hash.dat") { "E_ROUTE_ASSET_DIGEST" }
        }
        // Android's bundled verified assets are supplied by the native engine,
        // since the Rust resource path is not an Android asset filesystem path.
        for(name in listOf("geoip.dat","geosite.dat")) {
            val temporary=java.io.File(directory,"$name.tmp")
            java.io.File(bundled,name).inputStream().use { input -> temporary.outputStream().use { input.copyTo(it) } }
            check(temporary.renameTo(java.io.File(directory,name)))
        }
        return directory.path
    }

    // Addresses owned by the VPN's existing /30 and /126 link networks.
    const val MANAGED_DNS_V4 = "172.19.0.2"
    const val MANAGED_DNS_V6 = "fd66:6169:6672::2"

    fun usesManagedDns(root: JSONObject, options: JSONObject): Boolean {
        if (!options.optBoolean("dnsBlocking", false)) return false
        val hosts = root.optJSONObject("dns")?.optJSONObject("hosts") ?: return false
        if (hosts.length() == 0 || !hosts.keys().asSequence().all { hosts.optString(it) == "#3" }) return false
        val outbounds = root.optJSONArray("outbounds") ?: return false
        fun hasOutbound(tag: String, protocol: String) = (0 until outbounds.length()).any {
            val outbound = outbounds.optJSONObject(it)
            outbound != null && outbound.optString("tag") == tag && outbound.optString("protocol") == protocol
        }
        if (!hasOutbound("dns-out", "dns") || !hasOutbound("block", "blackhole")) return false
        val rules = root.optJSONObject("routing")?.optJSONArray("rules") ?: return false
        // The Rust runtime inserts the private statistics route before the
        // generated application routes. It cannot match tunnel traffic.
        val first = (0 until rules.length()).asSequence().mapNotNull { rules.optJSONObject(it) }
            .firstOrNull { rule ->
                val tags = rule.optJSONArray("inboundTag")
                tags == null || tags.length() != 1 || tags.optString(0) != "ai-free-vpn-stats-in"
            } ?: return false
        val tags = first.optJSONArray("inboundTag") ?: return false
        val appTags = (0 until tags.length()).map { tags.optString(it) }.toSet()
        // Any other condition would leave lookups out of this rule. The webhook only counts.
        return first.optString("type") == "field" &&
            first.keys().asSequence().all { it in setOf("type", "inboundTag", "port", "outboundTag", "webhook") } &&
            first.optString("port") == "53" && first.optString("outboundTag") == "dns-out" &&
            appTags == setOf("vpn-in", "proxy-in")
    }

    // Rust writes the flat proxy settings the current core requires. Encrypted sessions saved by
    // an earlier version may still hold the removed nested form when the service resumes them.
    fun flattenOutbounds(root: JSONObject) {
        val outbounds = root.optJSONArray("outbounds") ?: return
        for (i in 0 until outbounds.length()) {
            val outbound = outbounds.optJSONObject(i) ?: continue
            val key = when (outbound.optString("protocol")) {
                "vless", "vmess" -> "vnext"
                "trojan", "shadowsocks", "socks", "http" -> "servers"
                else -> continue
            }
            val settings = outbound.optJSONObject("settings") ?: continue
            val server = settings.optJSONArray(key)?.takeIf { it.length() == 1 }?.optJSONObject(0) ?: continue
            val users = server.optJSONArray("users")
            if (users != null && users.length() > 1) continue
            settings.remove(key)
            for (name in server.keys()) if (name != "users") settings.put(name, server.get(name))
            val user = users?.optJSONObject(0) ?: continue
            for (name in user.keys()) settings.put(name, user.get(name))
        }
    }

    fun configForTunnel(config: String, fd: Int, assetDir: String, options: JSONObject): String {
        val root = JSONObject(config)
        val managedDns = usesManagedDns(root, options)
        root.put("log", JSONObject().put("loglevel", "none"))
        require(root.optJSONArray("outbounds")?.length()?.let { it > 0 } == true) {
            "The profile has no Xray outbound."
        }
        flattenOutbounds(root)
        val env = root.optJSONObject("env") ?: JSONObject()
        env.put("xray.tun.fd", fd.toString()).put("xray.location.asset", assetDir)
        root.put("env", env)
        val tun = JSONObject().put("tag", "vpn-in").put("protocol", "tun").put("port", 0)
            .put("settings", JSONObject().put("name", "ai-free-vpn").put("mtu", options.optInt("mtu",1500)))
            .put("sniffing", JSONObject().put("enabled", options.optBoolean("sniffing", true))
                .put("destOverride", JSONArray(listOf("http", "tls", "quic")))
                .put("routeOnly", true))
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
        if (managedDns) {
            // Android's automatic Private DNS can probe the VPN's advertised
            // resolver using DoT. The loopback-style tunnel resolver has no
            // TLS listener; fail that probe locally, while leaving arbitrary
            // external DoT endpoints and strict system mode untouched.
            val routing = root.getJSONObject("routing")
            val existing = routing.getJSONArray("rules")
            val rules = JSONArray().put(JSONObject()
                .put("type", "field")
                .put("inboundTag", JSONArray(listOf("vpn-in", "proxy-in")))
                .put("ip", JSONArray(listOf(MANAGED_DNS_V4, MANAGED_DNS_V6)))
                .put("network", "tcp").put("port", "853").put("outboundTag", "block"))
            for (i in 0 until existing.length()) rules.put(existing.get(i))
            routing.put("rules", rules)
        }

        return root.toString()
    }
}

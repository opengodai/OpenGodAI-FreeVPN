import Foundation
import LibXray

enum XrayNative {
    static func invoke(_ method: String, payload: [String: Any] = [:]) throws -> [String: Any] {
        let request = try JSONSerialization.data(withJSONObject: [
            "apiVersion": 3, "method": method, "payload": payload
        ])
        var utf8 = Array(request) + [0]
        let response = utf8.withUnsafeMutableBytes { bytes in
            CGoInvoke(bytes.baseAddress?.assumingMemoryBound(to: CChar.self))
        }
        guard let response else { throw failure("Xray returned no response.") }
        defer { CGoFree(response) }
        guard let data = String(cString: response).data(using: .utf8),
              let envelope = try JSONSerialization.jsonObject(with: data) as? [String: Any],
              envelope["success"] as? Bool == true else {
            // Do not expose unfiltered diagnostics that could include profile credentials.
            throw failure("Xray \(method) failed; check the selected profile configuration.")
        }
        return envelope["data"] as? [String: Any] ?? [:]
    }

    static func tunnelConfig(_ text: String, fd: Int32, assetDirectory: String) throws -> String {
        guard let data = text.data(using: .utf8), data.count <= 8 * 1024 * 1024,
              var root = try JSONSerialization.jsonObject(with: data) as? [String: Any],
              let outbounds = root["outbounds"] as? [[String: Any]], !outbounds.isEmpty else {
            throw failure("A valid Xray outbound configuration is required.")
        }
        var env = root["env"] as? [String: Any] ?? [:]
        env["xray.tun.fd"] = String(fd)
        env["xray.location.asset"] = assetDirectory
        root["env"] = env
        root["inbounds"] = [[
            "tag": "vpn-in", "protocol": "tun", "port": 0,
            "settings": ["name": "utun", "mtu": 1500],
            "sniffing": ["enabled": true, "destOverride": ["http", "tls", "quic"]]
        ]]
        return String(decoding: try JSONSerialization.data(withJSONObject: root), as: UTF8.self)
    }

    static func failure(_ message: String) -> NSError {
        NSError(domain: "ai.freevpn.engine", code: 1, userInfo: [NSLocalizedDescriptionKey: message])
    }
}

import Foundation
import NetworkExtension

/// Host-independent control plane. Tauri's Swift plugin forwards commands and state events here.
/// All public methods must be called on the main queue. No Go runtime is loaded by this class.
public final class MobileEngineManager {
    public var onState: (([String: Any]) -> Void)?
    public private(set) var state: [String: Any] = ["state": "disconnected"]
    private let providerBundleIdentifier: String
    private var manager: NETunnelProviderManager?
    private var observer: NSObjectProtocol?
    private var starting = false
    private var intentionalStop = false
    private var hadActiveTunnel = false

    public init(providerBundleIdentifier: String) {
        self.providerBundleIdentifier = providerBundleIdentifier
        observer = NotificationCenter.default.addObserver(forName: .NEVPNStatusDidChange,
            object: nil, queue: .main) { [weak self] note in
                guard let self, let connection = note.object as? NEVPNConnection,
                      connection === self.manager?.connection else { return }
                self.updateState()
            }
        load { [weak self] _, _ in self?.updateState() }
    }

    deinit { if let observer { NotificationCenter.default.removeObserver(observer) } }

    public func start(configJson: String, profileName: String,
                      completion: @escaping (Result<[String: Any], Error>) -> Void) {
        guard !starting, !["connecting", "connected", "disconnecting"].contains(state["state"] as? String ?? "") else {
            completion(.failure(failure("Stop the current VPN before starting another profile."))); return
        }
        guard let bytes = configJson.data(using: .utf8), bytes.count <= 8 * 1024 * 1024,
              let config = try? JSONSerialization.jsonObject(with: bytes) as? [String: Any],
              let outbounds = config["outbounds"] as? [[String: Any]], !outbounds.isEmpty else {
            completion(.failure(failure("A valid Xray configuration is required."))); return
        }
        starting = true
        intentionalStop = false
        hadActiveTunnel = true
        emit("connecting")
        load { [weak self] loaded, error in
            guard let self else { return }
            guard let loaded, error == nil else {
                self.failStart(error ?? self.failure("VPN preferences could not be loaded."), completion); return
            }
            let protocolConfig = NETunnelProviderProtocol()
            protocolConfig.providerBundleIdentifier = self.providerBundleIdentifier
            protocolConfig.serverAddress = "AI Free VPN"
            protocolConfig.disconnectOnSleep = false
            // Do not store node credentials in the OS VPN preferences.
            protocolConfig.providerConfiguration = ["engineRelease": "26.12.22"]
            loaded.protocolConfiguration = protocolConfig
            loaded.localizedDescription = "AI Free VPN"
            loaded.isEnabled = true
            loaded.isOnDemandEnabled = false
            loaded.saveToPreferences { error in
                DispatchQueue.main.async {
                    if let error { self.failStart(error, completion); return }
                    loaded.loadFromPreferences { error in
                        DispatchQueue.main.async {
                            if let error { self.failStart(error, completion); return }
                            guard self.starting else { completion(.failure(self.failure("VPN start was cancelled."))); return }
                            do {
                                try loaded.connection.startVPNTunnel(options: [
                                    "configJson": configJson as NSString,
                                    "profileName": String(profileName.prefix(80)) as NSString
                                ])
                                self.starting = false
                                self.emit("connecting")
                                completion(.success(self.state))
                            } catch { self.failStart(error, completion) }
                        }
                    }
                }
            }
        }
    }

    public func stop() -> [String: Any] {
        starting = false
        intentionalStop = true
        manager?.connection.stopVPNTunnel()
        updateState()
        return state
    }

    public func refresh(completion: @escaping ([String: Any]) -> Void) {
        load { [weak self] _, _ in
            guard let self else { return }
            self.updateState(); completion(self.state)
        }
    }

    public func version(completion: @escaping (String) -> Void) {
        guard let session = manager?.connection as? NETunnelProviderSession,
              session.status == .connected else {
            completion("26.12.22 (bundled; engine stopped)"); return
        }
        do {
            try session.sendProviderMessage(Data("{\"method\":\"version\"}".utf8)) { data in
                let json = data.flatMap { try? JSONSerialization.jsonObject(with: $0) as? [String: Any] }
                let value = (json?["data"] as? [String: Any])?["version"] as? String
                DispatchQueue.main.async { completion(value ?? "unknown") }
            }
        } catch { completion("unknown") }
    }

    private func load(completion: @escaping (NETunnelProviderManager?, Error?) -> Void) {
        NETunnelProviderManager.loadAllFromPreferences { managers, error in
            DispatchQueue.main.async {
                if let error { completion(nil, error); return }
                let existing = managers?.first {
                    ($0.protocolConfiguration as? NETunnelProviderProtocol)?.providerBundleIdentifier == self.providerBundleIdentifier
                }
                let result = existing ?? self.manager ?? NETunnelProviderManager()
                self.manager = result
                completion(result, nil)
            }
        }
    }

    private func updateState() {
        if starting { emit("connecting"); return }
        switch manager?.connection.status ?? .invalid {
        case .connecting, .reasserting: emit("connecting")
        case .connected: emit("connected")
        case .disconnecting: emit("disconnecting")
        case .disconnected, .invalid:
            if hadActiveTunnel && !intentionalStop {
                hadActiveTunnel = false
                emit("error", error: "The VPN tunnel stopped unexpectedly. Check the profile and system VPN settings.")
            } else if state["state"] as? String != "error" || intentionalStop {
                hadActiveTunnel = false
                emit("disconnected")
            }
        @unknown default: emit("error", error: "Unknown VPN state.")
        }
    }
    private func failStart(_ error: Error, _ completion: (Result<[String: Any], Error>) -> Void) {
        starting = false
        emit("error", error: "Could not start VPN. Check profile, signing, and VPN permission.")
        completion(.failure(error))
    }
    private func emit(_ value: String, error: String? = nil) {
        state = ["state": value]
        if let error { state["error"] = error }
        onState?(state)
    }
    private func failure(_ message: String) -> Error {
        NSError(domain: "ai.freevpn.engine", code: 1, userInfo: [NSLocalizedDescriptionKey: message])
    }
}

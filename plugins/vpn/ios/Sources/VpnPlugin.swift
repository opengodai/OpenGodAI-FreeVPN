import Foundation
import Tauri
import WebKit

private struct StartArgs: Decodable { let configJson: String; let profileName: String }

final class VpnPlugin: Plugin {
    private var engine: MobileEngineManager!

    override func load(webview: WKWebView) {
        let hostID = Bundle.main.bundleIdentifier ?? "ai.freevpn.app"
        let providerID = Bundle.main.object(forInfoDictionaryKey: "AIFreeVpnProviderBundleIdentifier") as? String
            ?? hostID + ".PacketTunnel"
        engine = MobileEngineManager(providerBundleIdentifier: providerID)
        engine.onState = { [weak self] value in
            self?.trigger("status", data: JSTypes.coerceDictionaryToJSObject(value) ?? [:])
        }
    }

    @objc func start(_ invoke: Invoke) throws {
        let args = try invoke.parseArgs(StartArgs.self)
        DispatchQueue.main.async {
            self.engine.start(configJson: args.configJson, profileName: args.profileName) { result in
                switch result {
                case .success(let state): invoke.resolve(JSTypes.coerceDictionaryToJSObject(state) ?? [:])
                case .failure: invoke.reject("Could not start VPN. Check profile, signing, and VPN permission.")
                }
            }
        }
    }
    @objc func stop(_ invoke: Invoke) {
        DispatchQueue.main.async { invoke.resolve(JSTypes.coerceDictionaryToJSObject(self.engine.stop()) ?? [:]) }
    }
    @objc func status(_ invoke: Invoke) {
        DispatchQueue.main.async { self.engine.refresh { invoke.resolve(JSTypes.coerceDictionaryToJSObject($0) ?? [:]) } }
    }
    @objc func version(_ invoke: Invoke) {
        DispatchQueue.main.async { self.engine.version { invoke.resolve(["version": $0]) } }
    }
}

@_cdecl("init_plugin_vpn")
public func initPlugin() -> Plugin { VpnPlugin() }

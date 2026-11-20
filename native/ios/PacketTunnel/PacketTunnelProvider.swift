import Darwin
import Foundation
import NetworkExtension

/// This extension process, and only this process, loads the official libXray Go runtime.
final class PacketTunnelProvider: NEPacketTunnelProvider {
    private let engineQueue = DispatchQueue(label: "ai.freevpn.packet-tunnel")
    private var monitor: DispatchSourceTimer?
    private var generation = 0

    override func startTunnel(options: [String: NSObject]?, completionHandler: @escaping (Error?) -> Void) {
        guard let config = options?["configJson"] as? String else {
            completionHandler(XrayNative.failure("Open AI Free VPN and choose a profile to connect."))
            return
        }
        engineQueue.async {
            self.generation += 1
            let currentGeneration = self.generation
            let settings = NEPacketTunnelNetworkSettings(tunnelRemoteAddress: "172.19.0.2")
            let ipv4 = NEIPv4Settings(addresses: ["172.19.0.1"], subnetMasks: ["255.255.255.252"])
            ipv4.includedRoutes = [NEIPv4Route.default()]
            settings.ipv4Settings = ipv4
            let ipv6 = NEIPv6Settings(addresses: ["fd66:6169:6672::1"], networkPrefixLengths: [126])
            ipv6.includedRoutes = [NEIPv6Route.default()]
            settings.ipv6Settings = ipv6
            settings.dnsSettings = NEDNSSettings(servers: ["1.1.1.1", "2606:4700:4700::1111"])
            settings.dnsSettings?.matchDomains = [""]
            settings.mtu = 1500
            self.setTunnelNetworkSettings(settings) { error in
                self.engineQueue.async {
                    guard currentGeneration == self.generation else {
                        completionHandler(XrayNative.failure("VPN start was cancelled.")); return
                    }
                    if let error { completionHandler(error); return }
                    do {
                        let fd = try self.findTunnelDescriptor()
                        let json = try XrayNative.tunnelConfig(config, fd: fd,
                            assetDirectory: Bundle.main.resourcePath ?? "")
                        _ = try XrayNative.invoke("runXray", payload: ["xrayJson": json])
                        guard try XrayNative.invoke("getXrayState")["running"] as? Bool == true else {
                            throw XrayNative.failure("Xray did not start.")
                        }
                        self.startMonitor()
                        // iOS reports connected only after the real core has started successfully.
                        completionHandler(nil)
                    } catch {
                        _ = try? XrayNative.invoke("stopXray")
                        completionHandler(error)
                    }
                }
            }
        }
    }

    override func stopTunnel(with reason: NEProviderStopReason, completionHandler: @escaping () -> Void) {
        engineQueue.async {
            self.generation += 1
            self.monitor?.cancel(); self.monitor = nil
            _ = try? XrayNative.invoke("stopXray")
            // Core closes its duplicate descriptor; the original belongs to NetworkExtension.
            completionHandler()
        }
    }

    override func handleAppMessage(_ messageData: Data, completionHandler: ((Data?) -> Void)?) {
        engineQueue.async {
            do {
                let request = try JSONSerialization.jsonObject(with: messageData) as? [String: Any]
                let method = request?["method"] as? String
                let data: [String: Any]
                switch method {
                case "version": data = try XrayNative.invoke("xrayVersion")
                case "status": data = try XrayNative.invoke("getXrayState")
                default: throw XrayNative.failure("Unsupported provider message.")
                }
                completionHandler?(try JSONSerialization.data(withJSONObject: ["success": true, "data": data]))
            } catch {
                completionHandler?(try? JSONSerialization.data(withJSONObject: [
                    "success": false, "error": "The VPN engine did not answer."
                ]))
            }
        }
    }

    private func startMonitor() {
        monitor?.cancel()
        let timer = DispatchSource.makeTimerSource(queue: engineQueue)
        timer.schedule(deadline: .now() + 2, repeating: 2)
        timer.setEventHandler { [weak self] in
            guard let self else { return }
            do {
                guard try XrayNative.invoke("getXrayState")["running"] as? Bool == true else {
                    throw XrayNative.failure("The VPN engine stopped.")
                }
            } catch {
                self.monitor?.cancel(); self.monitor = nil
                _ = try? XrayNative.invoke("stopXray")
                self.cancelTunnelWithError(error)
            }
        }
        monitor = timer
        timer.resume()
    }

    private func findTunnelDescriptor() throws -> Int32 {
        // Official Xray-core proxy/tun/README.md iOS integration. No private KVC access.
        // SYSPROTO_CONTROL = 2; UTUN_OPT_IFNAME = 2. NE owns the returned descriptor.
        let prefix = Array("utun".utf8)
        for fd in 0..<min(getdtablesize(), 65536) {
            var name = [UInt8](repeating: 0, count: Int(IFNAMSIZ))
            var length = socklen_t(name.count)
            if getsockopt(fd, 2, 2, &name, &length) == 0 && name.starts(with: prefix) {
                return fd
            }
        }
        throw XrayNative.failure("NetworkExtension did not provide a TUN descriptor.")
    }
}

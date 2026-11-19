# Native VPN plugin

This is the native adapter for OpenGodAI FreeVPN, independently developed and maintained by OpenGodAI ([](https://github.com/opengodai)) as a sole developer. Android ARM64 is distributed in release 0.1.13; the early iOS bridge is incomplete and has no installable release. The supported package and device matrix is in the [main README](../../README.md).

Register `tauri_plugin_vpn::init()` in the Tauri builder. Desktop registration is a no-op; desktop engines remain in the host. On Android and iOS, use Tauri 2.12.5's asynchronous native plugin API so Android VPN consent never blocks the UI thread:

```rust,ignore
#[cfg(any(target_os = "android", target_os = "ios"))]
async fn mobile_call(
    app: tauri::AppHandle,
    command: &'static str,
    payload: serde_json::Value,
) -> Result<serde_json::Value, String> {
    use tauri_plugin_vpn::VpnExt;
    app.vpn().handle().run_mobile_plugin_async(command, payload)
        .await.map_err(|error| error.to_string())
}

// start:
// mobile_call(app, "start", json!({"configJson": config, "profileName": name})).await
// stop/status/version:
// mobile_call(app, "status", json!({})).await
```

`start`, `stop`, and `status` return `{state, error?, profileName?}`. States are `disconnected`, `connecting`, `connected`, `disconnecting`, or `error`. `version` returns `{version}`. Native `status` events carry the same state object. A connected state means the OS tunnel and core started; it does not claim Internet reachability. A start response may be `connecting`; poll status or subscribe to native plugin events until the OS completes the transition. Android consent cancellation rejects the pending command.

The native plugin receives a complete Xray JSON configuration. It replaces its inbounds with the official Xray TUN inbound and passes the OS descriptor via `env["xray.tun.fd"]`. Node credentials are kept out of OS preference files and logs. Android protects the minimal restartable VPN configuration using Keystore-backed encrypted storage and clears the intentional-stop session; it does not persist traffic history. The early iOS implementation passes start arguments as ephemeral extension options. The host owns any persistence of profiles.

## Integration

Run `scripts/native/fetch_libxray.sh mobile` before building mobile targets. Android sources and manifest are included by this plugin's Gradle module. The official AAR supplies the single Go runtime and supported Android ABIs. There is no Python build dependency.

iOS additionally requires the `native/ios/PacketTunnel.xcodeproj` extension target embedded in the generated host app under `PlugIns`, with matching signing team and valid Network Extension provisioning for the app and extension. The default extension ID is `<host bundle ID>.PacketTunnel`; override `AIFreeVpnProviderBundleIdentifier` in the host Info.plist if needed. Both app and extension require the packet-tunnel-provider entitlement. Build the unsigned extension with `scripts/native/build_ios_extension.sh iphoneos <extension bundle ID>`. A compiled unsigned `.appex` is not an installable iPhone app.

The host must not load a second Go runtime on iOS: only the extension links LibXray. The Swift plugin talks to NetworkExtension and uses provider IPC for the live version. Stopped version reports the pinned bundled release explicitly.

Android packaging includes `geoip.dat` and `geosite.dat` in the application assets and the native layer supplies their private runtime directory. The early iOS project declares corresponding extension resources, but package declarations do not establish successful signing, installation or runtime validation. Core logging must remain disabled, including restored and imported configurations. See [PRIVACY.md](../../PRIVACY.md) and [SECURITY.md](../../SECURITY.md).

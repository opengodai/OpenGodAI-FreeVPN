# OpenGodAI FreeVPN

Rust/Tauri VPN client with a Rust/Leptos interface, official Xray-core and native TUN integration. Private repository: [opengodai/OpenGodAI-FreeVPN](https://github.com/opengodai/OpenGodAI-FreeVPN).

Version **0.1.10** targets this Mac's Apple M5 Max, Android ARM64, Windows x64 and Linux ARM64/x64. iOS development is paused. The bundle identifier `ai.opengod.freevpn` is retained to preserve existing configurations when upgrading from AI Free VPN. AI assistance and bundled Tor have been removed.

Three destinations: connection, workbench and settings. Tap the egg/dove to connect or disconnect. The egg hatches during connection and returns when disconnected. Select a node to connect immediately; a newer selection supersedes the previous request. Detail arrows inspect without selecting. Import supports clipboard, file and QR. Nodes and subscriptions support swipe deletion with confirmation. No example nodes are installed.

The globe supports free rotation, rotates automatically in every connection state, and shows only cities represented by configured nodes. Download, latency and upload refresh every six seconds; connection state refreshes every second. HTTPS verification determines connection usability. Errors display codes. Traffic details add session totals and a chart without repeating home rates.

Network settings include DNS, tunneling, connection behavior, guard and routing. Subscriptions support scheduled refresh. Component updates verify official XTLS releases and SHA-256; updates are deferred while connected or while network recovery is pending. Bundled GeoIP/GeoSite is identified as bundled, not assigned the executable's version. Independent rule updates show their actual release tag. The Android component page upgrades the native core and bundled rules through signed APK releases. The application update entry is shared across platforms. The interface supports nine languages and light/dark/system themes.

## Build

No Node.js or Python application build dependency is required. Install the compatible Rust toolchain, WASM target, wasm-bindgen, cargo-tauri, Go, and the platform SDK. Upstream versions and asset hashes are recorded under `upstream/` and `native/toolchain-lock.json`. Fetch upstream binaries into ignored local directories before packaging; binaries and signing credentials are not committed.

```sh
perl scripts/i18n/audit.pl
cargo +stable test -p ai-free-vpn --lib --offline
perl scripts/build_macos.pl
cargo +stable test -p ai-free-vpn built_ui_all_panels_and_languages_offline --offline -- --ignored
perl scripts/install_macos.pl
```

Android: `scripts/mobile/android_apk.sh`. Windows x64 uses cargo-xwin and the NSIS Tauri bundle. Platform scripts and prerequisites are under `scripts/` and `native/`.

## Validation and limitations

This Mac's real AKL/IAD connections have passed HTTPS, TUN traffic, node selection and cancel/restore checks; LAX was excluded. Switching uses controlled disconnect/reconnect, not a seamless same-TUN handover. macOS is ad-hoc signed for personal use, without notarization. Android emulator acceptance does not establish behavior on every physical phone. Windows package integrity does not replace Windows runtime testing. Physical sleep, network-change, crash recovery and leak scenarios remain a broader acceptance task.

Local audit reports and deliverables are excluded from version control. User configurations, node credentials, signing material and local session data must remain outside this repository. Configuration root: `~/Library/Application Support/ai.opengod.freevpn/`. The Mac control socket is restricted to the current user and typed VPN actions; it exposes no arbitrary shell execution or TCP management endpoint.

## Distribution and privacy

From 0.1.12, original project changes use AGPL-3.0-only; third-party notices and previous MIT grants are preserved. See `LICENSE`, `NOTICE`, `PRIVACY.md` and `SECURITY.md`. Every distributed binary is accompanied by corresponding source and a signed checksum manifest. Private repository visibility does not restrict the AGPL rights of recipients.

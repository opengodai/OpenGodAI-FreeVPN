# Mobile engine

Android and iOS use official XTLS libXray 26.11.9 and Xray-core's native TUN inbound. No third-party tun2socks binary is used. Rust/Tauri owns host control; minimal Kotlin and Swift code implements the OS VPN APIs. Scripts are POSIX shell; no Python is required.

- `android/`: VpnService, protected socket callbacks, serialized engine lifecycle, state monitoring.
- `ios/PacketTunnel/`: NetworkExtension provider, descriptor discovery using the official Xray recipe, core lifecycle and IPC.
- `ios/PacketTunnel.xcodeproj`: real extension target linking the verified official XCframework.
- `../plugins/vpn/`: Rust registration and native Tauri host adapters.
- `licenses/`: upstream license texts. Xray-core is MPL-2.0; libXray is MIT.

Download pinned official artifacts with `scripts/native/fetch_libxray.sh mobile`. SHA-256 checks are mandatory before extraction. Artifacts and build outputs remain ignored. `toolchain-lock.json` records verified versions and source revisions.

Build checks:

```sh
scripts/native/build_ios_extension.sh iphoneos ai.freevpn.app.PacketTunnel
scripts/native/check_ios_plugin.sh
JAVA_HOME=/path/to/jdk ANDROID_HOME=/path/to/sdk scripts/native/check_android.sh
```

The Android SDK must contain `platforms;android-36` and compatible build tools. Gradle 9.9.1, AGP 9.5.1, Kotlin 2.4.21, and Temurin 27 are used for this revision. `GRADLE_COMMAND` can select an isolated Gradle binary. `TAURI_SOURCE_DIR` can select an existing official checkout at the pinned commit; otherwise the check script clones it into ignored `native/vendor/tauri`.

These commands are compilation checks. Android release runtime acceptance is available through `scripts/mobile/android_acceptance.sh fixtures` on an isolated ARM64 emulator. It exercises real system pickers, camera permission/cancel, VPN permission/TUN, native statistics, subscriptions, Keystore and streaming AI fixtures. Explicit `akl-iad` mode requires separately supplied private profiles in `/data/local/tmp/ai-free-vpn-nodecheck.json`; credentials are never packaged in the APK. Only AKL and IAD are authorized for live tests. See `audit/android-acceptance.json` for evidence and emulator network topology. Physical Android acceptance remains pending. iOS additionally needs Apple signing and NetworkExtension provisioning before installation.

Android HTTPS uses the system trust store through rustls-platform-verifier, initialized with the application context before HTTP workers start. Its official Kotlin companion version is read from Cargo.lock and retained through R8. Android API keys and restartable VPN sessions use non-exportable Keystore AES-GCM keys; the isolated virtual browser process has no Tauri command bridge. Always-on blocking uses Android's system VPN settings.

# Build and development reference

OpenGodAI FreeVPN is independently developed and maintained by OpenGodAI ([@opengodai](https://github.com/opengodai)) as a sole developer. Customer guides, downloads and privacy/security summaries are available in [the same nine languages as the client](../README.md).

## Toolchains and scope

Application code uses Rust/Tauri and Rust/Leptos; auxiliary upstream and documentation tools use Go. Kotlin and Swift supply OS-specific interfaces. No Node.js or Python application build dependency is required. See `rust-toolchain.toml`, `native/toolchain-lock.json`, Cargo.lock and `upstream/` for the compatible versions, original assets and hashes. Prepare platform SDKs, the WASM target, wasm-bindgen and cargo-tauri before building.

The installed Mac and its current signed package are outside the current platform-extension task. Do not rebuild, install, replace its helper or switch its connection to validate Windows/RPM/doc changes. The current Mac package targets `apple-m5`, shared across M5, M5 Pro, M5 Max and M5 Ultra; actual device acceptance covers M5 Max. No Intel Mac package is planned.

## Build entry points

```sh
perl scripts/i18n/audit.pl
cargo +stable test -p ai-free-vpn --lib --offline
perl scripts/build_ui.pl
```

| Target | Entry point |
| --- | --- |
| Windows x64 | `scripts/build_windows.sh x64` |
| Windows ARM64 | `scripts/build_windows.sh arm64` |
| Linux ARM64 / x64 | Build natively for each architecture with `cargo +stable tauri build --bundles deb,rpm --config src-tauri/tauri.linux.conf.json`; workflow: `.github/workflows/linux.yml` |
| Android ARM64 | `scripts/mobile/android_apk.sh` |
| Existing Mac M5-series build | `scripts/build_macos.pl`, only for an explicitly requested future Mac update |
| Early iOS engineering build | `scripts/mobile/ios_unsigned.sh`; not an installable/distributable release |

Windows builds select separate Tauri resource configurations for x64 and ARM64, ensuring the official Xray executable and Wintun DLL match the application payload architecture. The common Windows configuration supplies NSIS settings; do not omit the architecture-specific configuration. Verify the inner application, core and DLL PE headers, not just the outer NSIS bootstrap executable.

Linux RPM builds target a glibc 2.39 baseline and declare GTK 3, WebKitGTK 4.1, tray and privilege-tool dependencies. Test installation on a compatible RPM distribution; a valid RPM filename is not evidence of Fedora/RHEL/openSUSE compatibility. No AppImage is distributed. Keep package metadata checks, native UI startup and live VPN acceptance as separate results.

## Documentation and images

The nine locale codes and their order match `Language::code` in `crates/ui/src/i18n.rs`: `zh-CN`, `zh-TW`, `en`, `fr`, `de`, `nl`, `es`, `vi`, `ko`.

Edit `docs/i18n/catalog.json`, then generate and verify:

```sh
cd tools
go run ./cmd/docs -root ..
go run ./cmd/docs -root .. -check
```

The generator writes the root README and localized README/privacy/security guides using one structure. Technical integration notes remain in `native/` and `plugins/vpn/`. Images and their evidence/source notes are in [docs/images](images/README.md). Images must be actual application screenshots or the approved brand asset, with no customer credentials, accounts or node data.

## Releases and signing

Preserve existing signed artifacts and their manifests. Platform additions to 0.1.13 have a supplemental source archive and a separately signed checksum manifest; do not overwrite the original Mac/Android/Windows x64/DEB packages or their original source/checksum assets.

Release signing is handled by `scripts/release/sign.swift`. Encrypted private keys live outside the repository; their passphrase is protected by the maintainer's Keychain. Never commit keys, node credentials, provisioning files, private audit records or signing secrets. Public verification files are in `legal/signing/`.

Free macOS ad-hoc and Windows local self-signing do not establish public CA trust. iOS requires valid app/extension signing and Network Extension provisioning; unsigned artifacts must never be labeled installable.

Native integration and validation guidance: [mobile/platform notes](../native/README.md), [Android checks](../native/android/tests/README.md), [Windows supervisor](../native/windows/README.md), [plugin API](../plugins/vpn/README.md).

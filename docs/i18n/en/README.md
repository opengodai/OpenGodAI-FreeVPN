<p align="center"><img src="../../../docs/images/logo.png" width="96" alt="OpenGodAI FreeVPN"></p>

# OpenGodAI FreeVPN

[简体中文](../../../docs/i18n/zh-CN/README.md) · [繁體中文](../../../docs/i18n/zh-TW/README.md) · [English](../../../docs/i18n/en/README.md) · [Français](../../../docs/i18n/fr/README.md) · [Deutsch](../../../docs/i18n/de/README.md) · [Nederlands](../../../docs/i18n/nl/README.md) · [Español](../../../docs/i18n/es/README.md) · [Tiếng Việt](../../../docs/i18n/vi/README.md) · [한국어](../../../docs/i18n/ko/README.md)

Independently developed and maintained by **[OpenGodAI (@opengodai)](https://github.com/opengodai)** as a sole developer. Third-party components retain their own copyrights and licenses.

A cross-platform VPN client built with Rust, Tauri, Leptos and official Xray-core. The interface supports the nine languages listed here.

**0.1.13** · [Choose your download](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/tag/v0.1.13)

The repository and GitHub releases are private. Downloads require an authorized GitHub account.

## Choose your download

| Operating system | Processor | Package | Verification scope |
| --- | --- | --- | --- |
| macOS | M5 / M5 Pro / M5 Max / M5 Ultra · ARM64 | [DMG](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.13/OpenGodAI-FreeVPN-macOS-M5-Max.dmg) · [ZIP](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.13/OpenGodAI-FreeVPN-macOS-M5-Max.zip) | Compatible with the M5 family instruction set; actual connections tested on M5 Max. |
| Android | ARM64 / arm64-v8a | [APK](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.13/OpenGodAI-FreeVPN-Android-arm64.apk) | Declared minimum: Android 7.0; requires a 64-bit ARM64 system. Emulator checks passed; physical-device acceptance pending. |
| Windows | x64 / x86_64 | [EXE](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.13/OpenGodAI-FreeVPN-Windows-x64-setup.exe) | Built, signed and architecture-checked; native Windows runtime acceptance pending. |
| Windows | ARM64 / aarch64 | [EXE](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.13/OpenGodAI-FreeVPN-Windows-arm64-setup.exe) | Built, signed and architecture-checked; native Windows runtime acceptance pending. |
| Linux | x64 / amd64 / x86_64 | [DEB](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.13/OpenGodAI-FreeVPN-Linux-x64.deb) · [RPM](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.13/OpenGodAI-FreeVPN-Linux-x64.rpm) | DEB checked on Ubuntu 24.04; RPM installation/startup checked on Fedora 45. Actual VPN tunnel acceptance pending. |
| Linux | ARM64 / aarch64 | [DEB](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.13/OpenGodAI-FreeVPN-Linux-arm64.deb) · [RPM](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.13/OpenGodAI-FreeVPN-Linux-arm64.rpm) | DEB checked on Ubuntu 24.04; RPM installation/startup checked on Fedora 45. Actual VPN tunnel acceptance pending. |

The Mac package targets apple-m5 and is shared by M5, M5 Pro, M5 Max and M5 Ultra. M5-Max in the filename identifies the original test machine; each model has not been physically tested. Other chips, including M1–M4, are outside its compatibility guarantee. No Intel Mac package is provided. iOS/iPadOS has no installable release. Linux provides DEB and RPM, without AppImage; RPM requires glibc 2.39 or newer and dependencies including WebKitGTK 4.1, and is not verified on every RPM distribution.

[Apple M5 Pro / M5 Max](https://www.apple.com/newsroom/2026/03/apple-debuts-m5-pro-and-m5-max-to-supercharge-the-most-demanding-pro-workflows/) · [Apple M5 Ultra](https://www.apple.com/mac-studio/) · [LLVM apple-m5](https://github.com/llvm/llvm-project/blob/main/llvm/lib/TargetParser/Host.cpp)

## Install and update

**macOS:** Open the DMG or extract the ZIP and place the app in Applications. First setup or an app-code update requires authorization to install the restricted VPN helper; everyday connections then avoid repeated password prompts. The current signature is not notarized and system trust prompts may appear.

**Android:** Install the ARM64 APK and approve the installation source and system VPN permission. Upgrade with the same application ID and a compatible signer; avoid uninstalling or clearing data first.

**Windows:** Choose the x64 or ARM64 installer. The current local self-signed certificate may produce SmartScreen or permission prompts.

**Linux:** Choose one command below for your distribution and processor. A graphical desktop and the declared dependencies are required.

```sh
# x64
sudo apt install ./OpenGodAI-FreeVPN-Linux-x64.deb
# ARM64
sudo apt install ./OpenGodAI-FreeVPN-Linux-arm64.deb

# RPM: x64
sudo dnf install ./OpenGodAI-FreeVPN-Linux-x64.rpm
# RPM: ARM64
sudo dnf install ./OpenGodAI-FreeVPN-Linux-arm64.rpm
```

## Get connected

1. Import your own or authorized nodes in Workbench, or add a provider subscription link.
2. Selecting a node connects immediately. Tap the egg/dove to connect or disconnect; selecting another node disconnects and reconnects.
3. Android system Back handles the keyboard, dialogs and unsaved changes before returning to the parent page. Back on the home page backgrounds the app.

No nodes are preinstalled and there is no built-in membership purchase or payment system. Node prices and device limits depend on your provider.

## Screenshots

Native Linux ARM64 startup and Android emulator node/component-update screens from 0.1.13 acceptance. Screens use Simplified Chinese and contain no customer nodes or accounts. They do not establish Windows or other-device runtime acceptance.

![Linux ARM64](../../../docs/images/linux-arm64-home.png)

<p><img src="../../../docs/images/android-nodes.png" width="300" alt="Screenshots · Android"> <img src="../../../docs/images/android-updates.png" width="300" alt="Screenshots · Android"></p>

## Privacy policy

No ads, advertising SDKs, usage telemetry or automatic crash uploads. No browsing, DNS-query, core, connection-event or traffic-session history is saved. Logging is forced off; current traffic totals and a bounded chart remain in memory and are cleared on disconnect.

Imported configuration, subscriptions, preferences, security keys and necessary network recovery state are retained. Upgrades remove known old logs and traffic history; this does not guarantee erasure from SSDs or backups. Each device stores its own configuration.

Subscriptions, DNS, VPN nodes, connectivity verification, diagnostics and updates contact their respective services. The OS and external providers have independent data policies. This source implementation has no independent zero-logs audit. External accounts, orders and payments follow their providers' policies.

[Privacy policy](../../../docs/i18n/en/PRIVACY.md)

## Security and verification

Release files have SHA-256 manifests and Ed25519 OpenPGP signatures. Verify the public-key fingerprint through a trusted channel, then verify the main and supplemental manifests in the complete release directory. Downloading a key beside a binary does not establish independent trust. Android retains its APK signer; Mac uses unnotarized ad-hoc signing; Windows uses self-signed Authenticode without public CA trust; Linux packages are covered by the release manifest signatures.

The app uses constrained native IPC, CSP, configuration validation and a separate privilege helper. Components are checked over TLS with official SHA-256 hashes, while OS and upstream trust remain necessary. Source availability and signatures cannot prevent every modification, crack or repackaging. No independent security audit has been completed. Private keys are encrypted outside the repository and never shipped.

[Security and verification](../../../docs/i18n/en/SECURITY.md)

## Source and license

Original project changes from 0.1.12 use AGPL-3.0-only, preserving prior MIT grants and third-party notices. Deliver the corresponding source, licenses and verification files with each binary. Private repository visibility does not remove recipients' open-source rights.

[AGPL-3.0-only](../../../LICENSE) · [NOTICE](../../../NOTICE) · [Source and license](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.13/OpenGodAI-FreeVPN-Source-0.1.13-platforms.tar.gz) · [Changelog](../../../docs/i18n/en/CHANGELOG.md)

## Feedback

Use an authorized private channel and include OS version, device architecture, app version and error code. Do not send passwords, complete subscription links, node credentials or private keys.

[Build and development guide](../../../docs/DEVELOPMENT.md)

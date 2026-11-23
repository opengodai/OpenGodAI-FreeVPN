<p align="center"><img src="../../../docs/images/logo.png" width="96" alt="OpenGodAI FreeVPN"></p>

# OpenGodAI FreeVPN

[简体中文](../../../docs/i18n/zh-CN/README.md) · [繁體中文](../../../docs/i18n/zh-TW/README.md) · [English](../../../docs/i18n/en/README.md) · [Français](../../../docs/i18n/fr/README.md) · [Deutsch](../../../docs/i18n/de/README.md) · [Nederlands](../../../docs/i18n/nl/README.md) · [Español](../../../docs/i18n/es/README.md) · [Tiếng Việt](../../../docs/i18n/vi/README.md) · [한국어](../../../docs/i18n/ko/README.md)

Independently developed and maintained by **[OpenGodAI (@opengodai)](https://github.com/opengodai)** as a sole developer. Third-party components retain their own copyrights and licenses.

A VPN client for multiple devices, with nine interface languages.

**0.1.16** · [Choose your download](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/latest)

The repository and GitHub releases are private. Downloads require an authorized GitHub account.

## Current features

Features depend on the installed version and platform support.

- Connection: manage nodes and subscriptions together, with import, search, groups and one-click latency checks for all nodes.
- Workbench: network diagnostics, live traffic and a virtual browser.
- Settings: network, DNS, routing, themes and nine languages; product information, updates and privacy are grouped together.
- Country and region flags retain their original proportions. Drag the egg or dove without triggering a connection.
- Switch nodes from the desktop tray; green indicates that the current node has passed connection verification.

## Choose your download

| Operating system | Processor | Version | Package |
| --- | --- | --- | --- |
| macOS | Apple Silicon · ARM64 | 0.1.16 | [DMG](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.16/OpenGodAI-FreeVPN-macOS-arm64.dmg) · [ZIP](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.16/OpenGodAI-FreeVPN-macOS-arm64.zip) |
| Android | ARM64 / arm64-v8a | 0.1.16 | [APK](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.16/OpenGodAI-FreeVPN-Android-arm64.apk) |
| Windows | x64 / x86_64 | 0.1.16 | [EXE](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.16/OpenGodAI-FreeVPN-Windows-x64-setup.exe) |
| Windows | ARM64 / aarch64 | 0.1.16 | [EXE](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.16/OpenGodAI-FreeVPN-Windows-arm64-setup.exe) |
| Linux | x64 / amd64 / x86_64 | 0.1.16 | [DEB](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.16/OpenGodAI-FreeVPN-Linux-x64.deb) · [RPM](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.16/OpenGodAI-FreeVPN-Linux-x64.rpm) |
| Linux | ARM64 / aarch64 | 0.1.16 | [DEB](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.16/OpenGodAI-FreeVPN-Linux-arm64.deb) · [RPM](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.16/OpenGodAI-FreeVPN-Linux-arm64.rpm) |

Check your operating system, processor and version requirements before installing.

## Install and update

**macOS:** macOS 13.0+ · Open the DMG or extract the ZIP and move the app to Applications.

**Android:** Android 8.0+ · Install the ARM64 APK and follow the system prompts for installation and VPN permission. New builds use a new signing identity: export configuration before uninstalling the old app and reinstalling.

**Windows:** Choose the x64 or ARM64 installer for your device and follow the installation steps.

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

### macOS connection note

The macOS build uses OpenGodAI’s local network helper to establish the tunnel and configure the routes it needs. macOS may request administrator authorization when the helper is installed or first run. This connection does not register a separate profile under **System Settings > VPN**, so OpenGodAI will not appear in that list. Disconnect any other active VPN before connecting to avoid route conflicts.

## Get connected

1. Import your own or authorized nodes, or add a provider subscription link.
2. Selecting a node connects immediately. Tap the egg/dove to connect or disconnect; selecting another node disconnects and reconnects.
3. Android system Back handles the keyboard, dialogs and unsaved changes before returning to the parent page. Back on the home page backgrounds the app.

No nodes are preinstalled and there is no built-in membership purchase or payment system. Node prices and device limits depend on your provider.

## Screenshots

0.1.16 · Connection · Workbench · Settings

<table><tr><th>Connection</th><th>Workbench</th><th>Settings</th></tr><tr><td><img src="../../../docs/images/connection.png" width="260" alt="Connection"></td><td><img src="../../../docs/images/workbench.png" width="260" alt="Workbench"></td><td><img src="../../../docs/images/settings.png" width="260" alt="Settings"></td></tr></table>

## Privacy policy

No ads or usage telemetry. The VPN layer does not persist browsing or DNS-query logs; the privacy policy covers browser data, necessary network requests and deletion.

Each device retains the nodes, subscriptions and preferences needed for use.

Data handling by node, subscription, DNS and other external services is governed by their providers’ privacy policies.

[Privacy policy](../../../docs/i18n/en/PRIVACY.md)

## Source and license

Original project code is licensed under AGPL-3.0-only. Third-party components retain their respective licenses and notices. Deliver corresponding source, licenses and verification files with each binary; private repository visibility does not remove recipients’ open-source rights.

[AGPL-3.0-only](../../../LICENSE) · [NOTICE](../../../NOTICE) · [Source and license](https://github.com/opengodai/OpenGodAI-FreeVPN/tree/main) · [Changelog](../../../docs/i18n/en/CHANGELOG.md)

## Feedback

Use an authorized private channel and include OS version, device architecture, app version and error code. Do not send passwords, complete subscription links, node credentials or private keys.

Contact email: [OpenGodAI@gmail.com](mailto:OpenGodAI@gmail.com)

© 2026 OpenGodAI · [Developer statement](../../../docs/i18n/en/AUTHORS.md) · [Terms of use](../../../docs/i18n/en/TERMS.md)

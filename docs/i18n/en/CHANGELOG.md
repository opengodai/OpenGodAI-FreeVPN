# Changelog

[简体中文](../../../docs/i18n/zh-CN/CHANGELOG.md) · [繁體中文](../../../docs/i18n/zh-TW/CHANGELOG.md) · [English](../../../docs/i18n/en/CHANGELOG.md) · [Français](../../../docs/i18n/fr/CHANGELOG.md) · [Deutsch](../../../docs/i18n/de/CHANGELOG.md) · [Nederlands](../../../docs/i18n/nl/CHANGELOG.md) · [Español](../../../docs/i18n/es/CHANGELOG.md) · [Tiếng Việt](../../../docs/i18n/vi/CHANGELOG.md) · [한국어](../../../docs/i18n/ko/CHANGELOG.md)

Independently developed and maintained by **[OpenGodAI (@opengodai)](https://github.com/opengodai)** as a sole developer. Third-party components retain their own copyrights and licenses.

© 2026 OpenGodAI · Contact email: [OpenGodAI@gmail.com](mailto:OpenGodAI@gmail.com)

## Current features

Features depend on the installed version and platform support.

- Connection: manage nodes and subscriptions together, with import, search and groups. Update all subscriptions with one button or on a schedule. On desktop, check latency for all nodes in one click. A second node can serve as the final exit.
- Statistics: speed, traffic per line, matched rules and contacted domains of the current session, held in memory only and cleared on disconnect.
- Workspace: network diagnostics and a virtual browser.
- Settings: network, DNS, routing, themes and nine languages; product information, updates and privacy are grouped together. Data can be backed up to a password-encrypted file and restored.
- Country and region flags retain their original proportions. Drag the egg or dove without triggering a connection.
- Switch nodes from the desktop tray; green indicates that the current node has passed connection verification.

## 0.1.20 · 2026-12-25

0.1.20 contains everything since 0.1.18:

- Final exit: choose a second node as the exit. Traffic goes to the selected node first and reaches websites from the final exit.
- Backup and restore: save nodes, subscriptions, settings and routing rules to one password-encrypted file and restore it on another device.
- Statistics: speed, traffic per line, matched rules and contacted domains of the current session, held in memory only and cleared on disconnect.
- Routing rules: add regions that connect directly (mainland China, Iran, Russia). Imported geodata can be updated, with download progress and a cancel button.
- Automatic selection: link subscriptions with several lines get an entry of this name in the node list. Select it to use the line with the lowest latency and to see which line is in use. An existing subscription shows it after one update.
- Subscription updates: update all subscriptions with one button, or set one automatic schedule for all of them (on Android, updates run while the app is open). Subscriptions can also be added and updated while connected.
- Steadier connections: you are told when a line stops responding, and the connection recovers by itself with automatic reconnection or automatic selection.
- Fixed: subscription updates on Android that failed or never finished on some networks; the macOS kill switch that could not start; lost numeric precision in JSON export; a selected line that changed place after a subscription update.
- Interface: the app icon now has a black background, a provider’s automatic configuration comes first in the node list, errors are readable in nine languages, and settings and the phone layout have been reworked.

| Operating system | Package |
| --- | --- |
| macOS ARM64 | [DMG](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.20/OpenGodAI-FreeVPN-macOS-arm64.dmg) · [ZIP](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.20/OpenGodAI-FreeVPN-macOS-arm64.zip) |
| Android ARM64 | [APK](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.20/OpenGodAI-FreeVPN-Android-arm64.apk) |
| Windows x64 | [EXE](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.20/OpenGodAI-FreeVPN-Windows-x64-setup.exe) |
| Windows ARM64 | [EXE](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.20/OpenGodAI-FreeVPN-Windows-arm64-setup.exe) |
| Linux x64 | [DEB](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.20/OpenGodAI-FreeVPN-Linux-x64.deb) · [RPM](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.20/OpenGodAI-FreeVPN-Linux-x64.rpm) |
| Linux ARM64 | [DEB](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.20/OpenGodAI-FreeVPN-Linux-arm64.deb) · [RPM](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.20/OpenGodAI-FreeVPN-Linux-arm64.rpm) |

[Choose your download](README.md) · [Privacy policy](PRIVACY.md) · [Security and verification](SECURITY.md) · [Source and license](https://github.com/opengodai/OpenGodAI-FreeVPN/tree/main)

# Changelog

[简体中文](../../../docs/i18n/zh-CN/CHANGELOG.md) · [繁體中文](../../../docs/i18n/zh-TW/CHANGELOG.md) · [English](../../../docs/i18n/en/CHANGELOG.md) · [Français](../../../docs/i18n/fr/CHANGELOG.md) · [Deutsch](../../../docs/i18n/de/CHANGELOG.md) · [Nederlands](../../../docs/i18n/nl/CHANGELOG.md) · [Español](../../../docs/i18n/es/CHANGELOG.md) · [Tiếng Việt](../../../docs/i18n/vi/CHANGELOG.md) · [한국어](../../../docs/i18n/ko/CHANGELOG.md)

Independently developed and maintained by **[OpenGodAI (@opengodai)](https://github.com/opengodai)** as a sole developer. Third-party components retain their own copyrights and licenses.

## 0.1.13 · 2026-11-20

Platform supplement: adds Windows ARM64 and Linux ARM64/x64 RPM; synchronizes nine-language guides, sole-developer credit and screenshots. The installed Mac and existing packages remain unchanged.

| Operating system | Package | Verification scope |
| --- | --- | --- |
| Windows ARM64 | [EXE](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.13/OpenGodAI-FreeVPN-Windows-arm64-setup.exe) | Built, signed and architecture-checked; native Windows runtime acceptance pending. |
| Linux ARM64 | [RPM](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.13/OpenGodAI-FreeVPN-Linux-arm64.rpm) | DEB checked on Ubuntu 24.04; RPM installation/startup checked on Fedora 45. Actual VPN tunnel acceptance pending. |
| Linux x64 | [RPM](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.13/OpenGodAI-FreeVPN-Linux-x64.rpm) | DEB checked on Ubuntu 24.04; RPM installation/startup checked on Fedora 45. Actual VPN tunnel acceptance pending. |

The Mac package targets apple-m5 and is shared by M5, M5 Pro, M5 Max and M5 Ultra. M5-Max in the filename identifies the original test machine; each model has not been physically tested. Other chips, including M1–M4, are outside its compatibility guarantee. No Intel Mac package is provided. iOS/iPadOS has no installable release. Linux provides DEB and RPM, without AppImage; RPM requires glibc 2.39 or newer and dependencies including WebKitGTK 4.1, and is not verified on every RPM distribution.

Release files have SHA-256 manifests and Ed25519 OpenPGP signatures. Verify the public-key fingerprint through a trusted channel, then verify the main and supplemental manifests in the complete release directory. Downloading a key beside a binary does not establish independent trust. Android retains its APK signer; Mac uses unnotarized ad-hoc signing; Windows uses self-signed Authenticode without public CA trust; Linux packages are covered by the release manifest signatures.

[Choose your download](README.md) · [Privacy policy](PRIVACY.md) · [Security and verification](SECURITY.md) · [Source and license](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.13/OpenGodAI-FreeVPN-Source-0.1.13-platforms.tar.gz)

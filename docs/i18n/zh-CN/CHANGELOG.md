# 更新记录

[简体中文](../../../docs/i18n/zh-CN/CHANGELOG.md) · [繁體中文](../../../docs/i18n/zh-TW/CHANGELOG.md) · [English](../../../docs/i18n/en/CHANGELOG.md) · [Français](../../../docs/i18n/fr/CHANGELOG.md) · [Deutsch](../../../docs/i18n/de/CHANGELOG.md) · [Nederlands](../../../docs/i18n/nl/CHANGELOG.md) · [Español](../../../docs/i18n/es/CHANGELOG.md) · [Tiếng Việt](../../../docs/i18n/vi/CHANGELOG.md) · [한국어](../../../docs/i18n/ko/CHANGELOG.md)

由 **[OpenGodAI（@opengodai）](https://github.com/opengodai)** 一人独立开发并维护；第三方组件保留各自的版权和许可。

## 0.1.13 · 2026-11-20

平台增补：新增 Windows ARM64 和 Linux ARM64/x64 RPM；同步九语言文档、独立作者署名和界面图片。Mac 本机与原有安装包保持不变。

| 操作系统 | 安装包 | 验证范围 |
| --- | --- | --- |
| Windows ARM64 | [EXE](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.13/OpenGodAI-FreeVPN-Windows-arm64-setup.exe) | 已构建并完成签名及架构校验；Windows 真机运行待验收。 |
| Linux ARM64 | [RPM](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.13/OpenGodAI-FreeVPN-Linux-arm64.rpm) | DEB 在 Ubuntu 24.04 验证；RPM 在 Fedora 45 检查安装与启动；实际 VPN 隧道待验收。 |
| Linux x64 | [RPM](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.13/OpenGodAI-FreeVPN-Linux-x64.rpm) | DEB 在 Ubuntu 24.04 验证；RPM 在 Fedora 45 检查安装与启动；实际 VPN 隧道待验收。 |

当前 Mac 包使用 apple-m5 目标，M5、M5 Pro、M5 Max、M5 Ultra 共用；文件名中的 M5-Max 来自验收机器，未逐款真机测试。M1～M4 等其他芯片不在本包兼容保证内，不提供 Intel Mac。iOS/iPadOS 尚无可安装版本。Linux 提供 DEB 和 RPM，不提供 AppImage；RPM 要求 glibc 2.39 或更新版本及 WebKitGTK 4.1 等依赖，不代表兼容所有 RPM 发行版。

发布文件使用 SHA-256 清单及 Ed25519 OpenPGP 签名。请先通过可信渠道核对公钥指纹，再在完整发布目录验证清单与补充清单；仅一起下载公钥和文件不能建立独立信任。Android 保留已有 APK 签名，Mac 为未公证的 ad-hoc 签名，Windows 为非公共 CA 的自签名 Authenticode，Linux 包由发布清单签名覆盖。

[按设备下载](README.md) · [隐私政策](PRIVACY.md) · [安全与校验](SECURITY.md) · [源码与许可](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.13/OpenGodAI-FreeVPN-Source-0.1.13-platforms.tar.gz)

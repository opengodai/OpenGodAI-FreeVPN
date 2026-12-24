# 更新记录

[简体中文](../../../docs/i18n/zh-CN/CHANGELOG.md) · [繁體中文](../../../docs/i18n/zh-TW/CHANGELOG.md) · [English](../../../docs/i18n/en/CHANGELOG.md) · [Français](../../../docs/i18n/fr/CHANGELOG.md) · [Deutsch](../../../docs/i18n/de/CHANGELOG.md) · [Nederlands](../../../docs/i18n/nl/CHANGELOG.md) · [Español](../../../docs/i18n/es/CHANGELOG.md) · [Tiếng Việt](../../../docs/i18n/vi/CHANGELOG.md) · [한국어](../../../docs/i18n/ko/CHANGELOG.md)

由 **[OpenGodAI（@opengodai）](https://github.com/opengodai)** 一人独立开发并维护；第三方组件保留各自的版权和许可。

© 2026 OpenGodAI · 联系邮箱: [OpenGodAI@gmail.com](mailto:OpenGodAI@gmail.com)

## 当前功能

功能以所安装版本与系统支持为准。

- 连接：统一管理节点与订阅，支持导入、搜索、分组。桌面版可一键检测全部节点延迟。
- 统计：本次会话的网速、线路流量、规则命中与访问域名，只在内存中显示，断开后清除。
- 工作台：网络诊断与虚拟浏览器。
- 设置：网络、DNS、分流、主题及九语言；关于、更新与隐私协议集中展示。
- 国家与地区旗帜保留原始比例；蛋与白鸽可拖动，拖动不会触发连接。
- 桌面托盘可切换节点，当前节点联网验证通过后显示绿色状态。

## 0.1.19 · 2026-12-24

0.1.19 新增九种语言的应用错误提示，支持订阅节点位置码的旗帜与城市、导出链接对齐，以及链接订阅按延迟自动选线并显示在用线路；同时升级依赖并修复 JSON 导出数值精度。已有订阅更新一次后，列表中会出现自动选线。macOS 系统断网保护（TUN）此前无法启动的问题已修复。使用中的连接会持续检查线路：线路没有响应时给出提示，开启自动重连或使用自动选线时会自动恢复连接。改过的线路名称在订阅更新后保留。

| 操作系统 | 安装包 |
| --- | --- |
| macOS ARM64 | [DMG](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.19/OpenGodAI-FreeVPN-macOS-arm64.dmg) · [ZIP](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.19/OpenGodAI-FreeVPN-macOS-arm64.zip) |
| Android ARM64 | [APK](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.19/OpenGodAI-FreeVPN-Android-arm64.apk) |
| Windows x64 | [EXE](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.19/OpenGodAI-FreeVPN-Windows-x64-setup.exe) |
| Windows ARM64 | [EXE](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.19/OpenGodAI-FreeVPN-Windows-arm64-setup.exe) |
| Linux x64 | [DEB](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.19/OpenGodAI-FreeVPN-Linux-x64.deb) · [RPM](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.19/OpenGodAI-FreeVPN-Linux-x64.rpm) |
| Linux ARM64 | [DEB](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.19/OpenGodAI-FreeVPN-Linux-arm64.deb) · [RPM](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.19/OpenGodAI-FreeVPN-Linux-arm64.rpm) |

[按设备下载](README.md) · [隐私政策](PRIVACY.md) · [安全与校验](SECURITY.md) · [源码与许可](https://github.com/opengodai/OpenGodAI-FreeVPN/tree/main)

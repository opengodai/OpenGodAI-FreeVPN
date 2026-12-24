# 更新记录

[简体中文](../../../docs/i18n/zh-CN/CHANGELOG.md) · [繁體中文](../../../docs/i18n/zh-TW/CHANGELOG.md) · [English](../../../docs/i18n/en/CHANGELOG.md) · [Français](../../../docs/i18n/fr/CHANGELOG.md) · [Deutsch](../../../docs/i18n/de/CHANGELOG.md) · [Nederlands](../../../docs/i18n/nl/CHANGELOG.md) · [Español](../../../docs/i18n/es/CHANGELOG.md) · [Tiếng Việt](../../../docs/i18n/vi/CHANGELOG.md) · [한국어](../../../docs/i18n/ko/CHANGELOG.md)

由 **[OpenGodAI（@opengodai）](https://github.com/opengodai)** 一人独立开发并维护；第三方组件保留各自的版权和许可。

© 2026 OpenGodAI · 联系邮箱: [OpenGodAI@gmail.com](mailto:OpenGodAI@gmail.com)

## 当前功能

功能以所安装版本与系统支持为准。

- 连接：统一管理节点与订阅，支持导入、搜索、分组；全部订阅可一键更新或定期自动更新。桌面版可一键检测全部节点延迟。可另选一个节点作为最终出口。
- 统计：本次会话的网速、线路流量、规则命中与访问域名，只在内存中显示，断开后清除。
- 工作台：网络诊断与虚拟浏览器。
- 设置：网络、DNS、分流、主题及九语言；关于、更新与隐私协议集中展示。数据可备份为密码加密的文件并恢复。
- 国家与地区旗帜保留原始比例；蛋与白鸽可拖动，拖动不会触发连接。
- 桌面托盘可切换节点，当前节点联网验证通过后显示绿色状态。

## 0.1.20 · 2026-12-25

0.1.20 包含 0.1.18 之后的全部更新：

- 最终出口：可再选一个节点作为出口。流量先到所选节点，再从最终出口访问网站。
- 备份与恢复：节点、订阅、设置和分流规则可保存为一个用密码加密的文件，并在其他设备上恢复。
- 统计页：显示本次会话的网速、各线路流量、规则命中和访问域名，只保存在内存中，断开后清除。
- 分流规则：可添加直连地区（中国大陆、伊朗、俄罗斯）。导入的地理数据可以更新，下载时显示进度，也可以取消。
- 自动选线：含多条线路的链接订阅会在节点列表中出现“自动选线”，选择它即使用延迟最低的线路，并显示在用线路。已有订阅更新一次后出现。
- 订阅更新：可一键更新全部订阅，也可为全部订阅统一设置自动更新周期（安卓在应用打开时更新）。连接期间也能添加和更新订阅。
- 连接更稳定：线路没有响应时会提示；开启自动重连或使用自动选线时会自动恢复连接。
- 修复：安卓在部分网络中更新订阅会失败或一直不结束；macOS 系统断网保护无法启动；JSON 导出丢失数值精度；订阅更新后选中的线路换到别处。
- 界面：应用图标改为黑底；服务商提供的自动配置默认排在节点最前面；错误提示改为可读文字，支持九种语言；设置和手机布局重新整理。

| 操作系统 | 安装包 |
| --- | --- |
| macOS ARM64 | [DMG](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.20/OpenGodAI-FreeVPN-macOS-arm64.dmg) · [ZIP](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.20/OpenGodAI-FreeVPN-macOS-arm64.zip) |
| Android ARM64 | [APK](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.20/OpenGodAI-FreeVPN-Android-arm64.apk) |
| Windows x64 | [EXE](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.20/OpenGodAI-FreeVPN-Windows-x64-setup.exe) |
| Windows ARM64 | [EXE](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.20/OpenGodAI-FreeVPN-Windows-arm64-setup.exe) |
| Linux x64 | [DEB](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.20/OpenGodAI-FreeVPN-Linux-x64.deb) · [RPM](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.20/OpenGodAI-FreeVPN-Linux-x64.rpm) |
| Linux ARM64 | [DEB](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.20/OpenGodAI-FreeVPN-Linux-arm64.deb) · [RPM](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.20/OpenGodAI-FreeVPN-Linux-arm64.rpm) |

[按设备下载](README.md) · [隐私政策](PRIVACY.md) · [安全与校验](SECURITY.md) · [源码与许可](https://github.com/opengodai/OpenGodAI-FreeVPN/tree/main)

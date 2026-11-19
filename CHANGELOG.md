# 更新记录

由 OpenGodAI（[@opengodai](https://github.com/opengodai)）一人独立开发并维护，第三方组件保留原有许可。

[简体中文](docs/i18n/zh-CN/CHANGELOG.md) · [繁體中文](docs/i18n/zh-TW/CHANGELOG.md) · [English](docs/i18n/en/CHANGELOG.md) · [Français](docs/i18n/fr/CHANGELOG.md) · [Deutsch](docs/i18n/de/CHANGELOG.md) · [Nederlands](docs/i18n/nl/CHANGELOG.md) · [Español](docs/i18n/es/CHANGELOG.md) · [Tiếng Việt](docs/i18n/vi/CHANGELOG.md) · [한국어](docs/i18n/ko/CHANGELOG.md)

## 0.1.13 平台增补与文档同步 · 2026-11-20

- 新增 Windows 原生 ARM64 安装包，单独使用匹配的官方 Xray 与 Wintun 资源。
- 新增 Linux ARM64、x64 RPM，保留现有 DEB，不提供 AppImage。RPM 添加包内 OpenPGP 签名，另附补充发布清单签名。
- 同步独立作者署名，以及与客户端一致的九语言 README、隐私、安全与更新说明。
- 仓库加入现有白鸽 Logo、Linux 原生启动和 Android 模拟器的界面图片，并注明来源和验证范围。
- 明确 M5、M5 Pro、M5 Max、M5 Ultra 使用同一 M5 系列编译目标，实机验收覆盖 M5 Max；当前安装的 Mac、Mac 安装包、权限助手和连接保持不变，不提供 Intel Mac 包。
- 保留原始 0.1.13 安装包、源码和校验清单。新增平台使用补充源码包及 `SHA256SUMS-platforms.txt` 和分离签名。

新构建完成的架构、签名和文件校验不代替 Windows 或 Linux VPN 真机连接验收。具体安装范围见 [README](README.md)。

## 0.1.13 原始发布 · 2026-11-20

[GitHub 发布](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/tag/v0.1.13)

- 桌面页头、返回和操作区与正文使用一致的居中布局。
- Android 节点搜索与返回分离，修正状态栏安全区，提供组件更新入口。
- Android 系统返回按钮与边缘手势接入键盘、弹窗、未保存修改和页面导航；首页返回进入后台。
- Mac 安装受限的 root 所有 VPN 助手，完成首次或更新授权后，连接与断开无需重复输入管理员密码。
- 关闭客户端核心日志、事件日志与持久流量历史；删除已知旧文件，当前统计只保存在内存，保留必要配置与网络恢复状态。
- 原创改动使用 AGPL-3.0-only，保留此前 MIT 授权和第三方声明，附对应源码与签名校验清单。
- 原始分发包括 Mac M5 系列 DMG/ZIP、Android ARM64 APK、Windows x64 EXE、Linux ARM64/x64 DEB。

### 原始验收记录

- 后端 93 项测试与共享界面回归通过。
- Mac 实际连接、两轮断开重连及授权节点切换通过 HTTPS 验证。
- Android 四项原生布局与导航检查通过，并覆盖屏幕边缘返回手势；物理手机验收待补充。
- Linux 两种架构的 DEB 安装和原生界面启动通过；x64 用户空间通过 Rosetta 运行，实际 VPN 隧道待验收。
- Windows 实机运行及其他未测试设备的验收待补充。

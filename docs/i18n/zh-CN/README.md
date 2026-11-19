<p align="center"><img src="../../../docs/images/logo.png" width="96" alt="OpenGodAI FreeVPN"></p>

# OpenGodAI FreeVPN

[简体中文](../../../docs/i18n/zh-CN/README.md) · [繁體中文](../../../docs/i18n/zh-TW/README.md) · [English](../../../docs/i18n/en/README.md) · [Français](../../../docs/i18n/fr/README.md) · [Deutsch](../../../docs/i18n/de/README.md) · [Nederlands](../../../docs/i18n/nl/README.md) · [Español](../../../docs/i18n/es/README.md) · [Tiếng Việt](../../../docs/i18n/vi/README.md) · [한국어](../../../docs/i18n/ko/README.md)

由 **[OpenGodAI（@opengodai）](https://github.com/opengodai)** 一人独立开发并维护；第三方组件保留各自的版权和许可。

基于 Rust、Tauri、Leptos 和官方 Xray-core 的跨平台 VPN 客户端。界面支持本页所列的九种语言。

**0.1.13** · [按设备下载](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/tag/v0.1.13)

当前仓库与 GitHub 发布均为私有，下载需要获授权的 GitHub 账号。

## 按设备下载

| 操作系统 | 处理器 | 安装包 | 验证范围 |
| --- | --- | --- | --- |
| macOS | M5 / M5 Pro / M5 Max / M5 Ultra · ARM64 | [DMG](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.13/OpenGodAI-FreeVPN-macOS-M5-Max.dmg) · [ZIP](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.13/OpenGodAI-FreeVPN-macOS-M5-Max.zip) | M5 系列指令集兼容；已在 M5 Max 验证实际连接。 |
| Android | ARM64 / arm64-v8a | [APK](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.13/OpenGodAI-FreeVPN-Android-arm64.apk) | 最低系统声明为 Android 7.0；需要 64 位 ARM64 系统，已完成模拟器验证，真机待验收。 |
| Windows | x64 / x86_64 | [EXE](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.13/OpenGodAI-FreeVPN-Windows-x64-setup.exe) | 已构建并完成签名及架构校验；Windows 真机运行待验收。 |
| Windows | ARM64 / aarch64 | [EXE](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.13/OpenGodAI-FreeVPN-Windows-arm64-setup.exe) | 已构建并完成签名及架构校验；Windows 真机运行待验收。 |
| Linux | x64 / amd64 / x86_64 | [DEB](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.13/OpenGodAI-FreeVPN-Linux-x64.deb) · [RPM](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.13/OpenGodAI-FreeVPN-Linux-x64.rpm) | DEB 在 Ubuntu 24.04 验证；RPM 在 Fedora 45 检查安装与启动；实际 VPN 隧道待验收。 |
| Linux | ARM64 / aarch64 | [DEB](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.13/OpenGodAI-FreeVPN-Linux-arm64.deb) · [RPM](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.13/OpenGodAI-FreeVPN-Linux-arm64.rpm) | DEB 在 Ubuntu 24.04 验证；RPM 在 Fedora 45 检查安装与启动；实际 VPN 隧道待验收。 |

当前 Mac 包使用 apple-m5 目标，M5、M5 Pro、M5 Max、M5 Ultra 共用；文件名中的 M5-Max 来自验收机器，未逐款真机测试。M1～M4 等其他芯片不在本包兼容保证内，不提供 Intel Mac。iOS/iPadOS 尚无可安装版本。Linux 提供 DEB 和 RPM，不提供 AppImage；RPM 要求 glibc 2.39 或更新版本及 WebKitGTK 4.1 等依赖，不代表兼容所有 RPM 发行版。

[Apple M5 Pro / M5 Max](https://www.apple.com/newsroom/2026/03/apple-debuts-m5-pro-and-m5-max-to-supercharge-the-most-demanding-pro-workflows/) · [Apple M5 Ultra](https://www.apple.com/mac-studio/) · [LLVM apple-m5](https://github.com/llvm/llvm-project/blob/main/llvm/lib/TargetParser/Host.cpp)

## 安装与更新

**macOS:** 打开 DMG 或解压 ZIP，将应用放入“应用程序”。首次或更新后安装受限 VPN 助手需要授权，之后日常连接不再重复申请密码。当前签名未公证，可能有系统信任提示。

**Android:** 安装 ARM64 APK，并确认系统安装来源与 VPN 权限。更新应使用相同应用标识和兼容签名，避免先卸载或清除数据。

**Windows:** 选择 x64 或 ARM64 安装程序，当前使用本地自签名证书，可能出现 SmartScreen 或权限提示。

**Linux:** 按发行版与处理器选择下列一个命令；需要图形桌面及包声明的依赖。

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

## 开始使用

1. 在工作台导入自有或获授权的节点，或添加服务商的订阅链接。
2. 选择节点即可连接；点击蛋或白鸽可连接、断开，选择其他节点会断开并重连。
3. Android 系统返回先处理键盘、弹窗和未保存修改，再返回上级；首页返回进入后台。

客户端不预装节点，也没有内置会员购买或支付。节点费用和设备数量以服务商条款为准。

## 界面截图

Linux ARM64 原生启动截图与 Android 模拟器的节点、组件更新截图，均来自 0.1.13 验收；界面语言为简体中文，不含客户节点或账号。截图不代表 Windows 或其他设备已实测。

![Linux ARM64](../../../docs/images/linux-arm64-home.png)

<p><img src="../../../docs/images/android-nodes.png" width="300" alt="界面截图 · Android"> <img src="../../../docs/images/android-updates.png" width="300" alt="界面截图 · Android"></p>

## 隐私政策

无广告、广告 SDK、使用遥测或崩溃自动上传。不保存访问、DNS 查询、核心日志、连接事件或流量会话历史。日志强制关闭；当前流量与有限图表仅保存在内存，断开后清除。

保留用户导入的配置、订阅、偏好、安全密钥和恢复网络所必需的状态。升级删除已知旧日志及流量历史，不保证清除 SSD 或备份中的旧数据。不同设备分别保存自己的配置。

订阅、DNS、VPN 节点、连接验证、诊断和更新会联系对应服务；操作系统及外部提供方有独立的数据政策。当前源码隐私实现未经独立零日志审计。外部服务的账户、订单和支付应以其政策为准。

[隐私政策](../../../docs/i18n/zh-CN/PRIVACY.md)

## 安全与校验

发布文件使用 SHA-256 清单及 Ed25519 OpenPGP 签名。请先通过可信渠道核对公钥指纹，再在完整发布目录验证清单与补充清单；仅一起下载公钥和文件不能建立独立信任。Android 保留已有 APK 签名，Mac 为未公证的 ad-hoc 签名，Windows 为非公共 CA 的自签名 Authenticode，Linux 包由发布清单签名覆盖。

程序使用受约束的原生 IPC、CSP、配置校验及分离的特权助手。组件通过 TLS 和官方 SHA-256 校验，仍须信任操作系统及上游；源码与签名不保证阻止所有修改、破解或重新打包。项目尚未经过独立安全审计。私钥加密保存于仓库外，不随安装包分发。

[安全与校验](../../../docs/i18n/zh-CN/SECURITY.md)

## 源码与许可

项目原创改动自 0.1.12 起使用 AGPL-3.0-only，保留此前 MIT 授权和第三方声明。交付安装包时须同时提供相应源码、许可及校验文件；私有仓库不会取消接收者的开源权利。

[AGPL-3.0-only](../../../LICENSE) · [NOTICE](../../../NOTICE) · [源码与许可](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.13/OpenGodAI-FreeVPN-Source-0.1.13-platforms.tar.gz) · [更新记录](../../../docs/i18n/zh-CN/CHANGELOG.md)

## 反馈

通过获授权的私有仓库渠道反馈操作系统、设备架构、应用版本和错误码，勿发送密码、完整订阅链接、节点凭据或私钥。

[构建与开发说明](../../../docs/DEVELOPMENT.md)

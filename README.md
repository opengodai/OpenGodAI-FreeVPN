<p align="center"><img src="docs/images/logo.png" width="96" alt="OpenGodAI FreeVPN"></p>

# OpenGodAI FreeVPN

[简体中文](docs/i18n/zh-CN/README.md) · [繁體中文](docs/i18n/zh-TW/README.md) · [English](docs/i18n/en/README.md) · [Français](docs/i18n/fr/README.md) · [Deutsch](docs/i18n/de/README.md) · [Nederlands](docs/i18n/nl/README.md) · [Español](docs/i18n/es/README.md) · [Tiếng Việt](docs/i18n/vi/README.md) · [한국어](docs/i18n/ko/README.md)

由 **[OpenGodAI（@opengodai）](https://github.com/opengodai)** 一人独立开发并维护；第三方组件保留各自的版权和许可。

支持多种设备与九种界面语言的 VPN 客户端。

**0.1.16** · [按设备下载](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/latest)

当前仓库与 GitHub 发布均为私有，下载需要获授权的 GitHub 账号。

## 当前功能

功能以所安装版本与系统支持为准。

- 连接：统一管理节点与订阅，支持导入、搜索、分组和一键检测全部节点延迟。
- 工作台：网络诊断、实时流量与虚拟浏览器。
- 设置：网络、DNS、分流、主题及九语言；关于、更新与隐私协议集中展示。
- 国家与地区旗帜保留原始比例；蛋与白鸽可拖动，拖动不会触发连接。
- 桌面托盘可切换节点，当前节点联网验证通过后显示绿色状态。

## 按设备下载

| 操作系统 | 处理器 | 版本 | 安装包 |
| --- | --- | --- | --- |
| macOS | Apple Silicon · ARM64 | 0.1.16 | [DMG](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.16/OpenGodAI-FreeVPN-macOS-arm64.dmg) · [ZIP](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.16/OpenGodAI-FreeVPN-macOS-arm64.zip) |
| Android | ARM64 / arm64-v8a | 0.1.16 | [APK](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.16/OpenGodAI-FreeVPN-Android-arm64.apk) |
| Windows | x64 / x86_64 | 0.1.16 | [EXE](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.16/OpenGodAI-FreeVPN-Windows-x64-setup.exe) |
| Windows | ARM64 / aarch64 | 0.1.16 | [EXE](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.16/OpenGodAI-FreeVPN-Windows-arm64-setup.exe) |
| Linux | x64 / amd64 / x86_64 | 0.1.16 | [DEB](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.16/OpenGodAI-FreeVPN-Linux-x64.deb) · [RPM](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.16/OpenGodAI-FreeVPN-Linux-x64.rpm) |
| Linux | ARM64 / aarch64 | 0.1.16 | [DEB](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.16/OpenGodAI-FreeVPN-Linux-arm64.deb) · [RPM](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.16/OpenGodAI-FreeVPN-Linux-arm64.rpm) |

安装前请核对操作系统、处理器与版本要求。

## 安装与更新

**macOS:** macOS 13.0+ · 打开 DMG 或解压 ZIP，将应用放入“应用程序”。

**Android:** Android 8.0+ · 安装 ARM64 APK，按系统提示允许安装并确认 VPN 权限。 新构建更换了签名：旧版请先导出配置，再卸载并重新安装。

**Windows:** 根据设备选择 x64 或 ARM64 安装程序，打开后按提示安装。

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

### macOS 连接说明

当前 macOS 版通过 OpenGodAI 本机网络助手建立隧道并配置连接所需的路由；安装或首次运行助手时，系统可能要求管理员授权。此连接不会在“系统设置 > VPN”中注册为独立配置，因此该列表里不会出现 OpenGodAI。连接前请先断开其他正在运行的 VPN，避免路由冲突。

## 开始使用

1. 导入自有或获授权的节点，或添加服务商的订阅链接。
2. 选择节点即可连接；点击蛋或白鸽可连接、断开，选择其他节点会断开并重连。
3. Android 系统返回先处理键盘、弹窗和未保存修改，再返回上级；首页返回进入后台。

客户端不预装节点，也没有内置会员购买或支付。节点费用和设备数量以服务商条款为准。

## 界面截图

0.1.16 · 连接 · 工作台 · 设置

<table><tr><th>连接</th><th>工作台</th><th>设置</th></tr><tr><td><img src="docs/images/connection.png" width="260" alt="连接"></td><td><img src="docs/images/workbench.png" width="260" alt="工作台"></td><td><img src="docs/images/settings.png" width="260" alt="设置"></td></tr></table>

## 隐私政策

无广告、不收集使用遥测。VPN 层不持久保存访问或 DNS 查询日志；浏览器会话数据、必要联网请求及删除方式见隐私政策。

各设备仅保留使用所需的节点、订阅和个人设置。

节点、订阅、DNS 及其他外部服务的数据处理以对应服务商的隐私政策为准。

[隐私政策](docs/i18n/zh-CN/PRIVACY.md)

## 源码与许可

本项目原创代码采用 AGPL-3.0-only，第三方组件保留各自的许可与声明。交付安装包时须同时提供相应源码、许可及校验文件；私有仓库不会取消接收者的开源权利。

[AGPL-3.0-only](LICENSE) · [NOTICE](NOTICE) · [源码与许可](https://github.com/opengodai/OpenGodAI-FreeVPN/tree/main) · [更新记录](docs/i18n/zh-CN/CHANGELOG.md)

## 反馈

通过获授权的私有仓库渠道反馈操作系统、设备架构、应用版本和错误码，勿发送密码、完整订阅链接、节点凭据或私钥。

联系邮箱: [OpenGodAI@gmail.com](mailto:OpenGodAI@gmail.com)

© 2026 OpenGodAI · [开发者声明](docs/i18n/zh-CN/AUTHORS.md) · [使用条款](docs/i18n/zh-CN/TERMS.md)

### 团队路由二维码

在路由设置中选择“从二维码合并路由到草稿”。Android 可以使用相机或选择二维码图片，桌面端选择图片。使用包含 Xray 路由数组的原生规则码；网页入口码请用手机浏览器打开。检查草稿中的规则顺序后保存。导入的规则优先匹配，已有的其他规则排在后面。节点与订阅仍通过原有的节点导入入口管理。

Android 的“金融应用绕过 VPN”可按需开启，默认关闭。每次新建 VPN 会话时根据已知金融包名设置系统直连例外。安装目录中的新应用后需要重连，系统始终开启 VPN 的阻断策略仍由 Android 管理。

在「路由设置」选择「团队广告过滤与国内直连」可直接预览内置策略。保存前可检查广告阻断、Google 代理、中国大陆及局域网直连的匹配顺序。此策略随客户端版本分发，同版本团队成员无需另外下载规则。Android 的金融应用系统直连例外仍需单独开启。

团队规则草稿显示来源版本；切换内置版本会替换受管理的规则，保留其他自建规则。「预览上一版团队规则」可在保存前检查回退效果。旧版本中未标记来源的规则，仅在完整匹配已知的原始团队规则前缀时自动迁移。

Android 可输入额外直连包名，也可指定强制经过 VPN 的包名（优先级更高）。修改后保存并重新连接。「读取当前会话直连包名」显示本次成功加入系统 VPN 排除列表的包名。此列表仅在设备内存中读取。

在「路由设置 → 规则顺序」中，点「编辑」可以同时修改一条规则的域名、IP/CIDR、端口、TCP/UDP 和出站动作，位置和启用状态保留。「应用到草稿」后可继续检查，再点「保存设置」校验并保存。点「复制规则」会在原规则下方插入一份独立副本。修改团队规则的匹配条件或名称后，该条目作为自定义规则保留。Xray 按从上到下的顺序匹配，需要优先生效的例外可用上移按钮调整。

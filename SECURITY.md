# 安全、权限与发布校验

维护者为独立开发者 OpenGodAI（[@opengodai](https://github.com/opengodai)）。当前版本、安装包和设备适配范围见 [README](README.md)。项目尚未经过独立安全审计。

## 校验下载文件

正式发布的文件带有 SHA-256 校验清单及 Ed25519 OpenPGP 分离签名。首次信任公钥前，应通过已信任的渠道核对指纹；与安装包放在一起下载的公钥本身不能建立独立的信任。

发布公钥指纹：

```text
29B7C42691EC31F7B444B386FE6CE9E95925240A
```

在包含完整发布文件的目录中执行：

```sh
gpg --import release-key.asc
gpg --fingerprint 29B7C42691EC31F7B444B386FE6CE9E95925240A
gpg --verify SHA256SUMS.txt.asc SHA256SUMS.txt
gpg --verify SHA256SUMS-platforms.txt.asc SHA256SUMS-platforms.txt
sha256sum --check SHA256SUMS.txt
sha256sum --check SHA256SUMS-platforms.txt
```

macOS 的校验清单检查命令为：

```sh
shasum -a 256 --check SHA256SUMS.txt
shasum -a 256 --check SHA256SUMS-platforms.txt
```

只有签名、可信指纹和文件哈希均匹配后，校验才完整。校验清单中的源码、说明和公钥文件同样应保留。

## 各平台签名

| 平台 | 当前发布签名 | 信任边界 |
| --- | --- | --- |
| macOS M5 优化版 | 免费 ad-hoc 签名，另有发布清单签名 | 不等于 Apple Developer ID；未公证，可能出现系统信任提示 |
| Android ARM64 | 保留已有 APK 签名身份，另有发布清单签名 | 更新需使用兼容签名；系统首次 VPN 授权仍需确认 |
| Windows x64 / ARM64 | 本地自签名 Authenticode，另有发布清单签名 | 非公共 CA 证书，不保证消除 SmartScreen 或管理员提示；不要将其安装为系统受信任根证书 |
| Linux ARM64 / x64 DEB、RPM | 发布清单的 OpenPGP 签名；RPM 另有内嵌 OpenPGP 签名 | 按可信公钥核对签名及文件哈希；未提供 AppImage |
| iOS / iPadOS | 尚无可安装发布版本 | 不能使用 Mac 的 ad-hoc 自签名代替 iOS VPN 扩展的有效签名与描述文件 |

发布私钥在仓库外加密保存，口令由维护者本机钥匙串保护，并通过标准输入传递给签名工具。客户收到的公钥文件不包含私钥。

核对上述指纹后，RPM 用户还可导入公钥并检查包的内嵌签名：

```sh
sudo rpm --import release-key.asc
rpm -Kv OpenGodAI-FreeVPN-Linux-arm64.rpm
rpm -Kv OpenGodAI-FreeVPN-Linux-x64.rpm
```

## 运行与更新权限

客户端使用受约束的原生 IPC、Web CSP、严格的配置导入校验及与界面分离的隧道权限助手。Mac 本地控制套接字限制为当前用户的固定 VPN 操作，不提供任意 shell 执行或 TCP 管理接口。

桌面组件更新通过 TLS 获取官方发布并验证 SHA-256；来自同一上游账号的文件和校验值不能排除该上游账号被入侵的风险。Android 原生核心和规则随签名 APK 更新。

权限、隧道 API、签名和更新方式遵循操作系统机制。统一界面不等于所有架构均有安装包，或所有平台的网络恢复、休眠、后台运行和泄漏场景均已验收。

## macOS 连接授权

首次设置会安装经过签名验证、由 root 持有的应用副本：

```text
/Library/PrivilegedHelperTools/OpenGodAI-FreeVPN-Helper.app
```

受限 sudoers 规则只授权对应用户调用该固定助手的两个入口：启动经校验的 VPN 监督进程，以及恢复其网络状态。它不授予通用 shell、任意可执行文件、SETENV 或以 root 运行图形界面的权限。

每次请求均核对运行中图形进程的内核代码签名哈希，并将 sudo 调用者绑定到该图形进程的用户。核心、配置和资源校验仍在特权监督进程中执行。正常连接与断开采用非交互授权，不保存管理员密码；应用代码更新后需要重新验证、更新助手。

删除应用不会自动删除这项系统授权。停用本软件时，由管理员移除助手以及以下规则文件：

```text
/private/etc/sudoers.d/opengodai-freevpn
```

## 防篡改与安全反馈

签名帮助验证发布来源及发现文件篡改。开源允许阅读、修改和重新编译，不保证阻止所有破解、复制或重新打包。修改版分发须遵守 AGPL-3.0-only 和第三方许可。

“零信任”是持续收紧权限与校验边界的工程方向，不表示操作系统、节点或上游依赖的信任关系已经消失。客户端数据处理见 [PRIVACY.md](PRIVACY.md)。

漏洞请通过维护者的获授权私有渠道反馈。请仅提供最小复现信息，勿公开节点凭据、订阅密钥、私钥或未修复漏洞的敏感细节。

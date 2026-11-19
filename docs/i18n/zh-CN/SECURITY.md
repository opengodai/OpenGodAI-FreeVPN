# 安全与校验

[简体中文](../../../docs/i18n/zh-CN/SECURITY.md) · [繁體中文](../../../docs/i18n/zh-TW/SECURITY.md) · [English](../../../docs/i18n/en/SECURITY.md) · [Français](../../../docs/i18n/fr/SECURITY.md) · [Deutsch](../../../docs/i18n/de/SECURITY.md) · [Nederlands](../../../docs/i18n/nl/SECURITY.md) · [Español](../../../docs/i18n/es/SECURITY.md) · [Tiếng Việt](../../../docs/i18n/vi/SECURITY.md) · [한국어](../../../docs/i18n/ko/SECURITY.md)

由 **[OpenGodAI（@opengodai）](https://github.com/opengodai)** 一人独立开发并维护；第三方组件保留各自的版权和许可。

发布文件使用 SHA-256 清单及 Ed25519 OpenPGP 签名。请先通过可信渠道核对公钥指纹，再在完整发布目录验证清单与补充清单；仅一起下载公钥和文件不能建立独立信任。Android 保留已有 APK 签名，Mac 为未公证的 ad-hoc 签名，Windows 为非公共 CA 的自签名 Authenticode，Linux 包由发布清单签名覆盖。

```text
29B7C42691EC31F7B444B386FE6CE9E95925240A
```

```sh
gpg --import release-key.asc
gpg --fingerprint 29B7C42691EC31F7B444B386FE6CE9E95925240A
gpg --verify SHA256SUMS.txt.asc SHA256SUMS.txt
gpg --verify SHA256SUMS-platforms.txt.asc SHA256SUMS-platforms.txt
sha256sum --check SHA256SUMS.txt
sha256sum --check SHA256SUMS-platforms.txt
# macOS
shasum -a 256 --check SHA256SUMS.txt
shasum -a 256 --check SHA256SUMS-platforms.txt

# RPM
sudo rpm --import release-key.asc
rpm -Kv OpenGodAI-FreeVPN-Linux-arm64.rpm
rpm -Kv OpenGodAI-FreeVPN-Linux-x64.rpm
```

程序使用受约束的原生 IPC、CSP、配置校验及分离的特权助手。组件通过 TLS 和官方 SHA-256 校验，仍须信任操作系统及上游；源码与签名不保证阻止所有修改、破解或重新打包。项目尚未经过独立安全审计。私钥加密保存于仓库外，不随安装包分发。

Mac 权限助手由 root 持有，仅授权固定的启动和网络恢复入口；核对运行中界面的代码签名哈希与调用者用户，不保存管理员密码。更换应用代码后须更新助手。卸载应用不会自动移除该授权；停用时由管理员移除以下助手与规则文件。

```text
/Library/PrivilegedHelperTools/OpenGodAI-FreeVPN-Helper.app
/private/etc/sudoers.d/opengodai-freevpn
```

通过获授权的私有仓库渠道反馈操作系统、设备架构、应用版本和错误码，勿发送密码、完整订阅链接、节点凭据或私钥。

[隐私政策](PRIVACY.md) · [按设备下载](README.md)

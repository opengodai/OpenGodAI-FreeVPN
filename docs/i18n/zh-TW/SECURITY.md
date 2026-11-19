# 安全與驗證

[简体中文](../../../docs/i18n/zh-CN/SECURITY.md) · [繁體中文](../../../docs/i18n/zh-TW/SECURITY.md) · [English](../../../docs/i18n/en/SECURITY.md) · [Français](../../../docs/i18n/fr/SECURITY.md) · [Deutsch](../../../docs/i18n/de/SECURITY.md) · [Nederlands](../../../docs/i18n/nl/SECURITY.md) · [Español](../../../docs/i18n/es/SECURITY.md) · [Tiếng Việt](../../../docs/i18n/vi/SECURITY.md) · [한국어](../../../docs/i18n/ko/SECURITY.md)

由 **[OpenGodAI（@opengodai）](https://github.com/opengodai)** 一人獨立開發與維護；第三方元件保留各自的著作權與授權。

發布檔案附 SHA-256 清單與 Ed25519 OpenPGP 簽章。請先經可信管道核對公鑰指紋，再於完整發布目錄驗證清單與補充清單；一起下載公鑰與檔案本身無法建立獨立信任。Android 保留 APK 簽章，Mac 使用未公證的 ad-hoc 簽章，Windows 使用非公共 CA 的自簽 Authenticode，Linux 套件由發布清單簽章涵蓋。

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

程式使用受約束的原生 IPC、CSP、設定驗證與獨立權限助手。元件透過 TLS 及官方 SHA-256 驗證，仍需信任作業系統與上游；原始碼與簽章無法保證阻止所有修改、破解或重新封裝。尚未通過獨立安全稽核。私鑰在儲存庫外加密保存，不隨套件散布。

Mac 助手由 root 持有，只授權固定的啟動與網路復原入口；核對執行中介面的程式碼簽章雜湊與使用者，不儲存管理員密碼。應用程式程式碼更新後須更新助手。解除安裝應用程式不會自動移除此授權；停用時由管理員移除以下助手及規則檔。

```text
/Library/PrivilegedHelperTools/OpenGodAI-FreeVPN-Helper.app
/private/etc/sudoers.d/opengodai-freevpn
```

請透過獲授權的私人管道提供作業系統、裝置架構、版本與錯誤碼，勿傳送密碼、完整訂閱連結、節點憑證或私鑰。

[隱私政策](PRIVACY.md) · [依裝置下載](README.md)

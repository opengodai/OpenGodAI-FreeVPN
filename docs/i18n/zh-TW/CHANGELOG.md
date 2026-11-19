# 更新記錄

[简体中文](../../../docs/i18n/zh-CN/CHANGELOG.md) · [繁體中文](../../../docs/i18n/zh-TW/CHANGELOG.md) · [English](../../../docs/i18n/en/CHANGELOG.md) · [Français](../../../docs/i18n/fr/CHANGELOG.md) · [Deutsch](../../../docs/i18n/de/CHANGELOG.md) · [Nederlands](../../../docs/i18n/nl/CHANGELOG.md) · [Español](../../../docs/i18n/es/CHANGELOG.md) · [Tiếng Việt](../../../docs/i18n/vi/CHANGELOG.md) · [한국어](../../../docs/i18n/ko/CHANGELOG.md)

由 **[OpenGodAI（@opengodai）](https://github.com/opengodai)** 一人獨立開發與維護；第三方元件保留各自的著作權與授權。

## 0.1.13 · 2026-11-20

平台增補：新增 Windows ARM64 與 Linux ARM64/x64 RPM；同步九語言文件、獨立作者署名及介面圖片。Mac 本機與原有套件保持不變。

| 作業系統 | 安裝套件 | 驗證範圍 |
| --- | --- | --- |
| Windows ARM64 | [EXE](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.13/OpenGodAI-FreeVPN-Windows-arm64-setup.exe) | 已建置並驗證簽章與架構；Windows 實機執行仍待驗收。 |
| Linux ARM64 | [RPM](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.13/OpenGodAI-FreeVPN-Linux-arm64.rpm) | DEB 於 Ubuntu 24.04 驗證；RPM 於 Fedora 45 檢查安裝與啟動；實際 VPN 通道待驗收。 |
| Linux x64 | [RPM](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.13/OpenGodAI-FreeVPN-Linux-x64.rpm) | DEB 於 Ubuntu 24.04 驗證；RPM 於 Fedora 45 檢查安裝與啟動；實際 VPN 通道待驗收。 |

目前 Mac 套件使用 apple-m5 目標，供 M5、M5 Pro、M5 Max、M5 Ultra 共用；檔名的 M5-Max 來自驗收機器，尚未逐款實測。M1～M4 等其他晶片不在相容保證內，不提供 Intel Mac 版本。iOS/iPadOS 尚無可安裝版本。Linux 提供 DEB 與 RPM，不提供 AppImage；RPM 需要 glibc 2.39 以上及 WebKitGTK 4.1 等相依套件，不代表支援所有 RPM 發行版。

發布檔案附 SHA-256 清單與 Ed25519 OpenPGP 簽章。請先經可信管道核對公鑰指紋，再於完整發布目錄驗證清單與補充清單；一起下載公鑰與檔案本身無法建立獨立信任。Android 保留 APK 簽章，Mac 使用未公證的 ad-hoc 簽章，Windows 使用非公共 CA 的自簽 Authenticode，Linux 套件由發布清單簽章涵蓋。

[依裝置下載](README.md) · [隱私政策](PRIVACY.md) · [安全與驗證](SECURITY.md) · [原始碼與授權](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.13/OpenGodAI-FreeVPN-Source-0.1.13-platforms.tar.gz)

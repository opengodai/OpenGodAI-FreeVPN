<p align="center"><img src="../../../docs/images/logo.png" width="96" alt="OpenGodAI FreeVPN"></p>

# OpenGodAI FreeVPN

[简体中文](../../../docs/i18n/zh-CN/README.md) · [繁體中文](../../../docs/i18n/zh-TW/README.md) · [English](../../../docs/i18n/en/README.md) · [Français](../../../docs/i18n/fr/README.md) · [Deutsch](../../../docs/i18n/de/README.md) · [Nederlands](../../../docs/i18n/nl/README.md) · [Español](../../../docs/i18n/es/README.md) · [Tiếng Việt](../../../docs/i18n/vi/README.md) · [한국어](../../../docs/i18n/ko/README.md)

由 **[OpenGodAI（@opengodai）](https://github.com/opengodai)** 一人獨立開發與維護；第三方元件保留各自的著作權與授權。

使用 Rust、Tauri、Leptos 與官方 Xray-core 的跨平台 VPN 用戶端。介面支援本頁列出的九種語言。

**0.1.13** · [依裝置下載](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/tag/v0.1.13)

目前儲存庫與 GitHub 發布均為私人，下載需要獲授權的 GitHub 帳號。

## 依裝置下載

| 作業系統 | 處理器 | 安裝套件 | 驗證範圍 |
| --- | --- | --- | --- |
| macOS | M5 / M5 Pro / M5 Max / M5 Ultra · ARM64 | [DMG](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.13/OpenGodAI-FreeVPN-macOS-M5-Max.dmg) · [ZIP](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.13/OpenGodAI-FreeVPN-macOS-M5-Max.zip) | 相容 M5 系列指令集；已在 M5 Max 驗證實際連線。 |
| Android | ARM64 / arm64-v8a | [APK](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.13/OpenGodAI-FreeVPN-Android-arm64.apk) | 最低宣告系統為 Android 7.0；需要 64 位元 ARM64 系統，已通過模擬器驗證，實機待驗收。 |
| Windows | x64 / x86_64 | [EXE](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.13/OpenGodAI-FreeVPN-Windows-x64-setup.exe) | 已建置並驗證簽章與架構；Windows 實機執行仍待驗收。 |
| Windows | ARM64 / aarch64 | [EXE](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.13/OpenGodAI-FreeVPN-Windows-arm64-setup.exe) | 已建置並驗證簽章與架構；Windows 實機執行仍待驗收。 |
| Linux | x64 / amd64 / x86_64 | [DEB](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.13/OpenGodAI-FreeVPN-Linux-x64.deb) · [RPM](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.13/OpenGodAI-FreeVPN-Linux-x64.rpm) | DEB 於 Ubuntu 24.04 驗證；RPM 於 Fedora 45 檢查安裝與啟動；實際 VPN 通道待驗收。 |
| Linux | ARM64 / aarch64 | [DEB](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.13/OpenGodAI-FreeVPN-Linux-arm64.deb) · [RPM](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.13/OpenGodAI-FreeVPN-Linux-arm64.rpm) | DEB 於 Ubuntu 24.04 驗證；RPM 於 Fedora 45 檢查安裝與啟動；實際 VPN 通道待驗收。 |

目前 Mac 套件使用 apple-m5 目標，供 M5、M5 Pro、M5 Max、M5 Ultra 共用；檔名的 M5-Max 來自驗收機器，尚未逐款實測。M1～M4 等其他晶片不在相容保證內，不提供 Intel Mac 版本。iOS/iPadOS 尚無可安裝版本。Linux 提供 DEB 與 RPM，不提供 AppImage；RPM 需要 glibc 2.39 以上及 WebKitGTK 4.1 等相依套件，不代表支援所有 RPM 發行版。

[Apple M5 Pro / M5 Max](https://www.apple.com/newsroom/2026/03/apple-debuts-m5-pro-and-m5-max-to-supercharge-the-most-demanding-pro-workflows/) · [Apple M5 Ultra](https://www.apple.com/mac-studio/) · [LLVM apple-m5](https://github.com/llvm/llvm-project/blob/main/llvm/lib/TargetParser/Host.cpp)

## 安裝與更新

**macOS:** 開啟 DMG 或解壓 ZIP，將應用程式放入「應用程式」。首次或更新後安裝受限 VPN 助手需要授權，之後日常連線不再重複要求密碼。目前簽章未經公證，可能顯示系統信任提示。

**Android:** 安裝 ARM64 APK，確認安裝來源與 VPN 權限。更新時請使用相同應用程式識別碼與相容簽章，避免先解除安裝或清除資料。

**Windows:** 選擇 x64 或 ARM64 安裝程式；目前使用本機自簽憑證，可能顯示 SmartScreen 或權限提示。

**Linux:** 依發行版與處理器選擇下列其中一個指令；需要圖形桌面與套件宣告的相依項目。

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

## 開始使用

1. 在工作台匯入自有或獲授權的節點，或加入服務商的訂閱連結。
2. 選擇節點即可連線；點擊蛋或白鴿可連線、斷線，選擇其他節點會斷線後重新連線。
3. Android 系統返回優先處理鍵盤、對話框與未儲存修改，再返回上一層；首頁返回會進入背景。

用戶端不預裝節點，也沒有內建會員購買或付款。節點費用與裝置數量依服務商條款而定。

## 介面截圖

Linux ARM64 原生啟動截圖，以及 Android 模擬器的節點與元件更新截圖，均取自 0.1.13 驗收；介面為簡體中文，不含客戶節點或帳號。不代表 Windows 或其他裝置已實測。

![Linux ARM64](../../../docs/images/linux-arm64-home.png)

<p><img src="../../../docs/images/android-nodes.png" width="300" alt="介面截圖 · Android"> <img src="../../../docs/images/android-updates.png" width="300" alt="介面截圖 · Android"></p>

## 隱私政策

無廣告、廣告 SDK、使用遙測或自動上傳當機資料。不儲存瀏覽、DNS 查詢、核心日誌、連線事件或流量工作階段歷史。日誌強制關閉；目前流量與有限圖表僅存於記憶體，斷線後清除。

保留使用者匯入的設定、訂閱、偏好、安全金鑰及網路復原必要狀態。升級會刪除已知舊日誌與流量歷史，但不保證抹除 SSD 或備份的舊資料。各裝置分別儲存設定。

訂閱、DNS、VPN 節點、連線驗證、診斷與更新會聯絡對應服務；作業系統與外部供應商各有資料政策。此原始碼實作尚未通過獨立零日誌稽核。外部帳號、訂單與付款依其政策處理。

[隱私政策](../../../docs/i18n/zh-TW/PRIVACY.md)

## 安全與驗證

發布檔案附 SHA-256 清單與 Ed25519 OpenPGP 簽章。請先經可信管道核對公鑰指紋，再於完整發布目錄驗證清單與補充清單；一起下載公鑰與檔案本身無法建立獨立信任。Android 保留 APK 簽章，Mac 使用未公證的 ad-hoc 簽章，Windows 使用非公共 CA 的自簽 Authenticode，Linux 套件由發布清單簽章涵蓋。

程式使用受約束的原生 IPC、CSP、設定驗證與獨立權限助手。元件透過 TLS 及官方 SHA-256 驗證，仍需信任作業系統與上游；原始碼與簽章無法保證阻止所有修改、破解或重新封裝。尚未通過獨立安全稽核。私鑰在儲存庫外加密保存，不隨套件散布。

[安全與驗證](../../../docs/i18n/zh-TW/SECURITY.md)

## 原始碼與授權

專案原創改動自 0.1.12 起採用 AGPL-3.0-only，保留先前 MIT 授權與第三方聲明。交付套件時須一併提供對應原始碼、授權與驗證檔案；私人儲存庫不會取消接收者的開源權利。

[AGPL-3.0-only](../../../LICENSE) · [NOTICE](../../../NOTICE) · [原始碼與授權](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.13/OpenGodAI-FreeVPN-Source-0.1.13-platforms.tar.gz) · [更新記錄](../../../docs/i18n/zh-TW/CHANGELOG.md)

## 意見回饋

請透過獲授權的私人管道提供作業系統、裝置架構、版本與錯誤碼，勿傳送密碼、完整訂閱連結、節點憑證或私鑰。

[建置與開發說明](../../../docs/DEVELOPMENT.md)

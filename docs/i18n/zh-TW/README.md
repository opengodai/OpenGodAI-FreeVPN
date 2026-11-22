<p align="center"><img src="../../../docs/images/logo.png" width="96" alt="OpenGodAI FreeVPN"></p>

# OpenGodAI FreeVPN

[简体中文](../../../docs/i18n/zh-CN/README.md) · [繁體中文](../../../docs/i18n/zh-TW/README.md) · [English](../../../docs/i18n/en/README.md) · [Français](../../../docs/i18n/fr/README.md) · [Deutsch](../../../docs/i18n/de/README.md) · [Nederlands](../../../docs/i18n/nl/README.md) · [Español](../../../docs/i18n/es/README.md) · [Tiếng Việt](../../../docs/i18n/vi/README.md) · [한국어](../../../docs/i18n/ko/README.md)

由 **[OpenGodAI（@opengodai）](https://github.com/opengodai)** 一人獨立開發與維護；第三方元件保留各自的著作權與授權。

支援多種裝置與九種介面語言的 VPN 用戶端。

**0.1.16** · [依裝置下載](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/latest)

目前儲存庫與 GitHub 發布均為私人，下載需要獲授權的 GitHub 帳號。

## 目前功能

功能依安裝版本與系統支援而定。

- 連線：統一管理節點與訂閱，支援匯入、搜尋、分組與一鍵檢測全部節點延遲。
- 工作台：網路診斷、即時流量與虛擬瀏覽器。
- 設定：網路、DNS、分流、主題與九種語言；關於、更新與隱私協議集中呈現。
- 國家與地區旗幟保留原始比例；蛋與白鴿可拖曳，拖曳不會觸發連線。
- 桌面系統匣可切換節點，目前節點通過連網驗證後顯示綠色狀態。

## 依裝置下載

| 作業系統 | 處理器 | 版本 | 安裝套件 |
| --- | --- | --- | --- |
| macOS | Apple Silicon · ARM64 | 0.1.16 | [DMG](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.16/OpenGodAI-FreeVPN-macOS-arm64.dmg) · [ZIP](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.16/OpenGodAI-FreeVPN-macOS-arm64.zip) |
| Android | ARM64 / arm64-v8a | 0.1.16 | [APK](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.16/OpenGodAI-FreeVPN-Android-arm64.apk) |
| Windows | x64 / x86_64 | 0.1.16 | [EXE](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.16/OpenGodAI-FreeVPN-Windows-x64-setup.exe) |
| Windows | ARM64 / aarch64 | 0.1.16 | [EXE](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.16/OpenGodAI-FreeVPN-Windows-arm64-setup.exe) |
| Linux | x64 / amd64 / x86_64 | 0.1.16 | [DEB](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.16/OpenGodAI-FreeVPN-Linux-x64.deb) · [RPM](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.16/OpenGodAI-FreeVPN-Linux-x64.rpm) |
| Linux | ARM64 / aarch64 | 0.1.16 | [DEB](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.16/OpenGodAI-FreeVPN-Linux-arm64.deb) · [RPM](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.16/OpenGodAI-FreeVPN-Linux-arm64.rpm) |

安裝前請確認作業系統、處理器與版本需求。

## 安裝與更新

**macOS:** macOS 13.0+ · 開啟 DMG 或解壓縮 ZIP，將應用程式放入「應用程式」。

**Android:** Android 8.0+ · 安裝 ARM64 APK，依系統提示允許安裝並確認 VPN 權限。 新建置已更換簽章：舊版請先匯出設定，再解除安裝並重新安裝。

**Windows:** 依裝置選擇 x64 或 ARM64 安裝程式，開啟後依提示安裝。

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

### macOS 連線說明

目前 macOS 版透過 OpenGodAI 本機網路輔助程式建立通道並設定連線所需的路由；安裝或首次執行輔助程式時，系統可能會要求管理員授權。此連線不會在「系統設定 > VPN」中註冊為獨立設定，因此該列表不會出現 OpenGodAI。連線前請先中斷其他正在執行的 VPN，以免路由衝突。

## 開始使用

1. 匯入自有或獲授權的節點，或加入服務商的訂閱連結。
2. 選擇節點即可連線；點擊蛋或白鴿可連線、斷線，選擇其他節點會斷線後重新連線。
3. Android 系統返回優先處理鍵盤、對話框與未儲存修改，再返回上一層；首頁返回會進入背景。

用戶端不預裝節點，也沒有內建會員購買或付款。節點費用與裝置數量依服務商條款而定。

## 介面截圖

0.1.15 · 連線 · 工作台 · 設定

<table><tr><th>連線</th><th>工作台</th><th>設定</th></tr><tr><td><img src="../../../docs/images/connection.png" width="260" alt="連線"></td><td><img src="../../../docs/images/workbench.png" width="260" alt="工作台"></td><td><img src="../../../docs/images/settings.png" width="260" alt="設定"></td></tr></table>

## 隱私政策

無廣告、不收集使用遙測。VPN 層不保存瀏覽或 DNS 查詢日誌；瀏覽器資料、必要請求與刪除方式見隱私政策。

各裝置僅保留使用所需的節點、訂閱與個人設定。

節點、訂閱、DNS 與其他外部服務的資料處理依各服務商的隱私政策。

[隱私政策](../../../docs/i18n/zh-TW/PRIVACY.md)

## 原始碼與授權

本專案原創程式碼採用 AGPL-3.0-only，第三方元件保留各自授權與聲明。交付套件時須一併提供對應原始碼、授權與驗證檔案；私人儲存庫不會取消接收者的開源權利。

[AGPL-3.0-only](../../../LICENSE) · [NOTICE](../../../NOTICE) · [原始碼與授權](https://github.com/opengodai/OpenGodAI-FreeVPN/tree/main) · [更新記錄](../../../docs/i18n/zh-TW/CHANGELOG.md)

## 意見回饋

請透過獲授權的私人管道提供作業系統、裝置架構、版本與錯誤碼，勿傳送密碼、完整訂閱連結、節點憑證或私鑰。

聯絡信箱: [OpenGodAI@gmail.com](mailto:OpenGodAI@gmail.com)

© 2026 OpenGodAI · [開發者聲明](../../../docs/i18n/zh-TW/AUTHORS.md) · [使用條款](../../../docs/i18n/zh-TW/TERMS.md)

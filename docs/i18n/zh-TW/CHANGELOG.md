# 更新記錄

[简体中文](../../../docs/i18n/zh-CN/CHANGELOG.md) · [繁體中文](../../../docs/i18n/zh-TW/CHANGELOG.md) · [English](../../../docs/i18n/en/CHANGELOG.md) · [Français](../../../docs/i18n/fr/CHANGELOG.md) · [Deutsch](../../../docs/i18n/de/CHANGELOG.md) · [Nederlands](../../../docs/i18n/nl/CHANGELOG.md) · [Español](../../../docs/i18n/es/CHANGELOG.md) · [Tiếng Việt](../../../docs/i18n/vi/CHANGELOG.md) · [한국어](../../../docs/i18n/ko/CHANGELOG.md)

由 **[OpenGodAI（@opengodai）](https://github.com/opengodai)** 一人獨立開發與維護；第三方元件保留各自的著作權與授權。

© 2026 OpenGodAI · 聯絡信箱: [OpenGodAI@gmail.com](mailto:OpenGodAI@gmail.com)

## 目前功能

功能依安裝版本與系統支援而定。

- 連線：統一管理節點與訂閱，支援匯入、搜尋、分組；全部訂閱可一鍵更新或定期自動更新。桌面版可一鍵檢測全部節點延遲。可另選一個節點作為最終出口。
- 統計：本次工作階段的網速、線路流量、規則符合次數與存取網域，只在記憶體中顯示，中斷連線後清除。
- 工作台：網路診斷與虛擬瀏覽器。
- 設定：網路、DNS、分流、主題與九種語言；關於、更新與隱私協議集中呈現。資料可備份為密碼加密的檔案並還原。
- 國家與地區旗幟保留原始比例；蛋與白鴿可拖曳，拖曳不會觸發連線。
- 桌面系統匣可切換節點，目前節點通過連網驗證後顯示綠色狀態。

## 0.1.20 · 2026-12-25

0.1.20 包含 0.1.18 之後的全部更新：

- 最終出口：可再選一個節點作為出口。流量先到所選節點，再從最終出口存取網站。
- 備份與還原：節點、訂閱、設定和分流規則可儲存為一個用密碼加密的檔案，並在其他裝置上還原。
- 統計頁：顯示本次工作階段的網速、各線路流量、規則符合次數和存取網域，只保存在記憶體中，中斷連線後清除。
- 分流規則：可新增直連地區（中國大陸、伊朗、俄羅斯）。匯入的地理資料可以更新，下載時顯示進度，也可以取消。
- 自動選線：含多條線路的連結訂閱會在節點清單中出現「自動選線」，選擇它即使用延遲最低的線路，並顯示在用線路。既有訂閱更新一次後出現。
- 訂閱更新：可一鍵更新全部訂閱，也可為全部訂閱統一設定自動更新週期（Android 在應用程式開啟時更新）。連線期間也能新增和更新訂閱。
- 連線更穩定：線路沒有回應時會提示；開啟自動重新連線或使用自動選線時會自動恢復連線。
- 修正：Android 在部分網路中更新訂閱會失敗或一直不結束；macOS 系統斷網保護無法啟動；JSON 匯出遺失數值精度；訂閱更新後選取的線路換到別處。
- 介面：應用程式圖示改為黑底；服務商提供的自動設定預設排在節點最前面；錯誤提示改為可讀文字，支援九種語言；設定和手機版面重新整理。

| 作業系統 | 安裝套件 |
| --- | --- |
| macOS ARM64 | [DMG](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.20/OpenGodAI-FreeVPN-macOS-arm64.dmg) · [ZIP](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.20/OpenGodAI-FreeVPN-macOS-arm64.zip) |
| Android ARM64 | [APK](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.20/OpenGodAI-FreeVPN-Android-arm64.apk) |
| Windows x64 | [EXE](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.20/OpenGodAI-FreeVPN-Windows-x64-setup.exe) |
| Windows ARM64 | [EXE](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.20/OpenGodAI-FreeVPN-Windows-arm64-setup.exe) |
| Linux x64 | [DEB](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.20/OpenGodAI-FreeVPN-Linux-x64.deb) · [RPM](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.20/OpenGodAI-FreeVPN-Linux-x64.rpm) |
| Linux ARM64 | [DEB](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.20/OpenGodAI-FreeVPN-Linux-arm64.deb) · [RPM](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.20/OpenGodAI-FreeVPN-Linux-arm64.rpm) |

[依裝置下載](README.md) · [隱私政策](PRIVACY.md) · [安全與驗證](SECURITY.md) · [原始碼與授權](https://github.com/opengodai/OpenGodAI-FreeVPN/tree/main)

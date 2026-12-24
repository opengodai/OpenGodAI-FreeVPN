# 更新記錄

[简体中文](../../../docs/i18n/zh-CN/CHANGELOG.md) · [繁體中文](../../../docs/i18n/zh-TW/CHANGELOG.md) · [English](../../../docs/i18n/en/CHANGELOG.md) · [Français](../../../docs/i18n/fr/CHANGELOG.md) · [Deutsch](../../../docs/i18n/de/CHANGELOG.md) · [Nederlands](../../../docs/i18n/nl/CHANGELOG.md) · [Español](../../../docs/i18n/es/CHANGELOG.md) · [Tiếng Việt](../../../docs/i18n/vi/CHANGELOG.md) · [한국어](../../../docs/i18n/ko/CHANGELOG.md)

由 **[OpenGodAI（@opengodai）](https://github.com/opengodai)** 一人獨立開發與維護；第三方元件保留各自的著作權與授權。

© 2026 OpenGodAI · 聯絡信箱: [OpenGodAI@gmail.com](mailto:OpenGodAI@gmail.com)

## 目前功能

功能依安裝版本與系統支援而定。

- 連線：統一管理節點與訂閱，支援匯入、搜尋、分組。桌面版可一鍵檢測全部節點延遲。
- 統計：本次工作階段的網速、線路流量、規則符合次數與存取網域，只在記憶體中顯示，中斷連線後清除。
- 工作台：網路診斷與虛擬瀏覽器。
- 設定：網路、DNS、分流、主題與九種語言；關於、更新與隱私協議集中呈現。
- 國家與地區旗幟保留原始比例；蛋與白鴿可拖曳，拖曳不會觸發連線。
- 桌面系統匣可切換節點，目前節點通過連網驗證後顯示綠色狀態。

## 0.1.19 · 2026-12-24

0.1.19 新增九種語言的應用錯誤提示，支援訂閱節點位置碼的旗幟與城市、匯出連結對齊，以及連結訂閱按延遲自動選線並顯示在用線路；同時升級依賴並修正 JSON 匯出數值精度。既有訂閱更新一次後，清單中會出現自動選線。macOS 系統斷網保護（TUN）先前無法啟動的問題已修正。使用中的連線會持續檢查線路：線路沒有回應時給出提示，開啟自動重新連線或使用自動選線時會自動恢復連線。改過的線路名稱在訂閱更新後保留。

| 作業系統 | 安裝套件 |
| --- | --- |
| macOS ARM64 | [DMG](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.19/OpenGodAI-FreeVPN-macOS-arm64.dmg) · [ZIP](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.19/OpenGodAI-FreeVPN-macOS-arm64.zip) |
| Android ARM64 | [APK](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.19/OpenGodAI-FreeVPN-Android-arm64.apk) |
| Windows x64 | [EXE](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.19/OpenGodAI-FreeVPN-Windows-x64-setup.exe) |
| Windows ARM64 | [EXE](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.19/OpenGodAI-FreeVPN-Windows-arm64-setup.exe) |
| Linux x64 | [DEB](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.19/OpenGodAI-FreeVPN-Linux-x64.deb) · [RPM](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.19/OpenGodAI-FreeVPN-Linux-x64.rpm) |
| Linux ARM64 | [DEB](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.19/OpenGodAI-FreeVPN-Linux-arm64.deb) · [RPM](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.19/OpenGodAI-FreeVPN-Linux-arm64.rpm) |

[依裝置下載](README.md) · [隱私政策](PRIVACY.md) · [安全與驗證](SECURITY.md) · [原始碼與授權](https://github.com/opengodai/OpenGodAI-FreeVPN/tree/main)

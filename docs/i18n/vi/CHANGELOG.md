# Lịch sử thay đổi

[简体中文](../../../docs/i18n/zh-CN/CHANGELOG.md) · [繁體中文](../../../docs/i18n/zh-TW/CHANGELOG.md) · [English](../../../docs/i18n/en/CHANGELOG.md) · [Français](../../../docs/i18n/fr/CHANGELOG.md) · [Deutsch](../../../docs/i18n/de/CHANGELOG.md) · [Nederlands](../../../docs/i18n/nl/CHANGELOG.md) · [Español](../../../docs/i18n/es/CHANGELOG.md) · [Tiếng Việt](../../../docs/i18n/vi/CHANGELOG.md) · [한국어](../../../docs/i18n/ko/CHANGELOG.md)

Được phát triển và duy trì độc lập bởi một tác giả duy nhất: **[OpenGodAI (@opengodai)](https://github.com/opengodai)**. Các thành phần bên thứ ba giữ nguyên bản quyền và giấy phép riêng.

## 0.1.13 · 2026-11-20

Bổ sung nền tảng: thêm Windows ARM64 và RPM Linux ARM64/x64; đồng bộ tài liệu chín ngôn ngữ, thông tin tác giả duy nhất và ảnh giao diện. Mac đã cài và các gói hiện có không thay đổi.

| Hệ điều hành | Gói cài đặt | Phạm vi kiểm tra |
| --- | --- | --- |
| Windows ARM64 | [EXE](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.13/OpenGodAI-FreeVPN-Windows-arm64-setup.exe) | Đã biên dịch, ký và kiểm tra kiến trúc; chưa nghiệm thu chạy trên máy Windows thật. |
| Linux ARM64 | [RPM](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.13/OpenGodAI-FreeVPN-Linux-arm64.rpm) | DEB được kiểm tra trên Ubuntu 24.04; cài đặt và khởi động RPM trên Fedora 45. Đường hầm VPN thực tế chưa nghiệm thu. |
| Linux x64 | [RPM](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.13/OpenGodAI-FreeVPN-Linux-x64.rpm) | DEB được kiểm tra trên Ubuntu 24.04; cài đặt và khởi động RPM trên Fedora 45. Đường hầm VPN thực tế chưa nghiệm thu. |

Gói Mac dùng đích apple-m5, dùng chung cho M5, M5 Pro, M5 Max và M5 Ultra. M5-Max trong tên tệp là máy thử ban đầu, không có nghĩa mọi mẫu đã được thử thực tế. Các chip khác, gồm M1–M4, nằm ngoài phạm vi bảo đảm. Không có gói Intel Mac hoặc bản iOS/iPadOS cài được. Linux cung cấp DEB và RPM, không có AppImage; RPM cần glibc 2.39 trở lên cùng các thư viện như WebKitGTK 4.1, chưa được kiểm tra trên mọi bản phân phối RPM.

Tệp phát hành có danh sách SHA-256 và chữ ký Ed25519 OpenPGP. Xác minh dấu vân tay khóa qua kênh đáng tin trước, rồi kiểm tra danh sách chính và bổ sung trong thư mục phát hành đầy đủ. Tải khóa cùng tệp không tự tạo độ tin cậy độc lập. Android giữ chữ ký APK; Mac dùng chữ ký ad-hoc chưa công chứng; Windows dùng Authenticode tự ký không có CA công cộng; gói Linux được bao phủ bởi danh sách đã ký.

[Chọn bản tải xuống](README.md) · [Chính sách quyền riêng tư](PRIVACY.md) · [Bảo mật và xác minh](SECURITY.md) · [Mã nguồn và giấy phép](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.13/OpenGodAI-FreeVPN-Source-0.1.13-platforms.tar.gz)

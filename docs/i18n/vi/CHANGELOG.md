# Lịch sử thay đổi

[简体中文](../../../docs/i18n/zh-CN/CHANGELOG.md) · [繁體中文](../../../docs/i18n/zh-TW/CHANGELOG.md) · [English](../../../docs/i18n/en/CHANGELOG.md) · [Français](../../../docs/i18n/fr/CHANGELOG.md) · [Deutsch](../../../docs/i18n/de/CHANGELOG.md) · [Nederlands](../../../docs/i18n/nl/CHANGELOG.md) · [Español](../../../docs/i18n/es/CHANGELOG.md) · [Tiếng Việt](../../../docs/i18n/vi/CHANGELOG.md) · [한국어](../../../docs/i18n/ko/CHANGELOG.md)

Được phát triển và duy trì độc lập bởi một tác giả duy nhất: **[OpenGodAI (@opengodai)](https://github.com/opengodai)**. Các thành phần bên thứ ba giữ nguyên bản quyền và giấy phép riêng.

© 2026 OpenGodAI · Email liên hệ: [OpenGodAI@gmail.com](mailto:OpenGodAI@gmail.com)

## Tính năng hiện tại

Tính năng phụ thuộc vào phiên bản đã cài và khả năng hỗ trợ của hệ thống.

- Kết nối: quản lý nút và đăng ký cùng nơi, hỗ trợ nhập, tìm kiếm và nhóm các nút. Cập nhật tất cả đăng ký bằng một nút hoặc theo lịch. Trên máy tính, bạn có thể kiểm tra độ trễ của tất cả các nút bằng một lần nhấp. Có thể chọn thêm một nút làm lối ra cuối.
- Thống kê: tốc độ, lưu lượng theo đường truyền, quy tắc được áp dụng và tên miền đã truy cập trong phiên hiện tại, chỉ nằm trong bộ nhớ và bị xóa khi ngắt kết nối.
- Công cụ: chẩn đoán mạng và trình duyệt ảo.
- Cài đặt: mạng, DNS, định tuyến, giao diện và chín ngôn ngữ; thông tin ứng dụng, cập nhật và quyền riêng tư được nhóm chung. Dữ liệu có thể được sao lưu vào tệp mã hóa bằng mật khẩu và khôi phục.
- Cờ quốc gia và khu vực giữ nguyên tỷ lệ gốc. Kéo trứng hoặc chim bồ câu mà không kích hoạt kết nối.
- Chuyển nút từ khay hệ thống; màu xanh lá biểu thị kết nối của nút hiện tại đã được xác minh.

## 0.1.20 · 2026-12-25

0.1.20 gồm mọi thay đổi kể từ 0.1.18:

- Lối ra cuối: chọn thêm một nút làm lối ra. Lưu lượng đến nút đã chọn trước, rồi truy cập trang web từ lối ra cuối.
- Sao lưu và khôi phục: lưu nút, đăng ký, cài đặt và quy tắc định tuyến vào một tệp mã hóa bằng mật khẩu và khôi phục trên thiết bị khác.
- Thống kê: tốc độ, lưu lượng theo đường truyền, quy tắc được áp dụng và tên miền đã truy cập trong phiên hiện tại, chỉ nằm trong bộ nhớ và bị xóa khi ngắt kết nối.
- Quy tắc định tuyến: thêm khu vực kết nối trực tiếp (Trung Quốc đại lục, Iran, Nga). Dữ liệu địa lý đã nhập có thể cập nhật, có tiến độ tải và nút hủy.
- Tự động chọn tuyến: đăng ký dạng liên kết gồm nhiều tuyến có một mục cùng tên trong danh sách nút. Chọn mục này để dùng tuyến có độ trễ thấp nhất và xem tuyến đang dùng. Đăng ký hiện có sẽ hiển thị mục này sau một lần cập nhật.
- Cập nhật đăng ký: cập nhật tất cả đăng ký bằng một nút hoặc đặt chung một lịch tự động cho tất cả (trên Android, khi ứng dụng đang mở). Bạn cũng có thể thêm và cập nhật đăng ký trong khi đang kết nối.
- Kết nối ổn định hơn: ứng dụng báo khi tuyến không phản hồi và tự khôi phục nếu bật tự động kết nối lại hoặc tự động chọn tuyến.
- Đã sửa: trên Android, cập nhật đăng ký bị lỗi hoặc không bao giờ kết thúc ở một số mạng; ngắt mạng an toàn trên macOS không khởi động được; mất độ chính xác số khi xuất JSON; tuyến đã chọn bị đổi sau khi cập nhật đăng ký.
- Giao diện: biểu tượng nền đen, cấu hình tự động của nhà cung cấp đứng đầu danh sách nút, thông báo lỗi dễ hiểu bằng chín ngôn ngữ, sắp xếp lại cài đặt và bố cục điện thoại.

| Hệ điều hành | Gói cài đặt |
| --- | --- |
| macOS ARM64 | [DMG](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.20/OpenGodAI-FreeVPN-macOS-arm64.dmg) · [ZIP](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.20/OpenGodAI-FreeVPN-macOS-arm64.zip) |
| Android ARM64 | [APK](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.20/OpenGodAI-FreeVPN-Android-arm64.apk) |
| Windows x64 | [EXE](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.20/OpenGodAI-FreeVPN-Windows-x64-setup.exe) |
| Windows ARM64 | [EXE](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.20/OpenGodAI-FreeVPN-Windows-arm64-setup.exe) |
| Linux x64 | [DEB](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.20/OpenGodAI-FreeVPN-Linux-x64.deb) · [RPM](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.20/OpenGodAI-FreeVPN-Linux-x64.rpm) |
| Linux ARM64 | [DEB](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.20/OpenGodAI-FreeVPN-Linux-arm64.deb) · [RPM](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.20/OpenGodAI-FreeVPN-Linux-arm64.rpm) |

[Chọn bản tải xuống](README.md) · [Chính sách quyền riêng tư](PRIVACY.md) · [Bảo mật và xác minh](SECURITY.md) · [Mã nguồn và giấy phép](https://github.com/opengodai/OpenGodAI-FreeVPN/tree/main)

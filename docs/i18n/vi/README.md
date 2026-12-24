<p align="center"><img src="../../../docs/images/logo.png" width="96" alt="OpenGodAI FreeVPN"></p>

# OpenGodAI FreeVPN

[简体中文](../../../docs/i18n/zh-CN/README.md) · [繁體中文](../../../docs/i18n/zh-TW/README.md) · [English](../../../docs/i18n/en/README.md) · [Français](../../../docs/i18n/fr/README.md) · [Deutsch](../../../docs/i18n/de/README.md) · [Nederlands](../../../docs/i18n/nl/README.md) · [Español](../../../docs/i18n/es/README.md) · [Tiếng Việt](../../../docs/i18n/vi/README.md) · [한국어](../../../docs/i18n/ko/README.md)

Được phát triển và duy trì độc lập bởi một tác giả duy nhất: **[OpenGodAI (@opengodai)](https://github.com/opengodai)**. Các thành phần bên thứ ba giữ nguyên bản quyền và giấy phép riêng.

Ứng dụng VPN cho nhiều thiết bị, hỗ trợ chín ngôn ngữ giao diện.

**0.1.20** · [Chọn bản tải xuống](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/latest)

Tệp cài đặt, mã nguồn tương ứng và tệp xác minh có trên trang phát hành GitHub.

## Tính năng hiện tại

Tính năng phụ thuộc vào phiên bản đã cài và khả năng hỗ trợ của hệ thống.

- Kết nối: quản lý nút và đăng ký cùng nơi, hỗ trợ nhập, tìm kiếm và nhóm các nút. Cập nhật tất cả đăng ký bằng một nút hoặc theo lịch. Trên máy tính, bạn có thể kiểm tra độ trễ của tất cả các nút bằng một lần nhấp. Có thể chọn thêm một nút làm lối ra cuối.
- Thống kê: tốc độ, lưu lượng theo đường truyền, quy tắc được áp dụng và tên miền đã truy cập trong phiên hiện tại, chỉ nằm trong bộ nhớ và bị xóa khi ngắt kết nối.
- Công cụ: chẩn đoán mạng và trình duyệt ảo.
- Cài đặt: mạng, DNS, định tuyến, giao diện và chín ngôn ngữ; thông tin ứng dụng, cập nhật và quyền riêng tư được nhóm chung. Dữ liệu có thể được sao lưu vào tệp mã hóa bằng mật khẩu và khôi phục.
- Cờ quốc gia và khu vực giữ nguyên tỷ lệ gốc. Kéo trứng hoặc chim bồ câu mà không kích hoạt kết nối.
- Chuyển nút từ khay hệ thống; màu xanh lá biểu thị kết nối của nút hiện tại đã được xác minh.

## Chọn bản tải xuống

| Hệ điều hành | Bộ xử lý | Phiên bản | Gói cài đặt |
| --- | --- | --- | --- |
| macOS | Apple Silicon · ARM64 | 0.1.20 | [DMG](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.20/OpenGodAI-FreeVPN-macOS-arm64.dmg) · [ZIP](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.20/OpenGodAI-FreeVPN-macOS-arm64.zip) |
| Android | ARM64 / arm64-v8a | 0.1.20 | [APK](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.20/OpenGodAI-FreeVPN-Android-arm64.apk) |
| Windows | x64 / x86_64 | 0.1.20 | [EXE](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.20/OpenGodAI-FreeVPN-Windows-x64-setup.exe) |
| Windows | ARM64 / aarch64 | 0.1.20 | [EXE](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.20/OpenGodAI-FreeVPN-Windows-arm64-setup.exe) |
| Linux | x64 / amd64 / x86_64 | 0.1.20 | [DEB](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.20/OpenGodAI-FreeVPN-Linux-x64.deb) · [RPM](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.20/OpenGodAI-FreeVPN-Linux-x64.rpm) |
| Linux | ARM64 / aarch64 | 0.1.20 | [DEB](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.20/OpenGodAI-FreeVPN-Linux-arm64.deb) · [RPM](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.20/OpenGodAI-FreeVPN-Linux-arm64.rpm) |

Kiểm tra hệ điều hành, bộ xử lý và yêu cầu phiên bản trước khi cài đặt.

## Cài đặt và cập nhật

**macOS:** macOS 13.0+ · Mở DMG hoặc giải nén ZIP rồi chuyển ứng dụng vào Applications.

**Android:** Android 8.0+ · Cài đặt APK ARM64 và làm theo hướng dẫn của hệ thống để cài đặt và cấp quyền VPN. Phiên bản 0.1.16 trở lên có thể cập nhật trực tiếp. Phiên bản 0.1.15 trở xuống dùng chữ ký khác: hãy xuất cấu hình, gỡ cài đặt rồi cài lại.

**Windows:** Chọn bộ cài x64 hoặc ARM64 phù hợp và làm theo hướng dẫn cài đặt.

**Linux:** Chọn một lệnh phù hợp với bản phân phối và bộ xử lý. Cần môi trường đồ họa và các gói phụ thuộc đã khai báo.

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

## Bắt đầu kết nối

1. Nhập nút của bạn hoặc nút được phép sử dụng, hoặc thêm liên kết đăng ký của nhà cung cấp.
2. Chọn nút để kết nối ngay. Chạm quả trứng hoặc chim bồ câu để kết nối/ngắt; đổi nút sẽ ngắt rồi kết nối lại.
3. Thao tác Quay lại của Android xử lý bàn phím, hộp thoại và thay đổi chưa lưu trước khi về trang cha. Tại trang chính, ứng dụng chuyển xuống nền.

Không có nút cài sẵn hay hệ thống mua thành viên/thanh toán tích hợp. Giá và giới hạn thiết bị do nhà cung cấp quy định.

## Ảnh giao diện

0.1.20 · Kết nối · Bàn làm việc · Cài đặt

<table><tr><th>Kết nối</th><th>Bàn làm việc</th><th>Cài đặt</th></tr><tr><td><img src="../../../docs/images/connection.png" width="260" alt="Kết nối"></td><td><img src="../../../docs/images/workbench.png" width="260" alt="Bàn làm việc"></td><td><img src="../../../docs/images/settings.png" width="260" alt="Cài đặt"></td></tr></table>

## Chính sách quyền riêng tư

Không quảng cáo hay đo lường sử dụng. Lớp VPN không lưu nhật ký truy cập/DNS; xem chính sách về dữ liệu trình duyệt, yêu cầu mạng cần thiết và cách xóa.

Mỗi thiết bị lưu các nút, đăng ký và tùy chọn cần thiết để sử dụng.

Việc xử lý dữ liệu của dịch vụ nút, đăng ký, DNS và các dịch vụ bên ngoài tuân theo chính sách quyền riêng tư của nhà cung cấp.

[Chính sách quyền riêng tư](../../../docs/i18n/vi/PRIVACY.md)

## Mã nguồn và giấy phép

Mã gốc của dự án được cấp phép AGPL-3.0-only. Thành phần bên thứ ba giữ giấy phép và thông báo riêng. Mỗi bản nhị phân đi kèm mã nguồn, giấy phép và tệp xác minh tương ứng.

[AGPL-3.0-only](../../../LICENSE) · [NOTICE](../../../NOTICE) · [Mã nguồn và giấy phép](https://github.com/opengodai/OpenGodAI-FreeVPN/tree/main) · [Lịch sử thay đổi](../../../docs/i18n/vi/CHANGELOG.md)

## Phản hồi

Gửi thư tới địa chỉ bên dưới và cho biết hệ điều hành, kiến trúc, phiên bản ứng dụng và mã lỗi. Không gửi mật khẩu, liên kết đăng ký đầy đủ, thông tin đăng nhập nút hoặc khóa riêng.

Email liên hệ: [OpenGodAI@gmail.com](mailto:OpenGodAI@gmail.com)

© 2026 OpenGodAI · [Tuyên bố của nhà phát triển](../../../docs/i18n/vi/AUTHORS.md) · [Điều khoản sử dụng](../../../docs/i18n/vi/TERMS.md)

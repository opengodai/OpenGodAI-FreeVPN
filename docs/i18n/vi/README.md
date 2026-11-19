<p align="center"><img src="../../../docs/images/logo.png" width="96" alt="OpenGodAI FreeVPN"></p>

# OpenGodAI FreeVPN

[简体中文](../../../docs/i18n/zh-CN/README.md) · [繁體中文](../../../docs/i18n/zh-TW/README.md) · [English](../../../docs/i18n/en/README.md) · [Français](../../../docs/i18n/fr/README.md) · [Deutsch](../../../docs/i18n/de/README.md) · [Nederlands](../../../docs/i18n/nl/README.md) · [Español](../../../docs/i18n/es/README.md) · [Tiếng Việt](../../../docs/i18n/vi/README.md) · [한국어](../../../docs/i18n/ko/README.md)

Được phát triển và duy trì độc lập bởi một tác giả duy nhất: **[OpenGodAI (@opengodai)](https://github.com/opengodai)**. Các thành phần bên thứ ba giữ nguyên bản quyền và giấy phép riêng.

Ứng dụng VPN đa nền tảng dùng Rust, Tauri, Leptos và Xray-core chính thức. Giao diện hỗ trợ chín ngôn ngữ được liệt kê tại đây.

**0.1.13** · [Chọn bản tải xuống](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/tag/v0.1.13)

Kho mã và bản phát hành GitHub hiện ở chế độ riêng tư. Cần tài khoản GitHub được cấp quyền để tải xuống.

## Chọn bản tải xuống

| Hệ điều hành | Bộ xử lý | Gói cài đặt | Phạm vi kiểm tra |
| --- | --- | --- | --- |
| macOS | M5 / M5 Pro / M5 Max / M5 Ultra · ARM64 | [DMG](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.13/OpenGodAI-FreeVPN-macOS-M5-Max.dmg) · [ZIP](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.13/OpenGodAI-FreeVPN-macOS-M5-Max.zip) | Tương thích tập lệnh dòng M5; kết nối thực tế đã được kiểm tra trên M5 Max. |
| Android | ARM64 / arm64-v8a | [APK](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.13/OpenGodAI-FreeVPN-Android-arm64.apk) | Mức tối thiểu khai báo: Android 7.0 với hệ thống ARM64 64 bit. Đã kiểm tra trên trình giả lập; thiết bị thật chưa nghiệm thu. |
| Windows | x64 / x86_64 | [EXE](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.13/OpenGodAI-FreeVPN-Windows-x64-setup.exe) | Đã biên dịch, ký và kiểm tra kiến trúc; chưa nghiệm thu chạy trên máy Windows thật. |
| Windows | ARM64 / aarch64 | [EXE](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.13/OpenGodAI-FreeVPN-Windows-arm64-setup.exe) | Đã biên dịch, ký và kiểm tra kiến trúc; chưa nghiệm thu chạy trên máy Windows thật. |
| Linux | x64 / amd64 / x86_64 | [DEB](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.13/OpenGodAI-FreeVPN-Linux-x64.deb) · [RPM](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.13/OpenGodAI-FreeVPN-Linux-x64.rpm) | DEB được kiểm tra trên Ubuntu 24.04; cài đặt và khởi động RPM trên Fedora 45. Đường hầm VPN thực tế chưa nghiệm thu. |
| Linux | ARM64 / aarch64 | [DEB](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.13/OpenGodAI-FreeVPN-Linux-arm64.deb) · [RPM](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.13/OpenGodAI-FreeVPN-Linux-arm64.rpm) | DEB được kiểm tra trên Ubuntu 24.04; cài đặt và khởi động RPM trên Fedora 45. Đường hầm VPN thực tế chưa nghiệm thu. |

Gói Mac dùng đích apple-m5, dùng chung cho M5, M5 Pro, M5 Max và M5 Ultra. M5-Max trong tên tệp là máy thử ban đầu, không có nghĩa mọi mẫu đã được thử thực tế. Các chip khác, gồm M1–M4, nằm ngoài phạm vi bảo đảm. Không có gói Intel Mac hoặc bản iOS/iPadOS cài được. Linux cung cấp DEB và RPM, không có AppImage; RPM cần glibc 2.39 trở lên cùng các thư viện như WebKitGTK 4.1, chưa được kiểm tra trên mọi bản phân phối RPM.

[Apple M5 Pro / M5 Max](https://www.apple.com/newsroom/2026/03/apple-debuts-m5-pro-and-m5-max-to-supercharge-the-most-demanding-pro-workflows/) · [Apple M5 Ultra](https://www.apple.com/mac-studio/) · [LLVM apple-m5](https://github.com/llvm/llvm-project/blob/main/llvm/lib/TargetParser/Host.cpp)

## Cài đặt và cập nhật

**macOS:** Mở DMG hoặc giải nén ZIP rồi đặt ứng dụng vào Applications. Lần đầu hoặc sau khi mã ứng dụng thay đổi cần cấp quyền cài trợ lý VPN có giới hạn; các lần kết nối thường ngày sau đó không hỏi lại mật khẩu liên tục. Chữ ký hiện chưa được Apple công chứng nên có thể có cảnh báo tin cậy.

**Android:** Cài APK ARM64, xác nhận nguồn cài đặt và quyền VPN. Cập nhật bằng cùng mã ứng dụng và chữ ký tương thích; tránh gỡ ứng dụng hoặc xóa dữ liệu trước.

**Windows:** Chọn bộ cài x64 hoặc ARM64. Chứng chỉ tự ký cục bộ có thể gây thông báo SmartScreen hoặc yêu cầu quyền.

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

1. Nhập nút tự quản hoặc được cấp quyền trong khu vực làm việc, hoặc thêm liên kết đăng ký của nhà cung cấp.
2. Chọn nút để kết nối ngay. Chạm quả trứng hoặc chim bồ câu để kết nối/ngắt; đổi nút sẽ ngắt rồi kết nối lại.
3. Thao tác Quay lại của Android xử lý bàn phím, hộp thoại và thay đổi chưa lưu trước khi về trang cha. Tại trang chính, ứng dụng chuyển xuống nền.

Không có nút cài sẵn hay hệ thống mua thành viên/thanh toán tích hợp. Giá và giới hạn thiết bị do nhà cung cấp quy định.

## Ảnh giao diện

Ảnh khởi động Linux ARM64 gốc cùng trang nút và cập nhật thành phần trên trình giả lập Android từ kiểm tra 0.1.13. Giao diện bằng tiếng Trung giản thể, không chứa tài khoản hay nút khách hàng. Không chứng minh đã thử Windows hoặc thiết bị khác.

![Linux ARM64](../../../docs/images/linux-arm64-home.png)

<p><img src="../../../docs/images/android-nodes.png" width="300" alt="Ảnh giao diện · Android"> <img src="../../../docs/images/android-updates.png" width="300" alt="Ảnh giao diện · Android"></p>

## Chính sách quyền riêng tư

Không quảng cáo, SDK quảng cáo, đo lường sử dụng hoặc tự tải báo cáo sự cố. Không lưu lịch sử duyệt, truy vấn DNS, nhật ký lõi, sự kiện kết nối hoặc phiên lưu lượng. Nhật ký bị tắt bắt buộc; bộ đếm và biểu đồ giới hạn chỉ nằm trong RAM, xóa khi ngắt kết nối.

Giữ cấu hình nhập vào, đăng ký, tùy chọn, khóa bảo mật và trạng thái cần thiết để khôi phục mạng. Bản cập nhật xóa các nhật ký cũ đã biết nhưng không bảo đảm xóa sạch trên SSD hoặc bản sao lưu. Mỗi thiết bị lưu cấu hình riêng.

Đăng ký, DNS, nút VPN, kiểm tra kết nối, chẩn đoán và cập nhật liên hệ dịch vụ tương ứng. Hệ điều hành và nhà cung cấp bên ngoài có chính sách riêng. Mã hiện tại chưa qua kiểm toán không lưu nhật ký độc lập. Tài khoản, đơn hàng và thanh toán bên ngoài theo chính sách nhà cung cấp.

[Chính sách quyền riêng tư](../../../docs/i18n/vi/PRIVACY.md)

## Bảo mật và xác minh

Tệp phát hành có danh sách SHA-256 và chữ ký Ed25519 OpenPGP. Xác minh dấu vân tay khóa qua kênh đáng tin trước, rồi kiểm tra danh sách chính và bổ sung trong thư mục phát hành đầy đủ. Tải khóa cùng tệp không tự tạo độ tin cậy độc lập. Android giữ chữ ký APK; Mac dùng chữ ký ad-hoc chưa công chứng; Windows dùng Authenticode tự ký không có CA công cộng; gói Linux được bao phủ bởi danh sách đã ký.

Ứng dụng giới hạn IPC gốc, dùng CSP, kiểm tra cấu hình và tách trợ lý đặc quyền. Thành phần được xác minh bằng TLS và SHA-256 chính thức, nhưng vẫn cần tin hệ điều hành và nguồn cung cấp. Mã và chữ ký không ngăn mọi sửa đổi hay đóng gói lại. Chưa có kiểm toán bảo mật độc lập. Khóa riêng được mã hóa ngoài kho mã, không phân phối kèm.

[Bảo mật và xác minh](../../../docs/i18n/vi/SECURITY.md)

## Mã nguồn và giấy phép

Thay đổi gốc từ 0.1.12 dùng AGPL-3.0-only, giữ quyền MIT trước đó và thông báo bên thứ ba. Khi giao tệp nhị phân phải kèm mã nguồn tương ứng, giấy phép và tệp xác minh. Kho riêng tư không hủy quyền mã nguồn mở của người nhận.

[AGPL-3.0-only](../../../LICENSE) · [NOTICE](../../../NOTICE) · [Mã nguồn và giấy phép](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.13/OpenGodAI-FreeVPN-Source-0.1.13-platforms.tar.gz) · [Lịch sử thay đổi](../../../docs/i18n/vi/CHANGELOG.md)

## Phản hồi

Dùng kênh riêng được cấp quyền, cung cấp hệ điều hành, kiến trúc, phiên bản ứng dụng và mã lỗi. Không gửi mật khẩu, liên kết đăng ký đầy đủ, thông tin nút nhạy cảm hoặc khóa riêng.

[Hướng dẫn biên dịch và phát triển](../../../docs/DEVELOPMENT.md)

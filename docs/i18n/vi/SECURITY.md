# Bảo mật và xác minh

[简体中文](../../../docs/i18n/zh-CN/SECURITY.md) · [繁體中文](../../../docs/i18n/zh-TW/SECURITY.md) · [English](../../../docs/i18n/en/SECURITY.md) · [Français](../../../docs/i18n/fr/SECURITY.md) · [Deutsch](../../../docs/i18n/de/SECURITY.md) · [Nederlands](../../../docs/i18n/nl/SECURITY.md) · [Español](../../../docs/i18n/es/SECURITY.md) · [Tiếng Việt](../../../docs/i18n/vi/SECURITY.md) · [한국어](../../../docs/i18n/ko/SECURITY.md)

Được phát triển và duy trì độc lập bởi một tác giả duy nhất: **[OpenGodAI (@opengodai)](https://github.com/opengodai)**. Các thành phần bên thứ ba giữ nguyên bản quyền và giấy phép riêng.

Tệp phát hành có danh sách SHA-256 và chữ ký Ed25519 OpenPGP. Xác minh dấu vân tay khóa qua kênh đáng tin trước, rồi kiểm tra danh sách chính và bổ sung trong thư mục phát hành đầy đủ. Tải khóa cùng tệp không tự tạo độ tin cậy độc lập. Android giữ chữ ký APK; Mac dùng chữ ký ad-hoc chưa công chứng; Windows dùng Authenticode tự ký không có CA công cộng; gói Linux được bao phủ bởi danh sách đã ký.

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

Ứng dụng giới hạn IPC gốc, dùng CSP, kiểm tra cấu hình và tách trợ lý đặc quyền. Thành phần được xác minh bằng TLS và SHA-256 chính thức, nhưng vẫn cần tin hệ điều hành và nguồn cung cấp. Mã và chữ ký không ngăn mọi sửa đổi hay đóng gói lại. Chưa có kiểm toán bảo mật độc lập. Khóa riêng được mã hóa ngoài kho mã, không phân phối kèm.

Trợ lý Mac thuộc root và chỉ cho phép điểm vào cố định để khởi động/khôi phục mạng. Trợ lý kiểm tra mã băm chữ ký của giao diện đang chạy và người gọi, không lưu mật khẩu quản trị. Đổi mã ứng dụng cần cập nhật trợ lý. Xóa ứng dụng không tự gỡ quyền này; quản trị viên cần xóa các thành phần dưới đây khi ngừng sử dụng.

```text
/Library/PrivilegedHelperTools/OpenGodAI-FreeVPN-Helper.app
/private/etc/sudoers.d/opengodai-freevpn
```

Dùng kênh riêng được cấp quyền, cung cấp hệ điều hành, kiến trúc, phiên bản ứng dụng và mã lỗi. Không gửi mật khẩu, liên kết đăng ký đầy đủ, thông tin nút nhạy cảm hoặc khóa riêng.

[Chính sách quyền riêng tư](PRIVACY.md) · [Chọn bản tải xuống](README.md)

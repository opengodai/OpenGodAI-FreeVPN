# Chính sách quyền riêng tư

[简体中文](../../../docs/i18n/zh-CN/PRIVACY.md) · [繁體中文](../../../docs/i18n/zh-TW/PRIVACY.md) · [English](../../../docs/i18n/en/PRIVACY.md) · [Français](../../../docs/i18n/fr/PRIVACY.md) · [Deutsch](../../../docs/i18n/de/PRIVACY.md) · [Nederlands](../../../docs/i18n/nl/PRIVACY.md) · [Español](../../../docs/i18n/es/PRIVACY.md) · [Tiếng Việt](../../../docs/i18n/vi/PRIVACY.md) · [한국어](../../../docs/i18n/ko/PRIVACY.md)

Được phát triển và duy trì độc lập bởi một tác giả duy nhất: **[OpenGodAI (@opengodai)](https://github.com/opengodai)**. Các thành phần bên thứ ba giữ nguyên bản quyền và giấy phép riêng.

**OpenGodAI FreeVPN 0.1.20** · [Chọn bản tải xuống](README.md)

Ngày có hiệu lực: 2026-12-25

## 1. Phạm vi và người phụ trách

Chính sách này áp dụng cho OpenGodAI FreeVPN. OpenGodAI (@opengodai) độc lập duy trì phần mềm và xử lý phản hồi tại OpenGodAI@gmail.com. Ứng dụng không vận hành nút, không có tài khoản, thanh toán hay đồng bộ đám mây.

## 2. Dữ liệu cục bộ và mục đích

Địa chỉ nút, thông tin xác thực, liên kết đăng ký, DNS và định tuyến phục vụ kết nối đã chọn. Ngôn ngữ, giao diện và tùy chọn trình duyệt cá nhân hóa ứng dụng. Trạng thái, bộ nhớ đệm địa chỉ và dữ liệu khôi phục phục vụ vận hành, thoát an toàn. Bộ đếm và kết quả kiểm tra chỉ dùng cho phiên; lớp VPN không lưu nhật ký truy cập, truy vấn DNS hoặc lịch sử lưu lượng.

Khi đang kết nối, trang Thống kê hiển thị các tên miền hoặc địa chỉ đã truy cập trong phiên này, các quy tắc được áp dụng và số lượng kết nối. Dữ liệu này chỉ nằm trong bộ nhớ của thiết bị, bị xóa khi ngắt kết nối, không được ghi vào tệp và không được gửi cho bất kỳ ai.

Tệp sao lưu chỉ được tạo khi bạn chủ động xuất. Tệp được lưu ở nơi bạn chọn, mã hóa bằng mật khẩu bạn đặt và chứa thông tin đăng nhập nút cùng liên kết đăng ký. Ứng dụng không lưu mật khẩu này và không tải tệp lên đâu cả.

## 3. Yêu cầu mạng

Trang chính chỉ đọc độ trễ đã lưu tạm trên thiết bị, không định kỳ liên hệ dịch vụ kiểm tra. Làm mới thủ công hoặc kiểm tra tất cả máy chủ mới bắt đầu phép đo. Khi kết nối vẫn thực hiện xác minh khả dụng cần thiết.

Kết nối sẽ kiểm tra khả năng truy cập. Đo độ trễ, tốc độ và chẩn đoán IP liên hệ dịch vụ kiểm tra. Nút, DNS, đăng ký, kiểm tra Cloudflare, tra cứu IP proxycheck.io và tải GitHub có thể nhận IP nguồn/đầu ra, thời điểm và nội dung yêu cầu. Tự kết nối, kết nối lại và lịch đăng ký đã bật sẽ phát sinh yêu cầu tương ứng; tên nút có thể được phân giải trước khi có đường hầm. Khi đã chọn tự động chọn tuyến và kết nối, ứng dụng định kỳ liên hệ dịch vụ kiểm tra Cloudflare qua tối đa 32 tuyến của đăng ký đó để so sánh độ trễ. Trong khi kết nối được sử dụng, ứng dụng cũng định kỳ liên hệ dịch vụ kiểm tra Cloudflare qua đường hầm, và GitHub nếu không có phản hồi, để xác nhận tuyến hoạt động.

Ứng dụng không có quảng cáo, ghi nhật ký chạy, báo cáo đo từ xa hoặc nội dung quảng bá. Dữ liệu công khai của quy tắc chỉ được tải khi bạn nhập, cập nhật hoặc bật lại quy tắc tùy chỉnh. Việc này chỉ diễn ra khi đã ngắt kết nối và kết nối trực tiếp tới máy chủ ghi trong quy tắc; máy chủ đó nhận địa chỉ IP của bạn, thời điểm và tệp được yêu cầu. Bộ nhớ đệm lưu dữ liệu và thông tin xác minh, không lưu lịch sử truy cập hay sử dụng. Cấu hình đầy đủ của nhà cung cấp có thể có phép kiểm tra riêng: trong khi kết nối, các tuyến của nó định kỳ liên hệ địa chỉ do nhà cung cấp đặt. Cấu hình cần thiết, trạng thái khôi phục mạng và số đo tạm thời được xử lý trên thiết bị.

## 4. Quyền và trình duyệt

VPN, thông báo và chạy nền phục vụ đường hầm/trạng thái. Tệp, bộ nhớ tạm, máy ảnh và thư viện phục vụ nhập/quét do bạn yêu cầu, không tự gửi nội dung cho nhà phát triển. Trang trong trình duyệt ảo có thể tạo cookie, bộ nhớ đệm và lưu trữ trang. Dữ liệu trình duyệt máy tính có thể lưu cục bộ; Android dọn khi đóng phiên. Dữ liệu này nằm ngoài cam kết không ghi nhật ký truy cập VPN; dùng công cụ trình duyệt/trang để xóa.

## 5. Dữ liệu nhà phát triển nhận

Không có quảng cáo hoặc đo lường sử dụng; thông tin xác thực, đăng ký, lịch sử truy cập và chẩn đoán không tự gửi cho nhà phát triển. Email hoặc phản hồi GitHub cung cấp thông tin liên hệ và nội dung bạn gửi để xử lý yêu cầu. Hãy loại bỏ mật khẩu, mã đăng ký và khóa riêng.

## 6. Lưu giữ và xóa

Cài đặt được giữ đến khi sửa/xóa. Dữ liệu chạy được dọn sau tác vụ; trạng thái khôi phục cần thiết được giữ đến khi hoàn tất. Xóa nút không xóa dữ liệu trình duyệt, tệp xuất, bản sao lưu hoặc email. Gỡ cài đặt có thể để lại dữ liệu và kho an toàn hệ thống: ngắt kết nối, hoàn tất khôi phục mạng rồi dùng công cụ hệ thống/trình duyệt để dọn. Thư hỗ trợ được xóa khi không còn cần sau xử lý, trừ yêu cầu lưu theo luật.

## 7. Lựa chọn và quyền

Bạn có thể chọn nhà cung cấp, sửa/xóa nút và đăng ký, tắt lịch, thu hồi quyền tùy chọn hoặc ngừng dùng. Theo luật áp dụng, gửi email yêu cầu truy cập, sửa hoặc xóa phản hồi nhà phát triển thực sự nắm giữ; dữ liệu chưa gửi trên thiết bị không thể được nhà phát triển truy cập. Có thể khiếu nại với cơ quan bảo vệ dữ liệu có thẩm quyền.

## 8. Bên thứ ba và xử lý quốc tế

Nhà cung cấp nút, DNS, đăng ký và trang xử lý độc lập, có thể ở nước ngoài; ứng dụng không bảo đảm cách họ ghi/chia sẻ dữ liệu. Chính sách: [GitHub](https://docs.github.com/en/site-policy/privacy-policies/github-general-privacy-statement), [Cloudflare](https://www.cloudflare.com/privacypolicy/), [proxycheck.io](https://proxycheck.io/privacy/), [Google cho email](https://policies.google.com/privacy). Dịch vụ khác theo chính sách của nhà cung cấp bạn chọn. Khi dùng lối ra cuối, lưu lượng đi qua nhà cung cấp của cả hai nút.

## 9. Thay đổi

Bản cập nhật ghi ngày hiệu lực và đi kèm kho mã/bộ cài. Mục đích mới và thông báo/ủy quyền bắt buộc phải được xử lý trước thay đổi; tiếp tục sử dụng nói chung không thay thế sự đồng ý mà luật yêu cầu.


Email liên hệ: [OpenGodAI@gmail.com](mailto:OpenGodAI@gmail.com)

© 2026 OpenGodAI

[Bảo mật và xác minh](SECURITY.md) · [Điều khoản sử dụng](TERMS.md) · [Tuyên bố của nhà phát triển](AUTHORS.md)

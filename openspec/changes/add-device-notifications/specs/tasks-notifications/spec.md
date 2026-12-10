## ADDED Requirements

### Requirement: Thông báo native của hệ điều hành
**Đợt:** MVP

Khi chạy ứng dụng desktop native đã được cấp quyền thông báo, VietCalendar SHALL phát thông báo hệ điều hành đúng giờ cho nhắc sự kiện đến hạn, kể cả khi thu nhỏ hoặc ngoại tuyến bằng các lần diễn ra sắp tới đã lưu đệm, và mở sự kiện tương ứng khi bấm thông báo.

#### Scenario: Nhắc lịch đến hạn phát thông báo hệ điều hành khi ngoại tuyến

- **WHEN** nhắc sự kiện trong bộ nhớ đệm đến hạn khi ứng dụng desktop thu nhỏ hoặc ngoại tuyến
- **THEN** ứng dụng hiển thị thông báo hệ điều hành với tiêu đề sự kiện bằng tiếng Việt và giờ bắt đầu, rồi đưa sự kiện vào tiêu điểm trong VietCalendar khi người dùng bấm.

### Requirement: Email nhắc lịch qua SMTP sản xuất có xác thực
**Đợt:** MVP

Tiến trình gửi thư SHALL hỗ trợ SMTP TLS/STARTTLS có xác thực cho thư nhắc lịch và thư mời, thử lại có giới hạn với thời gian chờ tăng theo cấp số nhân và đánh dấu mục gửi thất bại vĩnh viễn trong hộp thư đi là lỗi thay vì thử lại vô hạn.

#### Scenario: Giới hạn thử lại khi SMTP lỗi

- **WHEN** gửi một email trong hộp thư đi thất bại quá số lần thử tối đa đã cấu hình
- **THEN** tiến trình đánh dấu mục gửi thất bại với lỗi cuối cùng và ngừng thử lại.

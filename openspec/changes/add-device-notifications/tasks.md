## 1. Email nhắc lịch qua SMTP sản xuất (`apps/api-rs`)

- [ ] 1.1 Mở rộng `apps/api-rs/src/mail.rs` với TLS/STARTTLS, xác thực SMTP (`SMTP_HOST`, `SMTP_PORT`, `SMTP_USER`, `SMTP_PASS`, `SMTP_FROM`), chờ tăng theo cấp số nhân và giới hạn lần thử (trạng thái gửi thất bại trong `outbox`).
- [ ] 1.2 Thêm unit test cho giới hạn thử lại và xử lý lỗi vĩnh viễn.

## 2. Thông báo hệ điều hành trên desktop (`apps/desktop`)

- [ ] 2.1 Viết bộ điều hợp thông báo hệ điều hành Rust và bộ lập lịch nền `tokio` trong `apps/desktop` cho các lần sắp diễn ra đã lưu đệm, làm mới khi đồng bộ và hoạt động qua giai đoạn ngoại tuyến.
- [ ] 2.2 Khi bấm thông báo, đưa cửa sổ VietCalendar lên tiêu điểm và mở đúng lần diễn ra.

## 3. Tích hợp thông báo F-Eco và giao diện Thiết lập

- [ ] 3.1 Thêm bộ điều hợp gửi thông báo F-Eco cấu hình được trong `apps/api-rs/src/alarms.rs`, vô hiệu khi chưa cấu hình.
- [ ] 3.2 Khai báo tùy chọn kênh (`desktopNotifications`, `emailReminders`) trong `docs/api-contract.yaml` và thiết lập desktop.

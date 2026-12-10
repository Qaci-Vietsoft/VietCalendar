# Thay đổi: Thông báo desktop native, email nhắc lịch và tích hợp thông báo F-Eco

## Lý do

VietCalendar hiện chỉ hiển thị thông báo trong ứng dụng khi có cửa sổ mở và gửi email tới Mailpit cục bộ không có TLS hoặc xác thực. Đợt 1 cần thông báo thiết bị đúng giờ kể cả khi thu nhỏ hoặc ngoại tuyến, email nhắc lịch thực tế và tích hợp kênh F-Eco.

## Phạm vi thay đổi

- Thêm thông báo hệ điều hành vào client Rust `egui` (`apps/desktop`), với bộ lập lịch nhắc nền `tokio` đọc bộ đệm SQLite để thông báo đúng giờ khi thu nhỏ hoặc ngoại tuyến.
- Nâng cấp `apps/api-rs/src/mail.rs` để hỗ trợ SMTP sản xuất qua STARTTLS/TLS, xác thực bằng tên người dùng/mật khẩu, `SMTP_FROM` tùy chỉnh và thử lại có giới hạn với thời gian chờ tăng theo cấp số nhân, khắc phục lỗi SMTP vĩnh viễn bị thử lại vô hạn.
- Thêm giao diện chuyển tiếp phía máy chủ cho lời mời và nhắc lịch đủ điều kiện tới kênh thông báo F-Eco khi được cấu hình.
- Thêm tùy chọn thông báo trong Thiết lập, gồm bật/tắt thông báo hệ điều hành, bật/tắt email nhắc lịch và nút gửi thông báo thử.

## Nhóm chức năng

- **Sửa đổi:** `tasks-notifications`

## Tác động

- `apps/desktop`: bộ điều hợp thông báo hệ điều hành, lập lịch `tokio` đọc bộ đệm SQLite và liên kết mở sự kiện khi bấm thông báo.
- `apps/api-rs`: SMTP có TLS/xác thực và giới hạn thử lại trong `mail.rs`, điểm tích hợp F-Eco trong `alarms.rs` và lược đồ thiết lập trong `docs/api-contract.yaml`.
- `apps/desktop`: điều khiển thông báo trong Thiết lập và lời nhắc xin quyền.

## Truy vết

- App: VietCalendar.
- VS-FEAT-01, tab [VietCalendar](https://drive.google.com/uc?export=download&id=1QKm-8-n4K8o38LI1dzFAY5KYYl3Nr3Cw). Dòng 7 (Home — Reminders / Notifications).
- WBS, sheet «WBS & Gantt»: 7.2 (Home).
- Kiến trúc liên quan: [ADR desktop](../../../docs/adr/0002-egui-desktop-client.md).

## Không làm

Không thay đổi quy trình duyệt lời mời hoặc cung cấp hạ tầng gửi thư.

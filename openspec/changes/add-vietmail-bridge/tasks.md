## 1. Nhận lời mời VietMail và gửi phản hồi (`apps/api-rs`, `apps/desktop`)

- [ ] 1.1 Thêm `POST /invites/import-ics` vào `docs/api-contract.yaml` và hiện thực trong `apps/api-rs` để nhận `.ics` `METHOD=REQUEST` từ VietMail, chuyển người gửi chưa biết vào hàng đợi duyệt.
- [ ] 1.2 Gửi thư `text/calendar; method=REPLY` về người tổ chức khi người dùng trả lời Có/Không/Có thể cho lời mời nhận qua email.
- [ ] 1.3 Đăng ký xử lý liên kết sâu `vietcalendar://` trong `apps/desktop` để «Thêm vào VietCalendar» trong VietMail mở thẳng lời mời.

## 2. Tương thích .ics của Google/Outlook (`apps/api-rs`)

- [ ] 2.1 Ánh xạ bí danh múi giờ Windows sang IANA (tập con CLDR, gồm `SE Asia Standard Time`, `UTC`, `Pacific Standard Time`, `Eastern Standard Time`, v.v.) trong `apps/api-rs/src/ics.rs`.
- [ ] 2.2 Thêm kiểm thử dùng mẫu `.ics` Google Calendar và Outlook để nhập rồi xuất lại sự kiện lặp có ngoại lệ.

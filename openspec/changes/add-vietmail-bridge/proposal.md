# Thay đổi: Tích hợp lời mời VietMail và tương thích .ics của Google/Outlook

## Lý do

Đợt 1 yêu cầu chuyển lời mời giữa VietCalendar và VietMail (gửi vào thư, thêm trực tiếp vào lịch, trả RSVP và cập nhật cuộc họp về VietMail), cùng nhập/xuất `.ics` tương thích Google Calendar và Microsoft Outlook.

## Phạm vi thay đổi

- Định nghĩa hợp đồng liên thông với VietMail:
  - Thư mời và cập nhật gửi đi kèm phần RFC 5545 `text/calendar` (`METHOD=REQUEST`, `CANCEL`, `REPLY`) và liên kết VietCalendar (`vietcalendar://invite?token=...` trên desktop).
  - Thêm API xác thực «Thêm từ VietMail» (`POST /invites/import-ics`) và xử lý liên kết desktop để VietMail chuyển lời mời `.ics` trực tiếp, theo quy tắc duyệt người lạ.
  - Khi người dùng trả lời Có/Không/Có thể cho sự kiện từ VietMail, gửi phản hồi `.ics` `METHOD=REPLY` về email người tổ chức để VietMail phản ánh trạng thái mới.
- Củng cố `apps/api-rs/src/ics.rs` với ánh xạ bí danh múi giờ Windows sang IANA (ví dụ `SE Asia Standard Time` → `Asia/Ho_Chi_Minh`) và mẫu kiểm thử xuất từ Google Calendar và Outlook.

## Nhóm chức năng

- **Sửa đổi:** `invitations-rsvp`, `calendar-events`

## Tác động

- `apps/api-rs`: `POST /invites/import-ics`, tạo thư `METHOD=REPLY` trong `mail.rs`, ánh xạ TZID Windows và kiểm thử tương thích trong `ics.rs`.
- `apps/desktop`: xử lý giao thức liên kết `vietcalendar://` để mở lời mời trực tiếp trong client `egui`.
- `docs/api-contract.yaml`: lược đồ `/invites/import-ics`.

## Truy vết

- App: VietCalendar.
- VS-FEAT-01, tab [VietCalendar](https://drive.google.com/uc?export=download&id=1QKm-8-n4K8o38LI1dzFAY5KYYl3Nr3Cw). Dòng 11 (Home — Import/Export), 14 (Lời mời — Invite attendees, RSVP) và 16 (Tích hợp — VietMail).
- WBS, sheet «WBS & Gantt»: 7.2 (Home), 7.4 (Lời mời) và 7.5 (Tích hợp).
- Kiến trúc liên quan: [ADR desktop](../../../docs/adr/0002-egui-desktop-client.md).

## Không làm

Không đồng bộ lịch Google/Outlook hai chiều hay thay đổi quy tắc duyệt người lạ.

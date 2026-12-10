## ADDED Requirements

### Requirement: Nhận lời mời từ VietMail và gửi phản hồi
**Đợt:** MVP

VietCalendar SHALL nhận dữ liệu `.ics` `METHOD=REQUEST` từ VietMail qua `POST /invites/import-ics` (và liên kết sâu `vietcalendar://`), đưa người gửi chưa biết qua luồng duyệt lời mời và gửi thư `text/calendar; method=REPLY` tới người tổ chức khi người dùng phản hồi Có, Không hoặc Có thể.

#### Scenario: Thêm lời mời từ VietMail và gửi RSVP

- **WHEN** VietMail chuyển lời mời `.ics` `METHOD=REQUEST` tới `POST /invites/import-ics` và người nhận trả lời Có
- **THEN** VietCalendar thêm sự kiện vào lịch người nhận và đặt thư `.ics` `METHOD=REPLY` gửi đến email người tổ chức vào hàng đợi.

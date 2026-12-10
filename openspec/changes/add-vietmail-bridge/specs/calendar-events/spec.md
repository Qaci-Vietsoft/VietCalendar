## ADDED Requirements

### Requirement: Tương thích múi giờ và lặp trong .ics của Google và Outlook
**Đợt:** MVP

Trình nhập `.ics` SHALL ánh xạ mã múi giờ Windows phổ biến (như `SE Asia Standard Time` → `Asia/Ho_Chi_Minh`) sang IANA và giữ ngữ nghĩa của `RRULE`, `EXDATE` và `RECURRENCE-ID` khi nhập sự kiện lặp xuất từ Google Calendar hoặc Microsoft Outlook.

#### Scenario: Nhập sự kiện Outlook lặp với TZID Windows

- **WHEN** người dùng nhập tệp `.ics` có `TZID=SE Asia Standard Time` và `RRULE` hằng tuần với một `EXDATE`
- **THEN** VietCalendar chuẩn hóa múi giờ sự kiện thành `Asia/Ho_Chi_Minh` và giữ quy tắc lặp cùng ngày bị loại.

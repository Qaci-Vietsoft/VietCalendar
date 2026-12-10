## ADDED Requirements

### Requirement: Sinh nhật dương lịch và âm lịch của liên hệ
**Đợt:** MVP

Danh bạ cá nhân SHALL hỗ trợ sinh nhật dương hoặc âm lịch tùy chọn (tháng, ngày, năm sinh tùy chọn, loại lịch và cờ tháng nhuận). VietCalendar SHALL hiển thị các sinh nhật dưới dạng mục cả ngày lặp lại trên lớp lịch «Sinh nhật» có thể bật/tắt, dùng `clamp_last_day` cho tháng âm thiếu.

#### Scenario: Sinh nhật âm lịch xuất hiện trên lịch

- **WHEN** người dùng lưu liên hệ có sinh nhật âm lịch (ví dụ 15/08 âm lịch) và bật lớp «Sinh nhật»
- **THEN** ngày dương tương ứng của mỗi năm được truy vấn hiển thị sinh nhật của liên hệ.

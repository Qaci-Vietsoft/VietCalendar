# Đặc tả booking-pages

## Purpose

Quản lý lịch hẹn của chủ lịch, tra cứu khung giờ công khai, giới hạn sức chứa và khách tự quản lý chỗ đã đặt. Lời mời họp nội bộ và đặt tài nguyên thuộc phạm vi khác.

## Requirements

### Requirement: Công bố khung giờ đặt hẹn
**Đợt:** Beta

Chủ lịch SHALL cấu hình khung giờ hằng tuần, thời lượng, khoảng đệm và giới hạn hằng ngày (`maxPerDay`) qua `/schedules` và `/schedules/{id}`. Người gọi công khai SHALL đọc được thông tin lịch hẹn qua `GET /public/{slug}` và khung giờ hợp lệ qua `/public/{slug}/slots` theo múi giờ địa phương của lịch hẹn.

#### Scenario: Đọc lịch hẹn đã công bố

- **WHEN** người gọi chưa xác thực yêu cầu thông tin lịch hẹn và khoảng thời gian tìm khung giờ
- **THEN** `GET /public/{slug}` trả thông tin lịch hẹn và `GET /public/{slug}/slots` trả các khung giờ hợp lệ.

#### Scenario: Áp dụng khoảng đệm và giới hạn ngày

- **WHEN** lịch hẹn đã xác nhận chiếm khoảng `bufferBefore`/`bufferAfter` của một khung giờ hoặc đã đạt `maxPerDay` theo múi giờ địa phương của lịch hẹn
- **THEN** `/public/{slug}/slots` bỏ các khung giờ bị trùng hoặc vượt giới hạn và API từ chối ghi các lượt đặt đó.

### Requirement: Đặt một khung giờ
**Đợt:** Beta

Luồng công khai SHALL nhận tên và email của khách qua `/public/{slug}/bookings` và kiểm tra sức chứa khi ghi.

#### Scenario: Hai khách cùng đặt

- **WHEN** hai khách gửi cùng giờ bắt đầu đang trống
- **THEN** chỉ một khách đặt được và nhận liên kết quản lý riêng.

### Requirement: Quản lý lượt đặt hẹn
**Đợt:** Beta

Khách SHALL xem, đổi giờ hoặc hủy cuộc hẹn qua `/bookings/{token}`. Khi chủ lịch sửa toàn bộ sự kiện có giờ liên kết (`scope=all`) hoặc xóa sự kiện, lượt đặt SHALL đồng bộ và khách được thông báo. Xóa lịch của chủ lịch SHALL hủy các lượt đã xác nhận và gửi email. Khách SHALL vẫn hủy được qua `DELETE /bookings/{token}` khi lịch hẹn bị tắt hoặc chủ lịch mất quyền `edit` trên lịch.

#### Scenario: Khung giờ thay thế không khả dụng

- **WHEN** khách gửi yêu cầu đổi giờ không thành công
- **THEN** lượt đặt trước đó được giữ.

#### Scenario: Chủ lịch sửa hoặc hủy sự kiện liên kết hay xóa lịch

- **WHEN** chủ lịch sửa sự kiện liên kết (`scope=all`), xóa sự kiện đó hoặc xóa lịch chứa lịch hẹn
- **THEN** lượt đặt đã xác nhận được đồng bộ sang giờ mới hoặc chuyển sang trạng thái đã hủy và khách nhận thư cập nhật hoặc thư hủy.

#### Scenario: Hủy khi chủ lịch mất quyền hoặc lịch hẹn bị tắt

- **WHEN** lịch hẹn bị tắt hoặc chủ lịch mất quyền `edit` trên lịch chứa lịch hẹn
- **THEN** API từ chối lượt đặt mới và yêu cầu đổi giờ, còn khách đã đặt vẫn hủy được qua `DELETE /bookings/{token}` để giải phóng chỗ.

# Đặc tả tasks-notifications

## Purpose

Nhắc lịch theo giờ và trạng thái thông báo trong ứng dụng. Thư mời họp và xác nhận đặt hẹn thuộc phạm vi khác.

## Requirements

### Requirement: Gửi nhắc lịch
**Đợt:** MVP

Hệ thống SHALL kiểm tra thời gian nhắc trước là số nguyên phút từ `0` đến `40320`, gửi nhắc lịch đến hạn qua thông báo trong app hoặc email trong hàng đợi, vô hiệu email nhắc lịch đang chờ khi sửa hoặc xóa sự kiện và cung cấp thông báo qua `/notifications` và `/notifications/{id}/read`.

#### Scenario: Gửi nhắc lịch đến hạn

- **WHEN** nhắc lịch đã cấu hình đến hạn và sự kiện vẫn còn
- **THEN** hệ thống tạo thông báo trong ứng dụng hoặc email cục bộ tương ứng và mục trong `/notifications` có thể được đánh dấu đã đọc qua `/notifications/{id}/read`.

#### Scenario: Vô hiệu email nhắc đang chờ khi sự kiện đổi

- **WHEN** sự kiện bị sửa hoặc xóa trước khi gửi email nhắc trong hàng đợi
- **THEN** email nhắc đang chờ của sự kiện bị vô hiệu để thư cũ không được gửi.

## ADDED Requirements

### Requirement: Nguồn ngày lễ Việt Nam hằng năm có chữ ký số
**Đợt:** MVP

VietCalendar SHALL nạp ngày lễ theo quy định của Việt Nam, ngày nghỉ bù và ngày làm bù (gồm Tết 2027) từ gói ký bằng Ed25519, MUST xác minh chữ ký mật mã và phiên bản gói không giảm trước khi kích hoạt cập nhật, và SHALL giữ gói đã xác minh gần nhất nếu cập nhật từ xa không qua xác minh.

#### Scenario: Từ chối gói ngày lễ bị sửa

- **WHEN** trình cập nhật tải gói có nội dung không khớp chữ ký Ed25519 hoặc `bundleVersion` thấp hơn gói đang dùng
- **THEN** máy chủ từ chối cập nhật, ghi lỗi xác minh và tiếp tục phục vụ gói đã xác minh trước đó.

#### Scenario: Hiển thị ngày nghỉ và ngày làm bù Tết 2027

- **WHEN** client gọi `/almanac` hoặc truy vấn giờ rảnh/bận cho các ngày trong gói 2027 đã xác minh
- **THEN** ngày nghỉ Tết 2027 theo quy định và ngày làm bù đã cấu hình xuất hiện trong nhãn và phép tính ngày làm việc, trừ khi `day_adjustment` của tổ chức ghi đè.

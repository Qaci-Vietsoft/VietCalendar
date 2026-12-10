## ADDED Requirements

### Requirement: Tạo nhanh bằng tiếng Việt tự nhiên qua trình cắm AI
**Đợt:** Beta

Giao diện tạo nhanh SHALL nhận mô tả sự kiện bằng tiếng Việt tự nhiên và tạo bản nháp để duyệt qua nhà cung cấp do người dùng chọn (mô hình nhỏ trên máy, khóa API do người dùng cấp, MCP hoặc bộ phân tích cục bộ theo quy tắc). Bộ phân tích MUST chỉ nhận dữ liệu bản nháp JSON có cấu trúc, MUST NOT chạy mã bên thứ ba và MUST yêu cầu người dùng xác nhận trước khi tạo sự kiện.

#### Scenario: Phân tích câu tiếng Việt bằng bộ xử lý cục bộ và xác nhận

- **WHEN** người dùng nhập `"Họp nhóm thứ 5 tuần sau 9h30 đến 11h"` trong Tạo nhanh
- **THEN** bộ xử lý hiện hành (hoặc bộ dự phòng theo quy tắc) điền tiêu đề, ngày và khoảng 09:30–11:00 theo múi giờ người dùng vào bản xem trước để xác nhận trước khi lưu.

#### Scenario: Từ chối đầu ra không hợp lệ hoặc không an toàn

- **WHEN** nhà cung cấp AI trả kết quả không phải JSON hoặc sai lược đồ
- **THEN** VietCalendar bỏ phản hồi mà không thực thi, chuyển sang bộ phân tích theo quy tắc và hiển thị thông báo tiếng Việt.

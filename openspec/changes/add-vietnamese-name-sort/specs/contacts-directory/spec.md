## ADDED Requirements

### Requirement: Sắp xếp tên tiếng Việt và tìm kiếm không dấu
**Đợt:** MVP

Danh bạ cá nhân (`GET /contacts`) và danh bạ tổ chức (`GET /directory/people`) SHALL sắp theo tên gọi tiếng Việt (từ cuối phân tách bằng khoảng trắng) trước, họ tên đầy đủ sau theo thứ tự chữ cái tiếng Việt (`A < Ă < Â`, `D < Đ`, `E < Ê`, `O < Ô < Ơ`, `U < Ư`), và SHALL hỗ trợ tìm kiếm không phân biệt dấu.

#### Scenario: Sắp theo tên gọi và dấu tiếng Việt

- **WHEN** danh bạ có `Nguyễn Minh Bình`, `Trần Văn An` và `Phạm Thành Đạt`
- **THEN** `GET /contacts` trả theo thứ tự `Trần Văn An`, `Nguyễn Minh Bình`, `Phạm Thành Đạt`.

#### Scenario: Tìm danh bạ không phân biệt dấu

- **WHEN** người dùng tìm danh bạ với từ khóa `dat`
- **THEN** kết quả có `Phạm Thành Đạt`.

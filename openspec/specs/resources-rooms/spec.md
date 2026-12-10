# Đặc tả resources-rooms

## Purpose

Tra cứu phòng và thiết bị trong tổ chức, áp dụng đặt chỗ độc quyền và chiếu lịch tài nguyên. Lịch cá nhân và lịch đặt hẹn công khai thuộc phạm vi khác.

## Requirements

### Requirement: Tra cứu tài nguyên
**Đợt:** Beta

Bộ chọn tài nguyên SHALL liệt kê phòng và thiết bị từ `/resources`, cho lọc theo tầng, sức chứa, thiết bị và cho xem lịch của chúng.

#### Scenario: Thu hẹp danh sách tài nguyên

- **WHEN** người tổ chức họp lọc theo tầng, sức chứa hoặc thiết bị
- **THEN** bộ chọn hiển thị các tài nguyên phù hợp.

### Requirement: Đặt tài nguyên độc quyền
**Đợt:** Beta

Thao tác ghi sự kiện SHALL áp dụng đặt độc quyền phòng và thiết bị trên khoảng nửa mở `[start, end)` (cho phép đặt liền kề), SHALL từ chối đặt tài nguyên lặp có lần diễn ra cách lần đầu quá 366 ngày (`422`) và SHALL chiếu lượt đặt lên lịch tài nguyên, che thành «Bận» và bỏ khỏi tìm kiếm văn bản khi người xem thiếu quyền `details` trên lịch nguồn.

#### Scenario: Đặt trùng và đặt liền kề

- **WHEN** hai thao tác ghi cố đặt cùng tài nguyên vào thời gian chồng nhau
- **THEN** một thao tác thành công và thao tác kia báo xung đột, còn lượt bắt đầu đúng lúc lượt trước kết thúc được phép.

#### Scenario: Từ chối chuỗi đặt tài nguyên quá dài

- **WHEN** người dùng lưu sự kiện lặp đặt tài nguyên với lần diễn ra cách lần đầu quá 366 ngày
- **THEN** API từ chối ghi với `422` (`Resource series must end within 366 days`).

#### Scenario: Chỉnh sửa lần lặp thất bại

- **WHEN** lần diễn ra được chỉnh sửa xung đột với một lượt đặt tài nguyên
- **THEN** các lượt đặt trước đó được giữ.

#### Scenario: Quyền riêng tư trên lịch tài nguyên

- **WHEN** người xem mở lịch tài nguyên có lượt đặt từ lịch nguồn mà người xem thiếu quyền `details`
- **THEN** khoảng được chiếu hiển thị là «Bận» và bị bỏ khỏi `/occurrences?search=...`.

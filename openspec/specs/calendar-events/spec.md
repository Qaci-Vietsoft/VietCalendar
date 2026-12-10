# Đặc tả calendar-events

## Purpose

Các chế độ xem lịch, vòng đời và loại sự kiện, khai triển chuỗi lặp, tìm kiếm lần diễn ra và trao đổi iCalendar. Phản hồi lời mời và khóa độc quyền tài nguyên thuộc phạm vi khác.

## Requirements

### Requirement: Chế độ xem lịch
**Đợt:** MVP

Lịch SHALL có chế độ ngày, tuần, tháng và danh sách trên các lịch đã chọn, dùng định dạng tiếng Việt và bắt đầu tuần vào thứ Hai.

#### Scenario: Điều hướng lịch

- **WHEN** người dùng chuyển chế độ xem
- **THEN** lịch hiển thị các ngày tương ứng và giữ thiết lập ẩn/hiện lịch.

### Requirement: Chế độ xem năm
**Đợt:** Beta

Lịch SHALL hiển thị tổng quan năm đã chọn và cho mở một ngày từ chế độ này.

#### Scenario: Mở ngày từ chế độ năm

- **WHEN** người dùng chọn một ngày trong chế độ năm
- **THEN** lịch mở ngày đã chọn và giữ thiết lập ẩn/hiện lịch.

### Requirement: Sự kiện có giờ và cả ngày
**Đợt:** MVP

Người dùng có quyền sửa SHALL tạo, di chuyển, đổi thời lượng và xóa được sự kiện loại `event` qua `/events` và `/events/{id}` khi thích hợp.

#### Scenario: Lưu sự kiện cả ngày

- **WHEN** sự kiện được lưu bằng ngày bắt đầu theo lịch dân sự và ngày kết thúc loại trừ
- **THEN** sau khi tải lại, sự kiện hiển thị đến hết ngày trước ngày kết thúc.

#### Scenario: Khai triển chuỗi có giờ qua lần đổi giờ mùa hè

- **WHEN** cuộc họp hằng tuần đi qua lần đổi độ lệch UTC trong múi giờ sự kiện
- **THEN** mỗi lần diễn ra hợp lệ giữ giờ bắt đầu địa phương đã đặt và thời lượng thực.

### Requirement: Giờ tập trung và vắng mặt
**Đợt:** GA

Người dùng có quyền sửa SHALL tạo, di chuyển, đổi thời lượng và xóa được giờ tập trung và sự kiện vắng mặt qua `/events` và `/events/{id}` khi thích hợp. Sự kiện vắng mặt SHALL luôn được tính là bận bất kể cờ `busy`.

#### Scenario: Tính thời gian vắng mặt là bận

- **WHEN** sự kiện được lưu với `kind` là `outOfOffice`
- **THEN** tính rảnh/bận và kiểm tra xung đột coi sự kiện là bận kể cả khi `busy` là false.

### Requirement: Phạm vi chỉnh sửa sự kiện lặp
**Đợt:** MVP

Hệ thống SHALL hỗ trợ lặp theo RRULE và sửa hoặc hủy riêng một lần, từ lần này trở đi hoặc toàn bộ chuỗi.

#### Scenario: Đổi giờ một lần ngoại lệ

- **WHEN** một lần diễn ra được chuyển vào khoảng truy vấn từ `/occurrences`
- **THEN** lần đã chuyển xuất hiện đúng một lần và giữ định danh lặp ban đầu.

#### Scenario: Tách chuỗi lặp

- **WHEN** người dùng áp dụng chỉnh sửa cho lần này và các lần sau
- **THEN** các lần và ngoại lệ trước đó vẫn thuộc chuỗi gốc.

### Requirement: Tìm kiếm lần diễn ra
**Đợt:** MVP

Hệ thống SHALL tìm theo tiêu đề, địa điểm và mô tả trong khoảng đã chọn trên các lịch người xem có ít nhất quyền `details`, và bỏ hoàn toàn lịch chỉ có quyền `busy` khỏi `/occurrences?search=...`.

#### Scenario: Tìm bằng tiếng Việt không dấu

- **WHEN** người dùng gọi `/occurrences?search=...` với từ khóa tiếng Việt không dấu
- **THEN** kết quả có văn bản có dấu tương ứng từ lịch có quyền `details` và bỏ hoàn toàn lịch chỉ có quyền `busy`.

### Requirement: Trao đổi dữ liệu lịch
**Đợt:** MVP

Hệ thống SHALL hỗ trợ tập con iCalendar qua `/calendars/{id}/import` và `/calendars/{id}/export`, giữ nhắc lịch `VALARM` và thuộc tính `X-VIETCALENDAR-LUNAR`, `X-VIETCALENDAR-KIND`, `X-VIETCALENDAR-TZID`, với giới hạn nhập 5 MiB cho thân yêu cầu và 500 thành phần sự kiện.

#### Scenario: Xuất rồi nhập sự kiện được hỗ trợ

- **WHEN** người có quyền xuất sự kiện có giờ, theo ngày hoặc lặp với ngoại lệ, nhắc lịch và thuộc tính `X-VIETCALENDAR-*`, rồi nhập tệp trong giới hạn 5 MiB và 500 sự kiện
- **THEN** ngày, múi giờ, loại, nhắc lịch và ngoại lệ được hỗ trợ đều được giữ và lần nhập lại bỏ qua UID đã có.

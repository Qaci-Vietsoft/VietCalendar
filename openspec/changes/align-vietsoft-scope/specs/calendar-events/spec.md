## ADDED Requirements

### Requirement: Đăng ký nguồn iCalendar chỉ đọc
**Đợt:** MVP

Người dùng SHALL đăng ký được URL nguồn iCalendar (`.ics`) qua HTTP hoặc HTTPS. Hệ thống SHALL hiển thị nguồn như một lịch chỉ đọc riêng và làm mới định kỳ, phản ánh mục thêm, đổi và xóa mà không tạo lần diễn ra trùng. Khi làm mới thất bại, hệ thống SHALL giữ ảnh chụp thành công gần nhất và hiển thị lỗi.

#### Scenario: Đăng ký và làm mới

- **WHEN** người dùng thêm URL nguồn hợp lệ rồi bên phát hành cập nhật hoặc xóa sự kiện
- **THEN** sự kiện xuất hiện trong lịch chỉ đọc và lần làm mới thành công kế tiếp phản ánh thay đổi của bên phát hành mà không trùng lặp.

#### Scenario: Giữ ảnh chụp trước đó

- **WHEN** nguồn tạm thời không tải được hoặc trả dữ liệu lịch không hợp lệ
- **THEN** sự kiện đã tải vẫn hiển thị và đăng ký nguồn báo lỗi làm mới.

### Requirement: Nhập thời khóa biểu bằng cách dán hoặc mở tệp
**Đợt:** MVP

Ứng dụng SHALL nhận thời khóa biểu của trường phổ thông hoặc đại học bằng cách dán nội dung hay mở tệp, xem trước lớp học với thứ trong tuần, giờ bắt đầu và kết thúc địa phương, ngày đầu và cuối kỳ, và cho người có quyền ghi xác nhận nhập vào lịch đã chọn. Lớp đã xác nhận SHALL thành sự kiện lặp hằng tuần trong ngày của học kỳ. Trường thiếu hoặc sai SHALL được báo trước khi xác nhận.

#### Scenario: Nhập thời khóa biểu học kỳ

- **WHEN** người dùng dán hoặc mở tệp thời khóa biểu, xem trước giờ hằng tuần và khoảng học kỳ hợp lệ, rồi xác nhận nhập
- **THEN** lịch đích hiện lớp vào giờ địa phương đã cho mỗi tuần theo lịch trong khoảng học kỳ.

#### Scenario: Sửa thời khóa biểu không hợp lệ

- **WHEN** tệp có lớp với giờ kết thúc trước giờ bắt đầu
- **THEN** bản xem trước đánh dấu mục đó và mục đó không được nhập.

### Requirement: Nhập lịch học và lịch thi từ cổng đào tạo
**Đợt:** Beta

Khi CQ1 cấp quyền truy cập cổng đào tạo của trường, VietCalendar SHALL cho người dùng lấy lịch học và lịch thi từ cổng, xem trước các mục có sẵn và xác nhận nhập vào lịch họ có thể sửa. Lớp hằng tuần SHALL giữ giới hạn học kỳ và kỳ thi SHALL giữ ngày giờ riêng.

#### Scenario: Nhập lịch học và lịch thi qua CQ1

- **WHEN** sinh viên có quyền lấy lịch qua CQ1 và xác nhận bản xem trước
- **THEN** lịch đích hiển thị lớp lặp trong kỳ đã định và từng kỳ thi vào ngày giờ từ cổng.

#### Scenario: Không truy cập được CQ1

- **WHEN** tích hợp cổng qua CQ1 không khả dụng
- **THEN** ứng dụng báo chưa thể lấy lịch qua cổng và người dùng vẫn có thể dán hoặc tải tệp thời khóa biểu lên.

### Requirement: Dán liên kết họp vào sự kiện
**Đợt:** MVP

Người chỉnh sửa sự kiện SHALL dán, thay hoặc xóa được URL họp. Chi tiết sự kiện SHALL nhận diện liên kết họp HTTP và HTTPS hợp lệ, gồm VietMeet, Microsoft Teams, Google Meet, Zoom và nhà cung cấp khác, và hiện nút «Tham gia» cho người có quyền xem chi tiết. Nút SHALL mở liên kết đã lưu bằng trình xử lý URL của hệ thống.

#### Scenario: Mở liên kết họp

- **WHEN** người chỉnh sửa lưu URL VietMeet, Teams, Google Meet, Zoom hoặc URL họp hợp lệ khác và người xem có quyền chọn «Tham gia»
- **THEN** hệ điều hành mở URL đó trong trình duyệt hoặc ứng dụng họp tương ứng.

#### Scenario: Gỡ liên kết họp

- **WHEN** người chỉnh sửa gỡ URL họp đã lưu
- **THEN** chi tiết sự kiện không còn hiện «Tham gia».

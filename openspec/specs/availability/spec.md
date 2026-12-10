# Đặc tả availability

## Purpose

So sánh giờ rảnh/bận của người tham dự và tài nguyên, lớp lịch đồng nghiệp của «Tìm người» và gợi ý giờ họp. Khóa đặt phòng độc quyền và tạo khung giờ đặt hẹn công khai thuộc phạm vi khác.

## Requirements

### Requirement: Khung giờ rảnh chung
**Đợt:** Beta

Cả `/availability` và `/suggestions` SHALL nhận `resourceIds` tùy chọn cùng `userIds`, và `/suggestions` SHALL xếp đề xuất trong giờ làm việc đã cấu hình theo múi giờ địa phương của người tham dự, tránh khoảng bận và tài nguyên bị trùng.

#### Scenario: Tìm giờ họp qua các múi giờ

- **WHEN** người tham dự có giờ làm việc khác nhau, cuộc họp đã nhận lời, giờ tập trung bận, thời gian vắng mặt hoặc phòng/thiết bị được chọn
- **THEN** gợi ý nằm trong phần giao sau khi loại xung đột và cho phép các cuộc hẹn liền kề.

#### Scenario: Áp dụng điều chỉnh ngày làm việc

- **WHEN** quản trị viên ghi đè một ngày thành `nghỉ bù` hoặc `làm bù`
- **THEN** gợi ý tính đến điều chỉnh đó.

### Requirement: Lớp lịch Tìm người
**Đợt:** Beta

«Tìm người» SHALL chồng lịch của tối đa năm đồng nghiệp đã chọn theo quyền lịch của người xem, bỏ lịch phòng/tài nguyên khi xác định quyền đối với đồng nghiệp, trừ các khoảng sự kiện chi tiết đã biết khỏi khoảng bận từ `/availability` để tránh hiển thị trùng, lưu người đã chọn theo tài khoản trên thiết bị, giữ các khối chỉ đọc và ẩn khi ngoại tuyến, đồng thời liệt kê đồng nghiệp có quyền `none` với nhãn không có quyền truy cập.

#### Scenario: So sánh quyền xem chi tiết, rảnh/bận và không có quyền

- **WHEN** người xem chọn đồng nghiệp ở chế độ ngày hoặc tuần
- **THEN** lớp lịch dùng `/occurrences` cho lịch quyền `details`, dùng `/availability` cho khối giờ «Bận» sau khi loại trùng với sự kiện chi tiết, bỏ lịch tài nguyên và gắn nhãn không có quyền cho đồng nghiệp quyền `none`.

#### Scenario: Chuyển chế độ xem hoặc ngoại tuyến

- **WHEN** người xem chuyển sang tháng, danh sách hoặc năm, hoặc chuyển sang ngoại tuyến
- **THEN** chế độ tháng và danh sách hiển thị lớp chi tiết, chế độ năm không có lớp Tìm người và chế độ ngoại tuyến ẩn lớp lịch đồng nghiệp.

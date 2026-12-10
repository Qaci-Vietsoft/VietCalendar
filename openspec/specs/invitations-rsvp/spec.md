# Đặc tả invitations-rsvp

## Purpose

Gửi lời mời họp, giới hạn quyền khách mời, phản hồi RSVP và đề xuất giờ khác cho đồng nghiệp và khách bên ngoài. ACL chia sẻ lịch và luồng đặt hẹn công khai thuộc phạm vi khác.

## Requirements

### Requirement: Gửi lời mời
**Đợt:** MVP

Người tổ chức SHALL mời được đồng nghiệp và địa chỉ bên ngoài và gửi thư mời, cập nhật, hủy. Thao tác thêm hoặc bỏ khách của chuỗi lặp SHALL bị từ chối khi chỉ sửa một lần (`scope=this`).

#### Scenario: Gửi và thay đổi lời mời

- **WHEN** người tổ chức lưu cuộc họp có khách rồi cập nhật hoặc hủy
- **THEN** hệ thống thư cục bộ ghi nhận các bước, kèm tệp iCalendar để trao đổi lịch họp.

#### Scenario: Từ chối thay danh sách khách cho một lần diễn ra

- **WHEN** người tổ chức thử thêm hoặc bỏ khách với `scope=this`
- **THEN** API trả `422` và hướng dẫn thay khách cho toàn bộ chuỗi.

### Requirement: Quyền truy cập và nhận lời mời của khách
**Đợt:** MVP

Thành viên đáng tin cậy trong danh bạ (quản trị viên hoặc người thuộc phòng ban hay nhóm được quản lý trong tổ chức của người tổ chức) SHALL được liên kết tự động khi được mời để truy cập trong ứng dụng qua `/events/{id}`. Tài khoản chưa được tin cậy hoặc tự đăng ký SHALL nhận `404` trên `/events/{id}` và `/events/{id}/rsvp` cho đến khi nhận lời mời qua liên kết `/invites/{token}` trong email, với phiên đăng nhập có đúng địa chỉ được mời.

#### Scenario: Thành viên đáng tin cậy và tài khoản tự đăng ký

- **WHEN** người tổ chức mời thành viên đáng tin cậy trong danh bạ và tài khoản tự đăng ký ngoài danh bạ đáng tin cậy
- **THEN** thành viên đáng tin cậy truy cập được `/events/{id}` ngay, còn tài khoản tự đăng ký nhận `404` cho đến khi mở `/invites/{token}` bằng phiên có đúng email được mời.

#### Scenario: Tài khoản đăng nhập khác dùng liên kết riêng

- **WHEN** người dùng đăng nhập bằng email khác gửi RSVP hoặc đề xuất qua `/invites/{token}`
- **THEN** phản hồi được ghi cho lời mời và tài khoản đó không được liên kết để truy cập `/events/{id}` trong ứng dụng.

### Requirement: Phản hồi của khách mời
**Đợt:** MVP

Khách có quyền SHALL nhận, từ chối hoặc tạm nhận cả chuỗi với ghi chú tùy chọn qua `/events/{id}/rsvp`. Người có liên kết riêng SHALL phản hồi được qua `/invites/{token}/rsvp`.

#### Scenario: Trả lời qua liên kết riêng

- **WHEN** khách bên ngoài gửi phản hồi hợp lệ qua liên kết trong email
- **THEN** người tổ chức thấy phản hồi và ghi chú của khách.

### Requirement: Đề xuất giờ khác
**Đợt:** Beta

Khách có quyền SHALL đề xuất giờ qua `/events/{id}/proposal`. Người có liên kết riêng SHALL đề xuất giờ qua `/invites/{token}/proposal`.

#### Scenario: Áp dụng giờ được đề xuất

- **WHEN** người tổ chức chọn một đề xuất đã gửi trong trình sửa sự kiện rồi lưu
- **THEN** sự kiện chuyển sang khoảng giờ được đề xuất.

# Đặc tả calendar-sharing

## Purpose

Quản lý vòng đời lịch, quyền mặc định của tổ chức và danh sách cấp quyền lịch. Liên kết khách mời và API đặt hẹn công khai thuộc phạm vi khác.

## Requirements

### Requirement: Quản lý lịch
**Đợt:** MVP

Người dùng đã xác thực SHALL tạo, cập nhật hoặc xóa lịch mình sở hữu hay quản lý qua `POST /calendars`, `PUT /calendars/{id}` và `DELETE /calendars/{id}`. Lịch chính và lịch tài nguyên SHALL được bảo vệ khỏi thao tác xóa (`403`).

#### Scenario: Bảo vệ lịch chính và lịch tài nguyên

- **WHEN** người dùng cố xóa lịch chính hoặc lịch tài nguyên qua `DELETE /calendars/{id}`
- **THEN** API từ chối với `403` (`Calendar protected`).

### Requirement: Mức quyền truy cập lịch
**Đợt:** Beta

Chủ hoặc người quản lý lịch SHALL thay được toàn bộ danh sách quyền `busy`, `details`, `edit` hoặc `manage` cho người và nhóm qua `PUT /calendars/{id}/acl` và đặt quyền mặc định của tổ chức qua `/calendars/{id}`. `effectiveRole` là mức cao nhất giữa `orgDefault` và các quyền cấp khớp người dùng hoặc nhóm.

#### Scenario: Hiển thị khi chỉ có quyền rảnh/bận

- **WHEN** thành viên có quyền `busy` yêu cầu lần diễn ra trong lịch
- **THEN** thành viên thấy các khoảng bận mà không thấy tiêu đề hoặc mô tả sự kiện.

#### Scenario: Thu hồi quyền chia sẻ

- **WHEN** người quản lý thay ACL qua `PUT /calendars/{id}/acl` để bỏ một quyền cấp và người xem không có quyền tương đương từ lượt cấp khác hoặc `orgDefault`
- **THEN** yêu cầu trực tuyến tiếp theo phản ánh `effectiveRole` đã giảm.

### Requirement: Kiểm soát thao tác ghi lịch
**Đợt:** Beta

API SHALL áp dụng quyền chia sẻ khi chỉnh sửa sự kiện, tìm kiếm và trao đổi dữ liệu lịch.

#### Scenario: Thử sửa khi chỉ có quyền đọc

- **WHEN** người dùng có quyền `details` cố sửa sự kiện
- **THEN** API từ chối ghi và sự kiện giữ nguyên.

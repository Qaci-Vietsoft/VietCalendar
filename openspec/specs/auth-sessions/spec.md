# Đặc tả auth-sessions

## Purpose

Đăng ký và đăng nhập bằng email/mật khẩu cục bộ, trao đổi danh tính F-Eco, phiên cookie và bearer, cùng thiết lập tài khoản được lưu. Quyền chia sẻ lịch và trạng thái giao diện trên thiết bị thuộc phạm vi khác.

## Requirements

### Requirement: Đăng ký và đăng nhập
**Đợt:** MVP

Hệ thống SHALL cho đăng ký và đăng nhập bằng email/mật khẩu qua `/auth/register` và `/auth/login` và cấp phiên cookie khi thành công.

#### Scenario: Đăng ký tài khoản cục bộ

- **WHEN** người dùng mới hoàn tất đăng ký
- **THEN** tài khoản có lịch cá nhân và có thể mở ứng dụng ở trạng thái đã đăng nhập.

### Requirement: Kết thúc phiên
**Đợt:** MVP

Đăng xuất qua `/auth/logout` SHALL kết thúc quyền truy cập dữ liệu tài khoản cần xác thực.

#### Scenario: Đăng xuất

- **WHEN** người dùng đăng xuất rồi gọi `/me` mà không có phiên hợp lệ
- **THEN** API từ chối yêu cầu vì chưa xác thực.

### Requirement: Thiết lập tài khoản
**Đợt:** MVP

Người dùng đã xác thực SHALL đọc và cập nhật được thiết lập lưu trữ (`timezone`, `locale`, `theme`, `showSolarTerms`, `showAuspicious`, `workingHours`, `hiddenCalendarIds`) qua `GET` và `PUT` `/me/settings`.

#### Scenario: Lưu thiết lập tài khoản

- **WHEN** người dùng cập nhật thiết lập qua `PUT /me/settings` rồi tải lại hoặc đăng nhập lại
- **THEN** `GET /me/settings` trả về múi giờ, tùy chọn lịch âm, giao diện, giờ làm việc và lịch ẩn đã cập nhật.

### Requirement: Đăng nhập một lần qua F-Eco OIDC
**Đợt:** MVP

Khi cấu hình SSO F-Eco, người dùng SHALL đăng nhập qua F-Eco OIDC bằng cách đổi token F-SDK của desktop qua `POST /auth/feco/exchange`. Máy chủ MUST xác minh token có chữ ký bằng JWKS của bên phát hành đã cấu hình hoặc xác thực token opaque qua introspection đã cấu hình, ánh xạ bên phát hành và định danh pairwise vào một người dùng duy nhất, và cấp tổ chức cá nhân biệt lập cho người đăng nhập lần đầu.

#### Scenario: Đăng nhập F-Eco lần đầu trên desktop

- **WHEN** ứng dụng desktop gửi token F-Eco hợp lệ có `sub` pairwise chưa từng gặp tới `POST /auth/feco/exchange`
- **THEN** máy chủ tạo tổ chức cá nhân biệt lập, tạo `app_user` có `feco_subject`, tạo lịch chính và trả về phiên VietCalendar.

#### Scenario: Tắt xác thực cục bộ trong chế độ F-Eco

- **WHEN** `AUTH_LOCAL_ENABLED` là `false` và client thử đăng nhập bằng mật khẩu hoặc đăng ký cục bộ
- **THEN** máy chủ từ chối với mã `403`.

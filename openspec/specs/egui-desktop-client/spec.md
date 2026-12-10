# Đặc tả egui-desktop-client

## Purpose

Ứng dụng lịch native, đăng nhập an toàn từ F-Launcher hoặc trình duyệt hệ thống, cùng truy cập lịch, chỉnh sửa và lịch sử phiên bản cục bộ khi ngoại tuyến.

## Requirements

### Requirement: Khởi chạy desktop Rust + egui, tương đương giao diện v2 và lưu thông tin xác thực
**Đợt:** MVP

Desktop SHALL chạy native bằng Rust + `egui`/`eframe` trên Windows, macOS và Linux, giữ các chế độ xem và kiểu chữ tiếng Việt của UI v2, xác thực qua F-SDK với `FECO_LAUNCH_CODE` (hoặc PKCE qua trình duyệt khi cần), chỉ lưu refresh token trong kho xác thực an toàn của hệ điều hành, dùng `FECO_APP_DATA_DIR` cho bộ nhớ đệm lịch SQLite nếu biến đã đặt và chỉ cập nhật qua F-Launcher TUF, không có trình tự cập nhật tích hợp.

#### Scenario: Khởi chạy từ F-Launcher với mã khởi chạy

- **WHEN** F-Launcher chạy VietCalendar với `FECO_LAUNCH_CODE` và `FECO_APP_DATA_DIR` đã đặt
- **THEN** ứng dụng desktop `egui` đổi mã khởi chạy qua F-SDK, lưu refresh token vào kho bảo mật của hệ điều hành, mở phiên lịch của người dùng với phông chữ tiếng Việt đã nạp và chỉ lưu tệp bộ nhớ đệm trong `FECO_APP_DATA_DIR`.

#### Scenario: Không có trình tự cập nhật tích hợp

- **WHEN** tệp thực thi desktop được build để phân phối qua F-Eco
- **THEN** tệp thực thi không có trình tự cập nhật hoặc endpoint cập nhật và không kiểm tra bản cập nhật ngoài luồng F-Launcher.

### Requirement: Chỉnh sửa ngoại tuyến và lịch sử phiên bản cục bộ trên desktop
**Đợt:** MVP

Khi dùng ứng dụng desktop native mà không có mạng, người dùng SHALL xem được khoảng lịch đã lưu đệm (có khai triển lặp cục bộ), xếp thao tác tạo/sửa/xóa sự kiện vào hàng đợi cục bộ ở `FECO_APP_DATA_DIR`, gửi lại khi có mạng với phát hiện xung đột và xem hoặc khôi phục phiên bản cục bộ trước của sự kiện.

#### Scenario: Tạo và sửa ngoại tuyến rồi kết nối lại

- **WHEN** người dùng desktop tạo hoặc sửa sự kiện khi ngoại tuyến rồi có mạng trở lại
- **THEN** bộ nhớ đệm phản ánh thay đổi ngay, ghi ảnh chụp phiên bản cục bộ và gửi thao tác trong hàng đợi tới máy chủ khi có mạng.

#### Scenario: Khôi phục phiên bản cục bộ trước đó

- **WHEN** người dùng mở lịch sử phiên bản cục bộ của sự kiện trong ứng dụng desktop và khôi phục ảnh chụp trước đó
- **THEN** các trường sự kiện trở về giá trị trong ảnh chụp đã chọn và lịch sử có thêm mục phiên bản mới.

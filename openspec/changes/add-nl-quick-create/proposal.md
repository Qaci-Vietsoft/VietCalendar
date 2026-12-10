# Thay đổi: Tạo nhanh sự kiện bằng tiếng Việt tự nhiên qua trình cắm AI

## Lý do

Đợt 1 (MVP→Beta) dự kiến tạo nhanh sự kiện bằng tiếng Việt tự nhiên, ví dụ `"Họp nhóm thứ 5 tuần sau 9h30 đến 11h phòng 302"`. Quy tắc dùng chung của VietSoft yêu cầu AI qua trình cắm (mô hình nhỏ trên máy, khóa API do người dùng cấp hoặc MCP) và cấm thực thi mã bên thứ ba.

## Phạm vi thay đổi

- Định nghĩa giao diện `NlEventParser` chỉ nhận dữ liệu và trả bản nháp JSON đã kiểm tra (`title`, `start`, `end`, `allDay`, `timezone`, `location`, `repeat`, `lunarRule`), cấm chạy mã do mô hình sinh hoặc script tùy ý.
- Thêm ba chế độ có thể chọn trong Thiết lập, mặc định tắt cho tới khi người dùng bật:
  1. **Mô hình nhỏ trên máy** (lựa chọn mặc định trên desktop, chạy cục bộ qua endpoint suy luận tương thích OpenAI hoặc runtime mô hình nhỏ kèm trong `apps/desktop`, không gửi dữ liệu lên đám mây).
  2. **Khóa API do người dùng cấp** (người dùng tự cấu hình endpoint và khóa được lưu trong kho xác thực hệ điều hành).
  3. **MCP** (kết nối máy chủ MCP do người dùng cấu hình, có prompt hoặc tài nguyên phân tích lịch có cấu trúc).
- Thêm bộ dự phòng phân tích ngày giờ tiếng Việt theo quy tắc để câu cơ bản hoạt động ngoại tuyến khi chưa có mô hình.
- Đưa vào hộp tạo nhanh trên desktop, luôn xem trước và xác nhận trước khi lưu dữ liệu AI.

## Nhóm chức năng

- **Sửa đổi:** `egui-desktop-client`

## Tác động

- `apps/desktop`: runtime mô hình hoặc kết nối endpoint cục bộ tùy chọn và kho xác thực hệ điều hành cho khóa API.
- `apps/desktop` và `crates/vietcal-core`: ô nhập ngôn ngữ tự nhiên, bộ phân tích dự phòng, biểu mẫu xem trước/xác nhận và thiết lập trình cắm AI.

## Truy vết

- App: VietCalendar.
- VS-FEAT-01, tab [VietCalendar](https://drive.google.com/uc?export=download&id=1QKm-8-n4K8o38LI1dzFAY5KYYl3Nr3Cw). Dòng 4 (Home — tạo nhanh bằng câu tiếng Việt).
- WBS, sheet «WBS & Gantt»: 7.2 (Home).
- Kiến trúc liên quan: [ADR desktop](../../../docs/adr/0002-egui-desktop-client.md).

## Không làm

Không cung cấp dịch vụ AI đám mây tích hợp, chạy mã bên thứ ba, tự lưu bản nháp hay mở rộng sang tìm giờ và tóm tắt bằng AI (dòng 24).

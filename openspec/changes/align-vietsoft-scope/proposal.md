# Thay đổi: Đăng ký lịch ngoài, nhập thời khóa biểu và mở liên kết họp

## Lý do

Người dùng VietCalendar cần đăng ký lịch từ bên ngoài, chuyển thời khóa biểu phổ thông và đại học thành sự kiện lặp, và mở liên kết họp từ chi tiết sự kiện.

## Phạm vi thay đổi

- Đặc tả đăng ký lịch chỉ đọc từ URL iCalendar, làm mới định kỳ.
- Đặc tả nhập thời khóa biểu bằng cách dán hoặc mở tệp, tạo chuỗi sự kiện hằng tuần trong giới hạn học kỳ.
- Đặc tả nhập lịch học và lịch thi ở đợt Beta từ cổng đào tạo khi có CQ1.
- Đặc tả liên kết họp trên sự kiện và thao tác «Tham gia» để mở dịch vụ họp của người dùng.

## Nhóm chức năng

- **Sửa đổi:** `calendar-events` — đăng ký lịch ngoài, nhập thời khóa biểu và liên kết họp.

## Tác động

Thay đổi này ghi nhận yêu cầu. Khi thực hiện sẽ ảnh hưởng client desktop, API Rust, PostgreSQL và hợp đồng OpenAPI. Liên kết họp mở dịch vụ bên ngoài.

## Truy vết

- App: VietCalendar.
- VS-FEAT-01, tab [VietCalendar](https://drive.google.com/uc?export=download&id=1QKm-8-n4K8o38LI1dzFAY5KYYl3Nr3Cw). Dòng 11 (Home — đăng ký URL, lịch học và lịch thi) và 20 (Teams meeting — chỉ dán liên kết).
- WBS, sheet «WBS & Gantt»: 7.2 (Home) cho nhập lịch và thời khóa biểu. WBS hiện không có mã riêng cho dán liên kết họp.
- Kiến trúc liên quan: [ADR desktop](../../../docs/adr/0002-egui-desktop-client.md).

## Không làm

Không cung cấp phòng họp hay hội nghị trực tuyến trong VietCalendar, và không đồng bộ lịch hai chiều.

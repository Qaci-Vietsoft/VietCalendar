# Thiết kế: Nguồn ngày lễ, nghỉ bù và làm bù có chữ ký số

## Định dạng và xác minh gói

- Dữ liệu: JSON chính tắc gồm `schemaVersion`, `bundleVersion` (số nguyên không giảm), `publishedAt` (RFC 3339), `validYears` (ví dụ `[2026, 2027]`) và `entries` (`date`, `kind`: `holiday` | `compensatory_off` | `makeup_workday`, `nameVi`, `nameEn`, `decreeRef`).
- Chữ ký: Ed25519 trên đúng các byte UTF-8 của dữ liệu, phát hành kèm dữ liệu (`.json` và `.sig`).
- Khóa tin cậy: ghim khóa công khai Ed25519 khi biên dịch `apps/api-rs`, hỗ trợ xoay khóa qua tập khóa nhỏ.
- Chống hạ phiên bản: từ chối gói có `bundleVersion` thấp hơn gói đã xác minh đang dùng.

## Thứ tự ưu tiên và hoạt động ngoại tuyến

1. Gói chính thức đã xác minh chữ ký cung cấp ngày lễ và ngày làm bù toàn quốc, gồm Tết 2027.
2. Bản ghi `day_adjustment` của quản trị viên tổ chức ghi đè gói chính thức trong tổ chức đó nếu trùng ngày.
3. Khi nguồn HTTPS không truy cập được hoặc chữ ký không hợp lệ, VietCalendar ghi cảnh báo và tiếp tục dùng gói đã xác minh gần nhất hoặc gói nền nhúng.

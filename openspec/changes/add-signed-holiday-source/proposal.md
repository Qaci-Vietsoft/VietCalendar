# Thay đổi: Nạp ngày lễ và ngày làm bù Việt Nam từ nguồn ký số hằng năm

## Lý do

Ngày nghỉ lễ, nghỉ bù và thứ Bảy làm bù theo quy định Việt Nam (gồm kỳ Tết nhiều ngày như Tết 2027) thay đổi theo văn bản hằng năm. Ghi cứng nhãn hoặc nhập thủ công theo tổ chức dễ sai và thiếu xác thực. Đợt 1 yêu cầu dùng gói ngày lễ hằng năm có chữ ký số.

## Phạm vi thay đổi

- Định nghĩa lược đồ gói JSON có phiên bản cho ngày lễ cố định, kỳ Tết nhiều ngày gồm Tết 2027, nghỉ bù và làm bù, với chữ ký rời Ed25519.
- Nhúng khóa công khai tin cậy và gói nền 2026–2027 đã xác minh để dùng ngoại tuyến. Máy chủ và bộ đệm desktop có thể cập nhật gói ký mới từ URL HTTPS đã cấu hình.
- Xác minh chữ ký Ed25519 và `version`/`publishedAt` không giảm trước khi kích hoạt. Từ chối dữ liệu bị sửa, hết hạn hoặc thiếu chữ ký, đồng thời giữ gói hợp lệ gần nhất.
- Hợp nhất mục đã xác minh vào `/almanac` và phép tính rảnh/bận, ngày làm việc, với ưu tiên cho `day_adjustment` theo tổ chức.

## Nhóm chức năng

- **Sửa đổi:** `lunar-holidays`

## Tác động

- `apps/api-rs`: xác minh chữ ký (`ed25519-dalek`), nạp và làm mới gói ngày lễ, hợp nhất trong `lunar.rs` và `availability.rs`.
- `crates/vietcal-core`: dữ liệu ngày lễ 2026–2027 đã xác minh để hiển thị lịch âm ở client và ngoại tuyến.
- `docs/api-contract.yaml`: API thông tin gói (`GET /holidays/status`) và nguồn điều chỉnh (`official_signed` hoặc `org_override`).

## Truy vết

- App: VietCalendar.
- VS-FEAT-01, tab [VietCalendar](https://drive.google.com/uc?export=download&id=1QKm-8-n4K8o38LI1dzFAY5KYYl3Nr3Cw). Dòng 10 (Home — Holidays).
- WBS, sheet «WBS & Gantt»: 7.2 (Home).
- Kiến trúc liên quan: [ADR desktop](../../../docs/adr/0002-egui-desktop-client.md).

## Không làm

Không thay thế quyền ghi đè của tổ chức hay bổ sung đồng bộ lịch hai chiều.

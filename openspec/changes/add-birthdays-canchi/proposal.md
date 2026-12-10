# Thay đổi: Bổ sung Can Chi, sinh nhật dương và âm lịch, quy tắc tháng thiếu và xác minh âm lịch 2026–2030

## Lý do

Đợt 1 yêu cầu lịch truyền thống Việt Nam đầy đủ: nhãn Can Chi (Thiên Can/Địa Chi), độ chính xác âm lịch UTC+7 đạt 100% trên bộ đối chiếu 2026–2030, quy tắc lặp rõ ràng cho tháng thiếu và tháng nhuận, và sinh nhật dương hoặc âm lịch tích hợp.

## Phạm vi thay đổi

- Tính Can Chi (Thiên Can + Địa Chi cho năm âm, tháng âm và ngày dân sự) tại `crates/vietcal-core/src/lunar.rs` và trả qua `/almanac`.
- Thêm chính sách `shortMonth` (`clamp_last_day` hoặc `skip`) cho lặp âm lịch. Chọn `clamp_last_day` chuyển ngày 30 sang ngày 29 trong tháng thiếu theo thông lệ sinh nhật và ngày giỗ âm lịch.
- Chạy bộ kiểm thử đối chiếu âm lịch Việt Nam UTC+7 giai đoạn 2026–2030 (ngày sóc, tháng nhuận, Tết, tiết khí và Can Chi) trong CI Rust.
- Thêm sinh nhật dương hoặc âm lịch tùy chọn (`birthday`, `birthdayCalendar: 'solar' | 'lunar'`, `birthdayLeapMonth`) vào danh bạ cá nhân và hiển thị trong lớp «Sinh nhật» chỉ đọc, có thể bật/tắt và có nhắc lịch tùy chọn.

## Nhóm chức năng

- **Sửa đổi:** `lunar-holidays`, `contacts-directory`

## Tác động

- `apps/api-rs`: `lunar.rs` (Can Chi và kiểm thử đối chiếu 2026–2030), `time.rs` (quy tắc `shortMonth`), migration thêm sinh nhật cho `contact` và lớp sinh nhật.
- `crates/vietcal-core`: Can Chi và kiểm thử tham chiếu UTC+7 2026–2030.
- `docs/api-contract.yaml`: trường Can Chi, `LunarRule.shortMonth` và trường sinh nhật.
- `apps/desktop`: Can Chi ở đầu ngày/chú thích lịch âm, sửa sinh nhật và nút bật/tắt «Sinh nhật» ở thanh bên.

## Truy vết

- App: VietCalendar.
- VS-FEAT-01, tab [VietCalendar](https://drive.google.com/uc?export=download&id=1QKm-8-n4K8o38LI1dzFAY5KYYl3Nr3Cw). Dòng 9 (Âm lịch) và 21 (Google — Birthdays).
- WBS, sheet «WBS & Gantt»: 7.3 (Âm lịch) và 7.6 (Google).
- Kiến trúc liên quan: [ADR desktop](../../../docs/adr/0002-egui-desktop-client.md).

## Không làm

Quản lý công việc (Tasks thuộc VietNotion) và nguồn ngày lễ ký số (change riêng).

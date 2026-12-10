## 1. Can Chi và đối chiếu âm lịch 2026–2030

- [ ] 1.1 Tính Can Chi cho năm, tháng và ngày trong `crates/vietcal-core/src/lunar.rs`, trả `canChiYear`, `canChiMonth`, `canChiDay` qua `/almanac`.
- [ ] 1.2 Thêm dữ liệu đối chiếu âm lịch Việt Nam UTC+7 2026–2030 cố định cho mọi đầu tháng, tháng nhuận, Tết và Can Chi, kiểm bằng `cargo test`.

## 2. Quy tắc lặp trong tháng âm thiếu

- [ ] 2.1 Thêm `shortMonth` tùy chọn (`clamp_last_day` | `skip`, mặc định `skip` để tương thích ngược, mặc định `clamp_last_day` cho sinh nhật) vào `LunarRule` trong `docs/api-contract.yaml` và `apps/api-rs/src/time.rs`.
- [ ] 2.2 Kiểm thử ngày 30 âm trong tháng 29 ngày cho cả `clamp_last_day` và `skip`.

## 3. Sinh nhật dương và âm lịch

- [ ] 3.1 Thêm migration cho `birthday_month`, `birthday_day`, `birthday_year` (tùy chọn), `birthday_calendar` (`solar`/`lunar`) và `birthday_leap_month` trong `contact`.
- [ ] 3.2 Hiển thị lớp «Sinh nhật» có thể bật/tắt trong `/occurrences`, thêm trường sinh nhật trên desktop và nhãn Can Chi ở chế độ xem lịch.

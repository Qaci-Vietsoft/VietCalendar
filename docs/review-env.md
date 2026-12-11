# Môi trường Review VietCalendar

Môi trường review gộp toàn bộ PR đang mở vào nhánh cục bộ `review`, chạy stack Docker riêng (`vietcal-review`, cổng `3300`) và mở ứng dụng desktop bản release trỏ vào server review (dữ liệu tách biệt với stack dev/E2E).

## Khởi chạy nhanh (một terminal)

```bash
cd /path/to/VietCalendar && ./scripts/review-env.sh build && ./scripts/review-env.sh up
```

*(Nếu server review đã chạy sẵn và chỉ cần mở lại ứng dụng desktop, thay bước cuối bằng `./scripts/review-env.sh open`.)*

## Thông tin kết nối & tài khoản demo

- **API server:** `http://127.0.0.1:3300`
- **Mailpit (xem email thử nghiệm):** `http://127.0.0.1:18025`
- **Tài khoản demo** (mật khẩu chung: `VietCalendarDemo`):
  - `admin@vietcalendar.local` (Quản trị)
  - `linh@vietcalendar.local` (Linh)
  - `minh@vietcalendar.local` (Minh)

## Các lệnh khác

- `./scripts/review-env.sh status` — xem trạng thái container và thông tin đăng nhập.
- `./scripts/review-env.sh down` — dừng stack `vietcal-review` (giữ dữ liệu, không ảnh hưởng stack Docker khác).
- `./scripts/review-env.sh reset` — dừng `vietcal-review` và xóa sạch volume dữ liệu + cache desktop review.
- Thứ tự gộp PR mặc định được cấu hình trong `scripts/review-prs.txt`. `git rerere` được bật tự động để tái sử dụng cách giải xung đột.

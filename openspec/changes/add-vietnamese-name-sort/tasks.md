## 1. Thứ tự tiếng Việt và sắp theo tên gọi (`apps/api-rs`)

- [ ] 1.1 Tách tên gọi và tạo khóa sắp xếp tiếng Việt trong `apps/api-rs` (xử lý `A/Ă/Â`, `D/Đ`, `E/Ê`, `O/Ô/Ơ`, `U/Ư` và thứ tự thanh điệu), áp dụng cho `GET /contacts` và `GET /directory/people`.
- [ ] 1.2 Thêm tìm kiếm không phân biệt dấu cho truy vấn liên hệ và danh bạ.
- [ ] 1.3 Kiểm thử Rust thứ tự tên Việt, ví dụ `Trần Văn An` trước `Nguyễn Minh Bình`, `Lê Quốc Dũng` trước `Phạm Thành Đạt`, `Vũ An` trước `Vũ Ân`.

## 2. Thứ tự nhất quán trên desktop (`crates/vietcal-core`, `apps/desktop`)

- [ ] 2.1 Thêm hàm dùng chung `compareVietnameseName` trong `crates/vietcal-core` và dùng trong danh bạ và tìm người trên desktop.
- [ ] 2.2 Kiểm thử Rust thứ tự nhất quán giữa API và desktop.

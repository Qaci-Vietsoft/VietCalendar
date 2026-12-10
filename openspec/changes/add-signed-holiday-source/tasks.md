## 1. Lược đồ gói ký số và dữ liệu 2026–2027

- [ ] 1.1 Định nghĩa lược đồ gói ngày lễ ký số và tạo gói nền 2026–2027 đã xác minh (gồm nghỉ Tết 2027 và ngày bù) bằng công cụ ký Ed25519.
- [ ] 1.2 Thêm `GET /holidays/status` và thông tin nguồn vào `docs/api-contract.yaml`, cập nhật client Rust khi cần.

## 2. Xác minh và tích hợp khi chạy (`apps/api-rs`)

- [ ] 2.1 Kiểm tra chữ ký Ed25519 và phiên bản không giảm cho gói nhúng và gói tải qua HTTPS.
- [ ] 2.2 Hợp nhất mục từ gói đã xác minh đang dùng vào `/almanac` và xử lý ngày làm việc trong `availability.rs`, giữ ưu tiên `day_adjustment` của tổ chức.
- [ ] 2.3 Thêm test Rust cho chữ ký hợp lệ, từ chối nội dung bị sửa, từ chối phiên bản cũ và tính ngày nghỉ/làm bù Tết 2027.

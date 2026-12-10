## 1. Lược đồ dữ liệu và hợp đồng OpenAPI

- [ ] 1.1 Thêm migration `approval_status` vào `attendee` (mặc định `trusted` cho bản ghi cũ) và bảng `trusted_sender(user_id, sender_email)`.
- [ ] 1.2 Thêm `GET /invitations/pending`, `POST /invitations/{id}/approve` và `POST /invitations/{id}/reject` vào `docs/api-contract.yaml` và cập nhật client Rust khi cần.

## 2. Phân loại và lọc theo độ tin cậy phía máy chủ (`apps/api-rs`)

- [ ] 2.1 Phân loại bản ghi khách mới trong `invitations.rs` là `trusted` (cùng tổ chức, trong `contact` hoặc trong `trusted_sender`) hoặc `pending` (người gửi chưa biết).
- [ ] 2.2 Bỏ lời mời `pending` và `rejected` khỏi truy vấn lần diễn ra, tập rảnh/bận và lịch nhắc.
- [ ] 2.3 Cài đặt API duyệt/từ chối (có lưu `trustSender` tùy chọn) và unit test, test tích hợp Rust.

## 3. Giao diện duyệt trên desktop (`apps/desktop`)

- [ ] 3.1 Hiển thị thông báo và bảng lời mời chờ để người dùng duyệt, từ chối hoặc tin cậy người gửi trước khi sự kiện hiện trên lịch.

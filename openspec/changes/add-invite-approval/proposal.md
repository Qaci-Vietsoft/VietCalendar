# Thay đổi: Giữ lời mời từ người lạ để người nhận duyệt

## Lý do

Spam lịch xảy ra khi lời mời không mong muốn từ người lạ tự hiện trên lịch hoặc chặn giờ rảnh. Đợt 1 yêu cầu giữ các lời mời đó trong hàng đợi đến khi người nhận duyệt hoặc tin cậy người gửi.

## Phạm vi thay đổi

- Phân loại theo độ tin cậy: người cùng tổ chức, trong danh bạ cá nhân hoặc từng được duyệt tự xuất hiện trên lịch. Người chưa biết được đánh dấu `approval_status = 'pending'`.
- Bỏ lời mời `pending` và `rejected` khỏi lưới lịch, giờ rảnh/bận và nhắc lịch cho đến khi được duyệt.
- Thêm `GET /invitations/pending`, `POST /invitations/{id}/approve` và `POST /invitations/{id}/reject`. Cờ tùy chọn «Luôn tin cậy người gửi này» (`trustSender`) thêm người gửi vào danh sách tin cậy của người nhận.
- Thêm thông báo và ngăn duyệt lời mời chờ xử lý trong `apps/desktop`.

## Nhóm chức năng

- **Sửa đổi:** `invitations-rsvp`

## Tác động

- `apps/api-rs`: migration thêm `attendee.approval_status` (`trusted`/`pending`/`approved`/`rejected`) và bảng `trusted_sender`, bộ lọc trong `events.rs`, `availability.rs`, `alarms.rs`, và route mới trong `invitations.rs`.
- `docs/api-contract.yaml`: danh sách lời mời chờ và API duyệt/từ chối.
- `apps/desktop`: chỉ báo lời mời chờ và bảng duyệt.

## Truy vết

- App: VietCalendar.
- VS-FEAT-01, tab [VietCalendar](https://drive.google.com/uc?export=download&id=1QKm-8-n4K8o38LI1dzFAY5KYYl3Nr3Cw). Dòng 15 (Lời mời — lời mời từ người lạ).
- WBS, sheet «WBS & Gantt»: 7.4 (Lời mời).
- Kiến trúc liên quan: [ADR desktop](../../../docs/adr/0002-egui-desktop-client.md).

## Không làm

Không triển khai cầu nối VietMail hay bộ lọc spam cho email.

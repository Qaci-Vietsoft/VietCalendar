## ADDED Requirements

### Requirement: Giữ lời mời của người lạ để duyệt
**Đợt:** MVP

Khi lời mời đến từ người gửi ngoài tổ chức, danh bạ cá nhân và danh sách tin cậy của người nhận, máy chủ SHALL lưu lời mời với `approval_status = 'pending'` và MUST bỏ lời mời khỏi các lần diễn ra, khoảng rảnh/bận và nhắc lịch cho đến khi người nhận duyệt qua `POST /invitations/{id}/approve`.

#### Scenario: Cách ly lời mời từ người gửi chưa biết

- **WHEN** người bên ngoài không có trong tổ chức, danh bạ và danh sách tin cậy của người nhận gửi lời mời
- **THEN** lời mời xuất hiện trong `GET /invitations/pending` và không xuất hiện trong `/occurrences`, `/availability` hay nhắc lịch.

#### Scenario: Người nhận duyệt và tin cậy người gửi

- **WHEN** người nhận gọi `POST /invitations/{id}/approve` với `trustSender: true`
- **THEN** sự kiện xuất hiện trên lịch người nhận và lời mời sau đó từ người gửi này tự động được tin cậy.

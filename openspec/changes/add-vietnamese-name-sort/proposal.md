# Thay đổi: Sắp danh bạ cá nhân và tổ chức theo tên gọi tiếng Việt

## Lý do

`GET /contacts` và `GET /directory/people` hiện sắp theo UTF-8 với `ORDER BY name`, gom theo họ (ví dụ các tên «Nguyễn ...») và sai thứ tự chữ tiếng Việt như `Đ` với `D` hoặc `Â` với `A`. Đợt 1 yêu cầu sắp tên tiếng Việt nhất quán ở danh bạ cá nhân và tổ chức.

## Phạm vi thay đổi

- Tạo khóa sắp xếp ổn định theo tên gọi ở cuối, rồi họ và tên đệm, theo thứ tự chữ cái và dấu tiếng Việt.
- Sắp theo tên gọi nhất quán trong `GET /contacts`, `GET /directory/people` và danh sách liên hệ/chọn khách trên desktop.
- Cho tìm kiếm không phân biệt dấu để từ khóa như `"An"` hoặc `"Nguyen"` khớp các tên như `"Nguyễn Văn Ân"` và `"Nguyễn Văn An"`.

## Nhóm chức năng

- **Sửa đổi:** `contacts-directory`

## Tác động

- `apps/api-rs`: sắp thứ tự tên tiếng Việt và tìm không phân biệt dấu trong truy vấn liên hệ và danh bạ ở `routes.rs`.
- `crates/vietcal-core` và `apps/desktop`: dùng chung thứ tự tiếng Việt của `(givenName, fullName)`.

## Truy vết

- App: VietCalendar.
- VS-FEAT-01, tab [VietCalendar](https://drive.google.com/uc?export=download&id=1QKm-8-n4K8o38LI1dzFAY5KYYl3Nr3Cw). Dòng 22 (People / Contacts).
- WBS, sheet «WBS & Gantt»: 7.7 (People / Contacts).
- Kiến trúc liên quan: [ADR desktop](../../../docs/adr/0002-egui-desktop-client.md).

## Không làm

Không đổi trường dữ liệu liên hệ hoặc phân quyền danh bạ.

# Đặc tả contacts-directory

## Purpose

Danh bạ riêng của người dùng và tra cứu người, nhóm, phòng ban trong tổ chức. Gửi lời mời họp và cấp quyền chia sẻ lịch thuộc phạm vi khác.

## Requirements

### Requirement: Danh bạ cá nhân
**Đợt:** MVP

Người dùng SHALL quản lý được danh bạ riêng qua `/contacts` và `/contacts/{id}`, lọc theo chuỗi con không phân biệt hoa thường và có phân biệt dấu tiếng Việt.

#### Scenario: Đọc danh bạ bằng tài khoản khác

- **WHEN** một tài khoản khác mở danh sách liên hệ của mình
- **THEN** danh sách không có liên hệ riêng của tài khoản đầu tiên.

### Requirement: Chọn người nhận từ danh bạ
**Đợt:** MVP

Chọn khách SHALL hỗ trợ danh bạ cá nhân và người, nhóm, phòng ban trong tổ chức qua `/directory/people`, `/directory/groups` và `/directory/departments`, khớp chuỗi con không phân biệt hoa thường và có phân biệt dấu tiếng Việt.

#### Scenario: Chọn người nhận trùng

- **WHEN** người dùng chọn một nhóm và chọn riêng một thành viên của nhóm
- **THEN** nhóm được khai triển thành các thành viên hiện tại và địa chỉ trùng chỉ được mời một lần.

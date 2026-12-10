# Đặc tả feco-packaging

## Purpose

Manifest desktop và script đóng gói chuẩn bị VietCalendar để phân phối qua F-Launcher.

## Requirements

### Requirement: Manifest F-Eco và đóng gói PoC
**Đợt:** MVP

VietCalendar SHALL duy trì manifest desktop `f-app.toml` có mục Windows và macOS, quyền `profile` và `email` bắt buộc, quyền `locale` tùy chọn và mô tả cho người dùng. Script đóng gói SHALL chuẩn bị tệp thực thi desktop, giấy phép và biểu tượng, rồi gọi các lệnh kiểm tra và đóng gói F-Eco thích hợp khi có `f-dev`.

#### Scenario: Đóng gói cho nền tảng desktop được hỗ trợ

- **WHEN** script chuẩn bị bản Windows hoặc macOS và có `f-dev`
- **THEN** script chuẩn bị tệp thực thi desktop, giấy phép và biểu tượng, kiểm tra manifest và gọi `f-dev pack`.

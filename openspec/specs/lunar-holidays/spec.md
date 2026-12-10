# Đặc tả lunar-holidays

## Purpose

Đổi ngày âm Việt Nam, lặp theo lịch âm, tùy chọn lịch âm, hiển thị ngày lễ và điều chỉnh ngày làm việc bù. Vòng đời sự kiện nói chung và gợi ý giờ họp ngoài việc phân loại ngày thuộc phạm vi khác.

## Requirements

### Requirement: Chế độ hiển thị lịch âm
**Đợt:** MVP

Chế độ xem lịch SHALL hỗ trợ `key` (mùng 1 và rằm, mặc định), `all` và `off`, lưu theo thiết bị (`localStorage`). Nút mặt trăng ở đầu lịch và phím `L` chuyển `off` hoặc `key` sang `all`, và `all` sang `key`. Thiết bị cảm ứng hiển thị chú thích lịch âm đầy đủ khi chạm số ngày.

#### Scenario: Chuyển mức hiển thị ngày âm

- **WHEN** người dùng kích hoạt nút mặt trăng hoặc nhấn `L` ngoài ô nhập văn bản
- **THEN** `off` hoặc `key` chuyển sang `all`, `all` chuyển sang `key` và chế độ được lưu trên thiết bị.

### Requirement: Lặp theo lịch âm và đổi ngày
**Đợt:** MVP

Sự kiện âm lịch SHALL hỗ trợ lặp theo tháng và năm với lựa chọn tháng thường hoặc nhuận, và dữ liệu âm lịch từ `/almanac` SHALL phủ các ngày dân sự từ `1900-01-01` đến `2099-12-31` và phân biệt tháng nhuận.

#### Scenario: Khai triển chuỗi âm lịch

- **WHEN** quy tắc lặp chọn ngày 30 âm lịch trong tháng thiếu
- **THEN** tháng đó được bỏ qua.

#### Scenario: Hiển thị ngày Tết

- **WHEN** lịch hiển thị ngày 10 tháng 2 năm 2024 với ngày âm đã bật
- **THEN** ngày âm là 01/01.

### Requirement: Tùy chọn lịch âm
**Đợt:** MVP

Lịch SHALL hiển thị tiết khí và thông tin ngày, giờ tốt theo các thiết lập riêng.

#### Scenario: Thay đổi một tùy chọn lịch âm

- **WHEN** người dùng đổi thiết lập tiết khí
- **THEN** hiển thị ngày và giờ tốt vẫn theo thiết lập riêng của chúng.

### Requirement: Ngày lễ và điều chỉnh ngày làm việc
**Đợt:** MVP

Các chế độ xem lịch SHALL hiển thị ngày lễ dương, âm của Việt Nam và điều chỉnh ngày làm việc đã hợp nhất từ `/almanac` (từ `1900-01-01` đến `2099-12-31`). Quản trị viên SHALL quản lý điều chỉnh qua `/adjustments` và `/adjustments/{id}` (người thường nhận `403`). Ngày lễ Việt Nam SHALL mặc định là `dayOff` trong `/suggestions` trừ khi có điều chỉnh ghi đè.

#### Scenario: Ghi ngày nghỉ bù hoặc làm bù

- **WHEN** quản trị viên ghi `nghỉ bù` hoặc `làm bù` qua `/adjustments`
- **THEN** `/almanac` phản ánh điều chỉnh trên lịch và `/suggestions` tính đến điều chỉnh đó (nếu không có điều chỉnh thì coi ngày lễ Việt Nam là `dayOff`).

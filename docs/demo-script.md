# Kịch bản demo VietCalendar

Khởi động API bằng Docker Compose và mở ứng dụng desktop theo [README](../README.md#chạy-cục-bộ). Đăng nhập `admin@vietcalendar.local` với mật khẩu `VietCalendarDemo`. Mở [Mailpit](http://localhost:8025) để xem thư demo.

1. Mở lịch **Tuần**, rồi chuyển sang **Tháng**. Đi tới ngày 6/2/2027 để xem nhãn **Tết Nguyên đán** và ngày 1 tháng Giêng âm lịch.
2. Trong lịch **Tuần**, kéo từ 14:00 đến 15:00 trong một ngày còn trống. Nhập tiêu đề và nhấn **Enter**. Mở sự kiện, chỉnh giờ, lưu và hoàn tác bằng **Ctrl/Cmd+Z**.
3. Mở trình soạn sự kiện, thêm Linh làm khách mời và chọn một phòng họp. Lưu sự kiện rồi kiểm tra email và tệp `.ics` trong Mailpit.
4. Đăng xuất và đăng nhập `linh@vietcalendar.local`. Mở sự kiện đã được mời, trả lời **Có thể** hoặc đề xuất một giờ khác.
5. Mở **Tìm người** để đối chiếu lịch đồng nghiệp. Mở trình soạn sự kiện để xem **Tìm giờ chung**.
6. Khi đang ở một tuần đã tải, ngắt kết nối với API. Sửa thử một sự kiện của mình, kết nối lại và kiểm tra bản sửa đã đồng bộ.
7. Nhấn **?** để mở phím tắt, tour hoặc hướng dẫn sử dụng.

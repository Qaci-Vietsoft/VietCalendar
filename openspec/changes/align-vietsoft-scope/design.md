## Bối cảnh

VietCalendar đã nhập được tệp iCalendar cục bộ và hỗ trợ lặp hằng tuần. Khi đăng ký nguồn lịch, bên phát hành kiểm soát nội dung. Khi nhập thời khóa biểu, người dùng sở hữu và có thể sửa các sự kiện tạo ra.

## Mục tiêu và giới hạn

- Hiển thị lịch do bên ngoài phát hành, làm mới định kỳ và báo rõ trạng thái làm mới.
- Cho sinh viên và giáo viên xem trước lớp học trước khi nhập học kỳ.
- Mở liên kết họp từ chi tiết sự kiện bằng trình xử lý URL của hệ thống. Cuộc họp diễn ra trong ứng dụng của nhà cung cấp.

## Quyết định

- Lưu nguồn đăng ký riêng với lịch có thể ghi. Công bố ảnh chụp sau mỗi lần làm mới thành công và dùng lại định danh sự kiện từ nguồn để cập nhật hoặc xóa nhất quán.
- Chuyển dòng thời khóa biểu hợp lệ được dán hoặc mở từ tệp sang chuỗi lặp hằng tuần theo múi giờ lịch đích. Giới hạn chuỗi theo học kỳ và dùng lại quyền ghi sự kiện cùng xử lý lặp hiện có.
- Chỉ lấy lịch học và lịch thi khi cổng đào tạo của trường truy cập được qua CQ1. Dùng lại bản xem trước và xử lý kỳ thi có ngày riêng thành từng sự kiện.
- Lưu URL họp cùng chi tiết sự kiện để người có quyền xem chi tiết mở được. Chấp nhận HTTP và HTTPS. Nhận diện nhà cung cấp có thể dùng để trình bày giao diện mà không hạn chế thao tác tham gia.

## Rủi ro và đánh đổi

- Nguồn lịch gián đoạn có thể khiến dữ liệu hiển thị bị cũ. Giữ ảnh chụp thành công gần nhất và báo trạng thái làm mới.
- Định dạng thời khóa biểu khác nhau giữa các trường. Chọn định dạng ban đầu khi thực hiện, ghi rõ cột bắt buộc và dùng bản xem trước để báo ngày giờ sai.

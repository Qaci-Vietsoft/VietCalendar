# Kịch bản demo VietCalendar (10 phút)

Kịch bản này dùng dữ liệu demo của Docker Compose. Chạy stack trước khi bắt đầu, theo [README](../README.md#chạy-nhanh-bằng-docker).

## Chuẩn bị

- Ba cửa sổ:
  1. Cửa sổ thường, đăng nhập `admin@vietcalendar.local`. Đây là người tổ chức.
  2. Cửa sổ ẩn danh, đăng nhập `linh@vietcalendar.local` sau khi đến phần mời. Đây là đồng nghiệp nhận lời mời.
  3. Cửa sổ ẩn danh thứ hai, không đăng nhập, để mở trang đặt lịch công khai.
- Tab [Mailpit](http://localhost:8025) để xem email. Không có email thật được gửi đi.
- Mật khẩu chung là `VietCalendarDemo`. Minh (`minh@vietcalendar.local`) có múi giờ New York, dùng khi cần so giờ.
- Đặt trình duyệt ở chế độ sáng và chọn cỡ cửa sổ 1440 px để thấy đủ thanh bên.

## Thời lượng

| Phút      | Phần                              | Tài khoản              |
| --------- | --------------------------------- | ---------------------- |
| 0:00–1:00 | Mở đầu: giao diện lịch            | admin                  |
| 1:00–2:30 | Lịch âm và ngày lễ                | admin                  |
| 2:30–3:30 | Tạo nhanh và menu “+ Tạo”         | admin                  |
| 3:30–4:30 | Popover, sửa, xóa, hoàn tác       | admin                  |
| 4:30–5:00 | Phím tắt và tìm kiếm              | admin                  |
| 5:00–6:30 | Mời, phản hồi, đề xuất giờ (Mailpit) | admin, linh, Mailpit |
| 6:30–7:30 | Tìm giờ chung                     | admin                  |
| 7:30–8:15 | Đặt phòng và thiết bị             | admin                  |
| 8:15–9:00 | Lịch hẹn công khai                | ẩn danh, Mailpit       |
| 9:00–9:30 | Việc cần làm và thông báo         | admin                  |
| 9:30–10:00| PWA và chế độ ngoại tuyến         | admin                  |

## 1. Mở đầu (0:00–1:00)

**Tài khoản:** admin.

**Làm gì:**
- Đăng nhập. Chọn **Tuần** trên thanh chuyển chế độ xem.
- Chỉ vào thanh bên: nút **+ Tạo**, lịch nhỏ tháng, mục **Lịch của tôi** và **Lịch khác**.
- Chỉ vào tiêu đề: “Tháng 10–11 âm · Bính Ngọ”. Đây là khoảng âm lịch của tuần đang xem.

**Nên nói:** VietCalendar là lịch cho người Việt. Âm lịch hiện ngay trong lưới, không cần bật thêm.

## 2. Lịch âm và ngày lễ (1:00–2:30)

**Làm gì:**
- Chuyển sang **Tháng**. Tháng 12/2026 có **23/12** với “Ngày rằm” và “Cúng rằm”, tức 15 âm. Đây là hai sự kiện lặp theo âm lịch trong dữ liệu demo.
- Bấm **4/12**. Thanh bên hiện “26 tháng 10 âm lịch · Năm Bính Ngọ”.
- Đi tới **tháng 2/2027**. Ngày **6/2** có nhãn “Tết Nguyên đán”, ngày 1 âm tháng 1 năm 2027. Quay lại **tháng 1/2027** để thấy “Tết Dương lịch” ở ngày 1/1.
- Mở **+ Tạo > Sự kiện**, mở mục **Lặp lại**. Chỉ cho người xem hai lựa chọn **Hằng tháng âm lịch (rằm, mùng 1…)** và **Hằng năm âm lịch (giỗ, sinh nhật…)**. Chọn **Hằng năm âm lịch** để thấy trường ngày âm và tháng nhuận. Không cần lưu. Bấm **Hủy**.
- Mở **Cài đặt**: có tùy chọn tiết khí và ngày, giờ hoàng đạo. Bật hoặc tắt để thấy nhãn đổi theo.

**Nên nói:** Ngày lễ và nghỉ bù lấy từ dữ liệu Việt Nam có sẵn. Quản trị có thể ghi nghỉ bù hoặc làm bù, và số ngày làm việc gợi ý sẽ đổi theo.

## 3. Tạo nhanh và menu “+ Tạo” (2:30–3:30)

**Làm gì:**
- Trong chế độ **Tuần**, kéo chuột trên lưới từ 14:00 đến 15:00 ngày thứ Năm.
- Popover **Tạo nhanh** hiện ra với giờ đã điền. Gõ “Gặp đối tác” rồi nhấn **Enter**.
- Bấm **+ Tạo** và chỉ cho người xem các loại: **Sự kiện**, **Việc cần làm**, **Lịch hẹn**, **Vắng mặt**, **Giờ tập trung**.
- Trong popover Tạo nhanh, bấm **Thêm tùy chọn**. Tiêu đề và giờ được giữ nguyên trong trình soạn thảo đầy đủ.

**Nên nói:** Tạo nhanh chỉ mất hai thao tác. Trình soạn thảo đầy đủ chỉ mở khi cần thêm khách hoặc phòng.

## 4. Popover, sửa, xóa và hoàn tác (3:30–4:30)

**Làm gì:**
- Bấm vào sự kiện “Gặp đối tác” vừa tạo. Popover hiện chi tiết, các nút trả lời, **Sửa sự kiện** và **Xóa**.
- Bấm **Xóa**. Sự kiện biến mất ngay và hiện thông báo **Hoàn tác**.
- Nhấn `z` hoặc bấm **Hoàn tác**. Sự kiện trở lại đúng vị trí.

**Nên nói:** Xóa không gửi yêu cầu ngay. Trong sáu giây, bấm hoàn tác là khôi phục được, kể cả khách đã được mời.

## 5. Phím tắt và tìm kiếm (4:30–5:00)

**Làm gì:**
- Nhấn `?` để mở **Bảng phím tắt**. Chỉ cho người xem `t` về hôm nay, `n` và `p` để chuyển kỳ, `d` `w` `m` `y` `a` để đổi chế độ xem.
- Nhấn `/` để mở **Tìm kiếm**. Gõ `hop` không dấu. Kết quả có “Họp giao ban” và “Họp đánh giá tuần”.

**Nên nói:** Tìm kiếm không cần gõ dấu. Mặc định tìm trong khoảng đang xem.

## 6. Mời, phản hồi và đề xuất giờ (5:00–6:30)

**Tài khoản:** admin ở cửa sổ thường, linh ở cửa sổ ẩn danh, Mailpit ở tab riêng.

**Làm gì:**
1. Admin tạo sự kiện “Chốt kế hoạch Q1” vào một buổi chiều của tuần sau. Thêm khách là **Linh**, rồi bấm **Lưu**.
2. Mở Mailpit. Thư có tiêu đề “Chốt kế hoạch Q1” và file ICS đính kèm. Vì Linh là thành viên của tổ chức, lời mời vào lịch của Linh ngay, không cần bước xác nhận.
3. Chuyển sang cửa sổ của Linh. Sự kiện đã có trong lịch. Mở popover, chọn **Có thể**, ghi lời nhắn “Tôi có việc đến 15h”.
4. Trong popover, bấm **Đề xuất giờ khác**, chọn giờ muộn hơn 1 tiếng, rồi bấm **Gửi đề xuất**.
5. Quay lại admin. Mở sự kiện, xem mục **Phản hồi của khách**: có câu trả lời “Có thể” và đề xuất giờ của Linh. Bấm **Dùng giờ này**, rồi **Lưu** để cập nhật cho mọi khách.

**Nên nói:** Người ngoài tổ chức nhận lời mời qua link trong email. Tài khoản mới đăng ký cũng chỉ nhận lời mời sau khi bấm link trong thư. Nếu còn thời gian, có thể cho khán giả thấy link này.

## 7. Tìm giờ chung (6:30–7:30)

**Tài khoản:** admin.

**Làm gì:**
- Mở sự kiện mới, rồi bấm **Tìm giờ chung** trong trình soạn thảo.
- Thêm **Linh** và **Minh**. Chọn thời lượng 60 phút và ngày trong tuần tới.
- Chỉ cho người xem lưới bận rảnh của từng người. Minh hiển thị theo giờ New York.
- Chọn một giờ trong **Giờ gợi ý cho mọi người**.

**Nên nói:** Gợi ý chỉ nằm trong giờ làm việc đã cài của từng người, và tôn trọng múi giờ của họ.

## 8. Đặt phòng và thiết bị (7:30–8:15)

**Tài khoản:** admin.

**Làm gì:**
- Trong trình soạn thảo, bấm **Đặt phòng, thiết bị**.
- Lọc theo tầng hoặc sức chứa, chọn **Phòng Sen**.
- Chọn một khung giờ mà phòng đã có người đặt (xem lịch Phòng Sen trong cột bên trái). Hệ thống báo “Đã có người đặt … trong giờ này.”
- Chọn khung giờ trống, rồi lưu. Phòng được gắn vào sự kiện cùng với khách.

**Nên nói:** Phòng và thiết bị được đặt cùng lời mời. Hai người cùng đặt một phòng trong cùng giờ thì chỉ một người thành công.

## 9. Lịch hẹn công khai (8:15–9:00)

**Tài khoản:** admin ở cửa sổ thường, không đăng nhập ở cửa sổ ẩn danh thứ hai.

**Làm gì:**
1. Admin mở **Lịch hẹn**, chọn **Tư vấn 30 phút**. Cho người xem lịch làm việc theo từng thứ và thời lượng.
2. Ở cửa sổ ẩn danh, mở [http://localhost:3000/book/tu-van](http://localhost:3000/book/tu-van). Không cần đăng nhập.
3. Chọn một ngày thứ Hai đến thứ Sáu, chọn giờ, rồi điền họ tên và email. Bấm **Xác nhận đặt lịch**.
4. Trang hiện **Đã đặt lịch** và nói đường dẫn đổi hoặc hủy đã được gửi đến email.
5. Mở Mailpit, mở thư đó, bấm **Đổi hoặc hủy lịch hẹn**. Có thể đổi giờ hoặc hủy.
6. Quay lại admin: lịch hẹn đã nằm trong lịch của admin.

**Nên nói:** Khách đặt lịch không cần tài khoản. Hai người đặt cùng một giờ thì chỉ một người được nhận.

## 10. Việc cần làm và thông báo (9:00–9:30)

**Tài khoản:** admin.

**Làm gì:**
- Nhấn `v` để mở **Việc cần làm**. Thêm một việc, đặt nhắc việc, đánh dấu hoàn thành. Tải lại trang để thấy việc vẫn còn.
- Nhấn `b` để mở **Thông báo**. Chỉ cho người xem các thông báo đã đến.

**Nên nói:** Nhắc việc đến lúc trong ứng dụng và qua email. Thông báo trình duyệt chỉ hiện khi ứng dụng đang mở.

## 11. PWA và chế độ ngoại tuyến (9:30–10:00)

**Tài khoản:** admin.

**Làm gì:**
- Nếu trình duyệt hiện nút **Cài VietCalendar lên máy**, bấm để cài. Nếu không, mở menu trình duyệt và chọn “Cài ứng dụng”.
- Mở **DevTools > Network**, chọn **Offline**, tải lại trang. Lịch vẫn hiển thị các khoảng đã xem, kèm dòng “Đang ngoại tuyến · dữ liệu lưu lúc …”.
- Chỉ ra rằng không tạo, sửa hoặc xóa được khi ngoại tuyến. Bỏ chọn **Offline**.

**Nên nói:** Ngoại tuyến chỉ đọc. Dữ liệu cá nhân được xóa khi đăng xuất hoặc đổi tài khoản. Chưa thử cài trên điện thoại thật.

## Kết thúc

Nhắc các giới hạn của bản demo:

- Chỉ chạy local: chưa có HTTPS và giới hạn tần suất. Mật khẩu demo công khai.
- Chưa có đồng bộ Google hoặc Outlook, chưa có link họp trực tuyến, chưa có ứng dụng native.
- Chi tiết trong mục “Giới hạn và việc còn lại” của README.

Để làm lại từ đầu với dữ liệu demo gốc: `docker compose down -v`, rồi chạy lại lệnh khởi động.

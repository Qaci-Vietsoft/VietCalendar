# Nhập, xuất .ics

Mục đích: đưa lịch ra thành tệp .ics để mở ở ứng dụng khác, hoặc đưa tệp .ics từ ứng dụng khác vào lịch.

**Xuất lịch**

1. Bấm **Cài đặt** (bánh răng), rồi chọn **Nhập / xuất .ics**.
2. Chọn lịch trong mục **Xuất từ lịch**.
3. Bấm **Xuất lịch**, rồi bấm **Tải tệp .ics**.

**Nhập lịch**

1. Bấm **Cài đặt** (bánh răng), rồi chọn **Nhập / xuất .ics**.
2. Bấm **Chọn tệp .ics** và chọn tệp trên máy.
3. Chọn lịch đích trong mục **Nhập vào lịch**.
4. Bấm **Nhập lịch**. Kết quả hiện dạng: đã thêm bao nhiêu sự kiện và bỏ qua bao nhiêu sự kiện trùng.

Sự kiện đã có sẵn (trùng mã) được bỏ qua. Khách mời không được nhập.

| Thông báo lỗi                        | Cách làm                                      |
| ------------------------------------ | --------------------------------------------- |
| Không phải tệp iCalendar (.ics)      | Chọn đúng tệp có đuôi .ics.                   |
| Có quy tắc lặp lại không được hỗ trợ | Nhập phần còn lại, rồi chỉnh tay quy tắc lặp. |
| Cấu trúc tệp bị hỏng                 | Xuất lại tệp từ ứng dụng gốc.                 |

> Mẹo: muốn đưa lịch sang ứng dụng khác, xuất tệp .ics rồi nhập ở đó. Làm ngược lại cũng được.

**Đăng ký lịch qua đường dẫn .ics (chỉ đọc)**

1. Bấm **Cài đặt**, rồi chọn **Đăng ký lịch (.ics)**.
2. Nhập tên lịch và dán đường dẫn feed `http://` hoặc `https://` trả về nội dung `.ics`.
3. Bấm **Đăng ký lịch**. Lịch xuất hiện riêng ở chế độ chỉ đọc và tự làm mới định kỳ; nếu lần làm mới lỗi, dữ liệu cũ vẫn được giữ nguyên kèm thông báo trạng thái.
4. Có thể bấm **Làm mới** để đồng bộ ngay hoặc **Hủy** để gỡ lịch đăng ký.

**Nhập thời khóa biểu (dán hoặc chọn tệp CSV/TSV)**

1. Bấm **Cài đặt**, rồi chọn **Nhập thời khóa biểu**.
2. Chọn lịch đích có quyền ghi, sau đó dán bảng thời khóa biểu hoặc bấm **Chọn tệp TKB (.csv/.tsv)** (các cột: `Môn học, Thứ, Bắt đầu, Kết thúc, Từ ngày, Đến ngày, Phòng`).
3. Kiểm tra bảng xem trước: các dòng thiếu dữ liệu hoặc có giờ kết thúc trước giờ bắt đầu sẽ được báo lỗi và bỏ qua.
4. Bấm **Nhập ... buổi học** để tạo các sự kiện lặp hằng tuần giới hạn trong khoảng học kỳ.

Tiếp theo: [Phím tắt](/help/phim-tat)

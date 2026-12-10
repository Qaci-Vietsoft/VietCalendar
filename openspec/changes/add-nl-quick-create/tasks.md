## 1. Lược đồ, bộ phân tích theo quy tắc và giao diện trình cắm

- [ ] 1.1 Định nghĩa lược đồ JSON `NlEventDraft` chặt chẽ và bộ phân tích ngày giờ tiếng Việt theo quy tắc (ngày tương đối, thứ tiếng Việt, `XhYY`, gợi ý âm lịch như `mùng 1`, `rằm`) trong `crates/vietcal-core`.
- [ ] 1.2 Cài đặt giao diện chung (`local_model`, `user_api_key`, `mcp`, `rule_only`) chỉ nhận dữ liệu JSON, không thực thi mã.

## 2. Kết nối mô hình cục bộ và giao diện Tạo nhanh trên desktop

- [ ] 2.1 Thêm thiết lập desktop, lưu khóa API do người dùng cấp trong kho hệ điều hành hoặc cấu hình endpoint mô hình cục bộ trong `apps/desktop`.
- [ ] 2.2 Thêm nhập ngôn ngữ tự nhiên và luồng xem trước rồi xác nhận trong `apps/desktop`.
- [ ] 2.3 Thêm unit test cho phân tích câu tiếng Việt, từ chối đầu ra sai và chuyển sang phân tích theo quy tắc.

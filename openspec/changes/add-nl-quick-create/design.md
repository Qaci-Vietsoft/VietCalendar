# Thiết kế: Trình cắm tạo nhanh bằng tiếng Việt tự nhiên

## Giới hạn AI dùng chung

- **Dịch vụ AI:** VietCalendar không kèm khóa API nhà cung cấp và chỉ gửi văn bản người dùng tới dịch vụ AI từ xa khi người dùng chủ động cấu hình khóa API hoặc máy chủ MCP riêng.
- **Đầu ra của trình cắm:** Phân tích đầu ra dưới dạng JSON theo lược đồ tĩnh `NlEventDraft` và xác minh trước khi điền biểu mẫu `QuickCreate`. Cấm eval, chạy script và nạp mã trình cắm động.
- **Xác nhận của người dùng:** Luôn điền kết quả đã phân tích vào bản xem trước để người dùng xem lại và xác nhận trước khi gọi `POST /events`.

## Thứ tự chọn bộ xử lý

1. Dùng bộ xử lý chọn trong Thiết lập: `local_model` (mô hình nhỏ trên máy), `user_api_key`, `mcp` hoặc `rule_only` (bộ phân tích tiếng Việt theo quy tắc).
2. Nếu mô hình được chọn không khả dụng hoặc quá thời gian chờ (>3 giây), chuyển sang bộ phân tích ngày giờ tiếng Việt theo quy tắc và thông báo cho người dùng.

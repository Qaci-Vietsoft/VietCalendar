# Truy vết từ kịch bản OpenSpec đến kiểm thử

Dấu `OpenSpec Scenario` trong mã kiểm thử ghi tên kịch bản. Bảng ghi phần đã được test hiện có kiểm tra. «Một phần» chỉ rõ phần còn thiếu. «Chưa có» nghĩa là chưa tìm thấy test tự động tương ứng.

| Nhóm chức năng | Kịch bản | Bằng chứng |
|---|---|---|
| [auth-sessions](../openspec/specs/auth-sessions/spec.md) | Đăng ký tài khoản cục bộ | [contract.mjs](../e2e/contract.mjs#L89). Một phần: đăng ký và lấy lịch. Chưa xác nhận mở giao diện sau đăng ký. |
| [auth-sessions](../openspec/specs/auth-sessions/spec.md) | Đăng xuất | [contract.mjs](../e2e/contract.mjs#L323). Một phần: logout và yêu cầu ẩn danh. Chưa gọi lại `/me` bằng cookie vừa bị hủy. |
| [auth-sessions](../openspec/specs/auth-sessions/spec.md) | Lưu thiết lập tài khoản | [contract.mjs](../e2e/contract.mjs#L104). Một phần: hợp đồng GET/PUT. Chưa đổi giá trị và đọc lại sau đăng nhập. |
| [auth-sessions](../openspec/specs/auth-sessions/spec.md) | Đăng nhập F-Eco lần đầu trên desktop | [desktop_exchange_and_account_linking](../apps/api-rs/src/sso_tests.rs#L46). Lệch đặc tả: test xác nhận phiên, lịch chính và phạm vi tổ chức. Migration 009 chuyển định danh sang bảng `feco_identity`, thay cho `app_user.feco_subject` còn được nêu trong đặc tả. |
| [auth-sessions](../openspec/specs/auth-sessions/spec.md) | Tắt xác thực cục bộ trong chế độ F-Eco | [sso_tests.rs](../apps/api-rs/src/sso_tests.rs#L283). Một phần: luồng đăng ký bị từ chối. Chưa kiểm tra đăng nhập mật khẩu riêng. |
| [availability](../openspec/specs/availability/spec.md) | Tìm giờ họp qua các múi giờ | Chưa có. |
| [availability](../openspec/specs/availability/spec.md) | Áp dụng điều chỉnh ngày làm việc | Chưa có. |
| [availability](../openspec/specs/availability/spec.md) | So sánh quyền xem chi tiết, rảnh/bận và không có quyền | [tim_nguoi_overlay_details_and_busy](../apps/desktop/tests/ui_tests.rs#L390). Một phần: lớp chi tiết và bận. Chưa kiểm tra quyền `none` và loại lịch tài nguyên. |
| [availability](../openspec/specs/availability/spec.md) | Chuyển chế độ xem hoặc ngoại tuyến | Chưa có. |
| [booking-pages](../openspec/specs/booking-pages/spec.md) | Đọc lịch hẹn đã công bố | [check-mail.py](../apps/api-rs/scripts/check-mail.py#L61). Một phần: đọc khung giờ công khai, chưa đọc thông tin lịch hẹn. |
| [booking-pages](../openspec/specs/booking-pages/spec.md) | Áp dụng khoảng đệm và giới hạn ngày | Chưa có. |
| [booking-pages](../openspec/specs/booking-pages/spec.md) | Hai khách cùng đặt | [check-mail.py](../apps/api-rs/scripts/check-mail.py#L61). Một phần: đặt một lượt và link riêng. Chưa thử hai lượt cạnh tranh. |
| [booking-pages](../openspec/specs/booking-pages/spec.md) | Khung giờ thay thế không khả dụng | Chưa có. |
| [booking-pages](../openspec/specs/booking-pages/spec.md) | Chủ lịch sửa hoặc hủy sự kiện liên kết hay xóa lịch | [check-review.py](../apps/api-rs/scripts/check-review.py#L251). Một phần: đồng bộ giờ, xóa sự kiện/lịch và thư hủy. Chưa xác nhận khách nhận email đổi giờ. |
| [booking-pages](../openspec/specs/booking-pages/spec.md) | Hủy khi chủ lịch mất quyền hoặc lịch hẹn bị tắt | [check-review.py](../apps/api-rs/scripts/check-review.py#L246). Một phần: từ chối đặt mới/đổi giờ khi mất quyền. Chưa kiểm tra hủy ở trạng thái này hoặc khi lịch hẹn bị tắt. |
| [calendar-events](../openspec/specs/calendar-events/spec.md) | Điều hướng lịch | [view_switching_via_dropdown_and_shortcuts](../apps/desktop/tests/ui_tests.rs#L17). Một phần: chuyển chế độ. Chưa kiểm tra ngày tương ứng và giữ thiết lập ẩn/hiện. |
| [calendar-events](../openspec/specs/calendar-events/spec.md) | Mở ngày từ chế độ năm | Chưa có. |
| [calendar-events](../openspec/specs/calendar-events/spec.md) | Lưu sự kiện cả ngày | [contract.mjs](../e2e/contract.mjs#L206). Một phần: ghi và đọc lại ngày dân sự. Chưa kiểm tra hiển thị ngày kết thúc loại trừ. |
| [calendar-events](../openspec/specs/calendar-events/spec.md) | Khai triển chuỗi có giờ qua lần đổi giờ mùa hè | [spring_gap_preserves_count](../crates/vietcal-core/src/fixtures.rs#L51). Một phần: giờ bắt đầu khi qua DST. Chưa xác nhận thời lượng. |
| [calendar-events](../openspec/specs/calendar-events/spec.md) | Tính thời gian vắng mặt là bận | Chưa có. |
| [calendar-events](../openspec/specs/calendar-events/spec.md) | Đổi giờ một lần ngoại lệ | [check-review.py](../apps/api-rs/scripts/check-review.py#L194). Một phần: định danh lần lặp trong thư và chỉnh sửa một lần. Chưa chuyển từ ngoài phạm vi truy vấn vào trong. |
| [calendar-events](../openspec/specs/calendar-events/spec.md) | Tách chuỗi lặp | [check-review.py](../apps/api-rs/scripts/check-review.py#L194). Một phần: xóa từ một lần và giữ các lần trước. Chưa kiểm tra tách chuỗi bằng chỉnh sửa và giữ ngoại lệ. |
| [calendar-events](../openspec/specs/calendar-events/spec.md) | Tìm bằng tiếng Việt không dấu | [check-review.py](../apps/api-rs/scripts/check-review.py#L173). Một phần: tìm không dấu ở tiêu đề, mô tả, địa điểm. Chưa thử lịch chỉ có quyền `busy`. |
| [calendar-events](../openspec/specs/calendar-events/spec.md) | Xuất rồi nhập sự kiện được hỗ trợ | [ics_export_and_import_round_trip](../apps/desktop/tests/ui_tests.rs#L467). Một phần: xuất và nhập .ics từ UI. Chưa xác minh tất cả thuộc tính và nhập lại UID. |
| [calendar-sharing](../openspec/specs/calendar-sharing/spec.md) | Bảo vệ lịch chính và lịch tài nguyên | [contract.mjs](../e2e/contract.mjs#L109). Có: từ chối xóa lịch chính và lịch tài nguyên trong các script Compose (xem thêm `check-review.py`). |
| [calendar-sharing](../openspec/specs/calendar-sharing/spec.md) | Hiển thị khi chỉ có quyền rảnh/bận | [contract.mjs](../e2e/contract.mjs#L276). Có: người xem quyền `busy` chỉ thấy giờ bận và không truy cập được chi tiết. |
| [calendar-sharing](../openspec/specs/calendar-sharing/spec.md) | Thu hồi quyền chia sẻ | Chưa có. |
| [calendar-sharing](../openspec/specs/calendar-sharing/spec.md) | Thử sửa khi chỉ có quyền đọc | [contract.mjs](../e2e/contract.mjs#L263). Một phần: kiểm mã 403. Chưa đọc lại sự kiện để xác nhận dữ liệu giữ nguyên. |
| [contacts-directory](../openspec/specs/contacts-directory/spec.md) | Đọc danh bạ bằng tài khoản khác | Chưa có. |
| [contacts-directory](../openspec/specs/contacts-directory/spec.md) | Chọn người nhận trùng | Chưa có. |
| [egui-desktop-client](../openspec/specs/egui-desktop-client/spec.md) | Khởi chạy từ F-Launcher với mã khởi chạy | [feco_exchange_and_keychain_store_work_against_mock_server](../apps/desktop/tests/client_tests.rs#L231). Một phần: đổi mã với máy chủ giả và kho token trong bộ nhớ. Chưa kiểm F-Launcher thực, kho hệ điều hành, phông hoặc đường dẫn bộ đệm. |
| [egui-desktop-client](../openspec/specs/egui-desktop-client/spec.md) | Không có trình tự cập nhật tích hợp | Chưa có. |
| [egui-desktop-client](../openspec/specs/egui-desktop-client/spec.md) | Tạo và sửa ngoại tuyến rồi kết nối lại | [offline_queue_replay_and_409_conflict_resolution](../apps/desktop/tests/client_tests.rs#L429). Một phần: chỉnh sửa ngoại tuyến và gửi lại, bao gồm xung đột. Chưa kiểm toàn bộ quá trình tạo mới/ảnh chụp. |
| [egui-desktop-client](../openspec/specs/egui-desktop-client/spec.md) | Khôi phục phiên bản cục bộ trước đó | [history_viewer_and_restore_reverts_event_title](../apps/desktop/tests/ui_tests.rs#L533). Một phần: khôi phục tiêu đề từ UI. Chưa kiểm ghi thêm phiên bản sau khôi phục. |
| [feco-packaging](../openspec/specs/feco-packaging/spec.md) | Đóng gói cho nền tảng desktop được hỗ trợ | Chưa có. |
| [invitations-rsvp](../openspec/specs/invitations-rsvp/spec.md) | Gửi và thay đổi lời mời | [check-mail.py](../apps/api-rs/scripts/check-mail.py#L44). Có: thư mời/cập nhật/hủy qua Mailpit kèm iCalendar. |
| [invitations-rsvp](../openspec/specs/invitations-rsvp/spec.md) | Từ chối thay danh sách khách cho một lần diễn ra | Chưa có. |
| [invitations-rsvp](../openspec/specs/invitations-rsvp/spec.md) | Thành viên đáng tin cậy và tài khoản tự đăng ký | [check-review.py](../apps/api-rs/scripts/check-review.py#L154). Có: thành viên tin cậy mở ngay, tài khoản tự đăng ký nhận 404 đến khi dùng đúng email và link. |
| [invitations-rsvp](../openspec/specs/invitations-rsvp/spec.md) | Tài khoản đăng nhập khác dùng liên kết riêng | [check-review.py](../apps/api-rs/scripts/check-review.py#L165). Có: gửi RSVP qua link mà không được truy cập sự kiện trong app. |
| [invitations-rsvp](../openspec/specs/invitations-rsvp/spec.md) | Trả lời qua liên kết riêng | [check-mail.py](../apps/api-rs/scripts/check-mail.py#L50). Có: phản hồi qua link và người tổ chức thấy phản hồi/ghi chú. |
| [invitations-rsvp](../openspec/specs/invitations-rsvp/spec.md) | Áp dụng giờ được đề xuất | [rsvp_propose_time_organizer_view_and_invitation_list](../apps/desktop/tests/ui_tests.rs#L344). Một phần: gửi đề xuất. Chưa kiểm tra người tổ chức áp dụng đề xuất. |
| [lunar-holidays](../openspec/specs/lunar-holidays/spec.md) | Chuyển mức hiển thị ngày âm | [lunar_label_toggle_via_button_and_l_shortcut](../apps/desktop/tests/ui_tests.rs#L77). Lệch đặc tả: test xác nhận chuyển giữa «mùng 1 và rằm» và ẩn. Chưa có test xác nhận chuyển `off`/`key` → `all` và lưu theo thiết bị. |
| [lunar-holidays](../openspec/specs/lunar-holidays/spec.md) | Khai triển chuỗi âm lịch | Chưa có. |
| [lunar-holidays](../openspec/specs/lunar-holidays/spec.md) | Hiển thị ngày Tết | [vietnamese_calendar](../crates/vietcal-core/src/fixtures.rs#L13). Một phần: đối chiếu ngày âm bằng fixture và ngày Tết 2024 trong bộ lịch âm. Chưa thử trực tiếp giao diện. |
| [lunar-holidays](../openspec/specs/lunar-holidays/spec.md) | Thay đổi một tùy chọn lịch âm | Chưa có. |
| [lunar-holidays](../openspec/specs/lunar-holidays/spec.md) | Ghi ngày nghỉ bù hoặc làm bù | [contract.mjs](../e2e/contract.mjs#L287). Một phần: CRUD ngày điều chỉnh. Chưa kiểm tra tác động lên lịch và gợi ý giờ. |
| [resources-rooms](../openspec/specs/resources-rooms/spec.md) | Thu hẹp danh sách tài nguyên | Chưa có. |
| [resources-rooms](../openspec/specs/resources-rooms/spec.md) | Đặt trùng và đặt liền kề | [room_picker_shows_conflict_when_overlapping](../apps/desktop/tests/ui_tests.rs#L424). Một phần: UI báo xung đột. Chưa thử hai truy vấn ghi trùng hoặc hai lượt liền kề. |
| [resources-rooms](../openspec/specs/resources-rooms/spec.md) | Từ chối chuỗi đặt tài nguyên quá dài | Chưa có. |
| [resources-rooms](../openspec/specs/resources-rooms/spec.md) | Chỉnh sửa lần lặp thất bại | Chưa có. |
| [resources-rooms](../openspec/specs/resources-rooms/spec.md) | Quyền riêng tư trên lịch tài nguyên | Chưa có. |
| [tasks-notifications](../openspec/specs/tasks-notifications/spec.md) | Gửi nhắc lịch đến hạn | [check-mail.py](../apps/api-rs/scripts/check-mail.py#L76). Một phần: email và thông báo trong app. Chưa kiểm tra đánh dấu đã đọc. |
| [tasks-notifications](../openspec/specs/tasks-notifications/spec.md) | Vô hiệu email nhắc đang chờ khi sự kiện đổi | Chưa có. |

## Các thay đổi đang mở

Các kịch bản dưới đây chưa có kiểm thử tự động khớp đầy đủ. Một số luồng hiện có kiểm thử nền, nhưng chưa xác nhận hành vi của đề xuất.

| Change | Kịch bản chưa có kiểm thử đầy đủ |
|---|---|
| [add-birthdays-canchi](../openspec/changes/add-birthdays-canchi/proposal.md) | Sinh nhật âm lịch xuất hiện trên lịch<br>Lấy Can Chi theo ngày<br>Ngày 30 âm với clamp_last_day trong tháng 29 ngày |
| [add-device-notifications](../openspec/changes/add-device-notifications/proposal.md) | Nhắc lịch đến hạn phát thông báo hệ điều hành khi ngoại tuyến<br>Giới hạn thử lại khi SMTP lỗi |
| [add-invite-approval](../openspec/changes/add-invite-approval/proposal.md) | Cách ly lời mời từ người gửi chưa biết<br>Người nhận duyệt và tin cậy người gửi |
| [add-nl-quick-create](../openspec/changes/add-nl-quick-create/proposal.md) | Phân tích câu tiếng Việt bằng bộ xử lý cục bộ và xác nhận<br>Từ chối đầu ra không hợp lệ hoặc không an toàn |
| [add-signed-holiday-source](../openspec/changes/add-signed-holiday-source/proposal.md) | Từ chối gói ngày lễ bị sửa<br>Hiển thị ngày nghỉ và ngày làm bù Tết 2027 |
| [add-vietmail-bridge](../openspec/changes/add-vietmail-bridge/proposal.md) | Nhập sự kiện Outlook lặp với TZID Windows<br>Thêm lời mời từ VietMail và gửi RSVP |
| [add-vietnamese-name-sort](../openspec/changes/add-vietnamese-name-sort/proposal.md) | Sắp theo tên gọi và dấu tiếng Việt<br>Tìm danh bạ không phân biệt dấu |
| [align-vietsoft-scope](../openspec/changes/align-vietsoft-scope/proposal.md) | Đăng ký và làm mới<br>Giữ ảnh chụp trước đó<br>Nhập thời khóa biểu học kỳ<br>Sửa thời khóa biểu không hợp lệ<br>Nhập lịch học và lịch thi qua CQ1<br>Không truy cập được CQ1<br>Mở liên kết họp<br>Gỡ liên kết họp |

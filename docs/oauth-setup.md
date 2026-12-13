# Cài đặt đăng nhập Google và Microsoft (cho chủ sản phẩm)

VietCalendar cần hai "đăng ký ứng dụng" để người dùng bấm **Đăng nhập bằng Google / Microsoft**. Chỉ làm một lần. Không cần secret trong repo; chỉ cần hai mã ứng dụng (client ID).

## A. Google (Google Cloud)

1. Vào <https://console.cloud.google.com> và tạo project mới, ví dụ `VietCalendar`.
2. **APIs & Services → Library**, tìm **Google Calendar API**, bấm **Enable**.
3. **APIs & Services → OAuth consent screen**: chọn **External**, điền tên ứng dụng `VietCalendar`, email hỗ trợ, email liên hệ.
4. Ở bước **Scopes**, thêm `.../auth/calendar` (hoặc `calendar.events` và `calendar.readonly`), cùng `openid` và `email`.
5. Giữ trạng thái **Testing** và thêm **Test users** (các email Gmail sẽ thử). Tối đa 100 người; mã đăng nhập hết hạn sau 7 ngày với app ở Testing.
6. **APIs & Services → Credentials → Create credentials → OAuth client ID**, **Application type: Desktop app**, đặt tên rồi **Create**.
7. Sao chép **Client ID** (dạng `xxxx.apps.googleusercontent.com`). Nếu Google cho một client secret, có thể bỏ qua; Desktop app không coi nó là bí mật.

## B. Microsoft (Entra)

1. Vào <https://entra.microsoft.com> → **Identity → Applications → App registrations → New registration**.
2. Tên `VietCalendar`. **Supported account types**: chọn *Accounts in any organizational directory and personal Microsoft accounts*.
3. **Redirect URI**: chọn nền tảng **Public client/native (mobile & desktop)** và nhập `http://localhost`. Bấm **Register**.
4. **Authentication**: bật **Allow public client flows** = **Yes**. Không tạo client secret.
5. **API permissions → Add a permission → Microsoft Graph → Delegated permissions**: thêm `Calendars.ReadWrite`, `offline_access`, `openid`, `email`. Không cần admin consent cho tài khoản cá nhân; tổ chức có thể yêu cầu quản trị đồng ý.
6. Ở **Overview**, sao chép **Application (client) ID**.

## C. Đặt vào ứng dụng

1. Đặt hai biến môi trường khi build hoặc chạy:
   - `VIETCAL_GOOGLE_CLIENT_ID` = Client ID của Google
   - `VIETCAL_MS_CLIENT_ID` = Application (client) ID của Microsoft
2. Với bản chạy thử, đặt trong shell: `export VIETCAL_GOOGLE_CLIENT_ID=... VIETCAL_MS_CLIENT_ID=...` rồi mở ứng dụng. Với bản phát hành, đặt trong cấu hình build của CI (secret của CI, không commit vào repo).
3. Nếu thiếu biến, nút đăng nhập của nhà cung cấp đó sẽ ẩn; "Khác" (liên kết .ics) vẫn dùng được.

Ghi chú: để người ngoài danh sách Test users dùng được Google, cần gửi app đi **xác minh** (Publish app) vì scope lịch là nhạy cảm; việc này làm sau.

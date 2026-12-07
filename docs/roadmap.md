# Lộ trình MVP công khai — VietCalendar (Bản nháp)

**Mục tiêu (theo định nghĩa ngày 07/12/2026):**
> "MVP là app mà mọi người dùng được luôn (public app), là bản TỐI THIỂU mà người dùng dùng được."

Nghĩa là phiên bản **nhỏ nhất** để người lạ trên internet có thể tự đăng ký, sử dụng an toàn hằng ngày, tuân thủ pháp luật cơ bản tại Việt Nam, mà không làm lộ dữ liệu của nhau hay sập dịch vụ.

## 1. Hiện trạng (Baseline)

VietCalendar hiện là bản **PoC chạy local** (Docker Compose trên `localhost:3000`, Rust Axum API + React/Vite PWA + PostgreSQL 17 + Mailpit), đã được đặc tả trong `openspec/` (**12 capabilities, 36 requirements**):

- **Đã có (mạnh):** Lịch âm & lặp theo âm lịch, ngày lễ Việt Nam + nghỉ bù/làm bù, 5 chế độ xem + thao tác nhanh/kéo thả/hoàn tác/phím tắt (UI v2), lời mời RSVP + đề xuất giờ, tìm giờ chung & tìm người, phòng/thiết bị chống trùng lịch, trang đặt lịch hẹn công khai, việc cần làm + nhắc việc, nhập/xuất `.ics`, PWA xem offline chỉ đọc, tài liệu hướng dẫn tiếng Việt.
- **Chặn đưa ra internet ngay hôm nay:**
  - Mọi tài khoản tự đăng ký đều vào chung **1 tổ chức demo duy nhất** với `org_default = 'busy'` và danh bạ chung `/directory/people` → người lạ thấy tên, email và lịch bận của nhau.
  - Chưa có email thật (chỉ dùng Mailpit, SMTP chưa có TLS/Auth và retry vô hạn).
  - Các mục bảo mật đã hoãn trong `docs/review/api-rs.md`: **S3** (chưa giới hạn tần suất/chống spam), **S4** (tự seed tài khoản `admin@vietcalendar.local` với mật khẩu công khai trừ khi đặt `SEED_DEMO=0`), **S5** (chặn HTTPS `Origin` trả 403 và cookie thiếu `Secure`), **S16** (refactor kiểu dữ liệu & test tích hợp).
  - Chưa có xác thực email, quên mật khẩu, xóa tài khoản, chính sách pháp lý (Nghị định 13/2023), hạ tầng triển khai, sao lưu và giám sát.

---

## 2. Tiêu chí phân loại

| Mức | Ý nghĩa (áp dụng nghiêm ngặt) |
| --- | --- |
| **`MVP-must`** | Bắt buộc trước khi mở công khai: thiếu nó thì người lạ **không thể dùng hằng ngày**, hoặc đưa lên mạng sẽ **mất an toàn / vi phạm pháp luật**. |
| **`MVP-should`** | Rất nên làm ngay sau khi mở bản đầu (đợt 2): giúp người dùng gắn bó lâu dài và chuyển từ Google Calendar sang mượt hơn, nhưng không chặn ngày ra mắt đầu tiên. |
| **`Post-MVP`** | Mở rộng sau khi đã có người dùng thật và phản hồi thực tế. |

**Quy ước công sức (Effort):** `S` (1–3 ngày), `M` (1–2 tuần), `L` (3+ tuần).

---

## 3. Kiểm kê các hạng mục cần có

### (a) Khoảng cách sản phẩm so với Google Calendar (dùng hằng ngày)

*(Các mục P0 và 5 lỗi P1 của UI v2 đã được xử lý ở các PR trước; bên dưới là phần còn tồn đọng từ `docs/gap-google-calendar.md`, `README.md` và `qa/`.)*

| Mục | Mô tả ngắn | Vì sao cần cho MVP công khai | Công sức | Phụ thuộc | Kết luận |
| --- | --- | --- | --- | --- | --- |
| Tìm kiếm toàn thời gian | Tìm sự kiện trên toàn bộ lịch (có phân trang) thay vì mặc định chỉ trong khoảng đang xem | Người dùng tìm cuộc họp tháng trước/tháng sau sẽ tưởng mất dữ liệu nếu chỉ tìm trong tuần hiện tại | S | Không | `MVP-should` |
| Trường link họp trực tuyến (URL) | Thêm trường riêng cho link họp (Meet/Zoom/Teams) hiển thị nút "Tham gia" 1 bấm trên popover | Hầu hết lịch họp hằng ngày đều có link online; chưa cần tích hợp API tạo link tự động ngay | S | Không | `MVP-should` |
| Tích hợp tạo link Meet / Zoom / Teams tự động | Nút tự sinh phòng họp Google Meet, Zoom, Microsoft Teams qua OAuth | Tiện cho dân văn phòng nhưng phức tạp (duyệt app bên thứ 3) | L | OAuth Google/MS | `Post-MVP` |
| Cài đặt phân mục (tabs/sidebar) | Tách modal cài đặt dài thành từng mục: Chung, Lịch âm & ngày lễ, Giờ làm việc, Tài khoản, Bảo mật (P1) | Dễ tìm mục bảo mật/tài khoản khi có thêm đổi mật khẩu, xóa tài khoản, đồng bộ | S | Không | `MVP-should` |
| Bottom sheet tạo nhanh trên điện thoại | Dùng bottom sheet gọn cho `+` trên mobile thay vì modal toàn màn hình (P1) | Thao tác 1 tay trên điện thoại nhanh hơn rõ rệt | S | Không | `MVP-should` |
| Chọn phòng chung trong bộ chọn khách | Gộp tìm phòng/thiết bị vào cùng ô chọn khách mời có biểu tượng phòng (P1) | Giảm 1 modal thừa; chỉ quan trọng khi dùng theo tổ chức | S | Multi-org | `Post-MVP` |
| Toggle "Gửi lời mời" & trạng thái từng khách | Công tắc gửi/không gửi mail khi lưu và icon trạng thái RSVP ngay danh sách khách (P1) | Tránh gửi nhầm mail rác khi chỉnh sửa nháp | S | Email thật | `MVP-should` |
| Đồng bộ danh sách "Tìm người" qua máy chủ | Lưu danh sách đồng nghiệp đang ghim lên DB thay vì `localStorage` từng máy | Hiện đổi máy là mất danh sách lịch đang theo dõi | S | Multi-org | `Post-MVP` |
| Nhập sự kiện bằng kéo thả / đính kèm tệp | Đính kèm file PDF/ảnh vào sự kiện | Cần object storage (S3/R2), quét virus và hạn mức dung lượng | M | Storage S3/R2 | `Post-MVP` |

### (b) Tài khoản và định danh

| Mục | Mô tả ngắn | Vì sao cần cho MVP công khai | Công sức | Phụ thuộc | Kết luận |
| --- | --- | --- | --- | --- | --- |
| Cô lập tài khoản cá nhân (tách khỏi org demo) | Người dùng tự đăng ký là tài khoản cá nhân độc lập (`org_default = none`), không thấy danh bạ hay lịch bận của người lạ | **Chặn tuyệt đối:** hiện tại mọi người đăng ký đều thấy tên, email và lịch bận của nhau | M | Migration DB | **`MVP-must`** |
| Xác thực email khi đăng ký | Gửi link xác thực có hạn dùng trước khi kích hoạt đầy đủ (gửi lời mời, đặt lịch) | Chặn tài khoản rác, bảo vệ uy tín tên miền gửi mail và chống chiếm email người khác | M | Email thật | **`MVP-must`** |
| Quên và đặt lại mật khẩu | Luồng quên mật khẩu gửi token 1 lần có hạn dùng (ví dụ 30 phút) qua email, hủy các phiên cũ | Người dùng quên mật khẩu sẽ mất tài khoản vĩnh viễn nếu không có luồng này | S | Email thật | **`MVP-must`** |
| Đổi mật khẩu & quản lý phiên | Đổi mật khẩu trong Cài đặt, nút "Đăng xuất khỏi mọi thiết bị" và dọn dẹp phiên hết hạn định kỳ | Cơ bản về an toàn tài khoản khi dùng trên máy lạ | S | Không | **`MVP-must`** |
| Tự xóa tài khoản & dữ liệu | Xóa vĩnh viễn tài khoản, lịch, sự kiện, liên hệ, phiên (có xác nhận mật khẩu và gửi hủy lịch cho khách) | Bắt buộc theo Nghị định 13/2023 và tiêu chuẩn sản phẩm công khai | M | Email thật | **`MVP-must`** |
| Đăng nhập Google (OAuth 2.0) | Đăng ký/đăng nhập 1 bấm bằng tài khoản Google | Giảm ma sát đăng ký trên di động rất mạnh; nên làm cùng đợt duyệt Google OAuth | M | Domain + HTTPS + Privacy Policy | `MVP-should` |
| Đăng nhập Microsoft | Đăng nhập bằng tài khoản Microsoft 365 / Outlook | Hữu ích cho doanh nghiệp dùng M365, chưa cấp thiết ngày đầu | M | Domain + HTTPS | `Post-MVP` |
| Đa tổ chức (Multi-org / Workspace) | Cho phép tạo tổ chức riêng, mời thành viên, phân quyền admin, danh bạ và phòng họp cô lập theo org | Giữ lại sức mạnh doanh nghiệp của PoC mà không trộn lẫn dữ liệu giữa các công ty | L | Cô lập tài khoản cá nhân | `Post-MVP` |

### (c) Liên thông lịch (Interop)

| Mục | Mô tả ngắn | Vì sao cần cho MVP công khai | Công sức | Phụ thuộc | Kết luận |
| --- | --- | --- | --- | --- | --- |
| Xuất feed `.ics` (ICS Publish) | Sinh URL bí mật (có thể tạo lại) chỉ đọc cho từng lịch để nhúng vào Apple Calendar, Google Calendar, Outlook | Cách nhanh nhất để người dùng xem lịch âm/cá nhân trên ứng dụng lịch có sẵn mà không cần duyệt OAuth | S | Domain + HTTPS | `MVP-should` |
| Đăng ký lịch ngoài qua URL `.ics` (ICS Subscribe) | Cho phép dán URL `.ics` bên ngoài và đồng bộ định kỳ (polling theo ETag/Last-Modified, chống SSRF) | Người dùng mang lịch công ty/trường học vào xem chung với lịch âm | M | Bảo vệ chống SSRF | `MVP-should` |
| Đồng bộ 2 chiều Google Calendar | Kết nối Google Calendar API (OAuth + push channel/incremental sync), đồng bộ sự kiện 2 chiều | Tính năng chuyển đổi lớn nhất cho người Việt đang dùng Google Calendar; cần app công khai trước để Google duyệt scope | L | Domain + Privacy Policy + Google OAuth verification | `MVP-should` |
| Đồng bộ 2 chiều Outlook / Microsoft 365 | Kết nối Microsoft Graph Calendar API 2 chiều | Phục vụ nhóm doanh nghiệp dùng Outlook | L | Azure App registration | `Post-MVP` |
| Máy chủ CalDAV | Hỗ trợ giao thức CalDAV (RFC 4791) để đồng bộ gốc với Apple Calendar, Thunderbird, DAVx5 | Tốt cho người dùng Apple/open-source nhưng độ phức tạp triển khai và bảo trì rất cao | L | Auth token riêng | `Post-MVP` |

### (d) Nền tảng mở rộng (Platform)

| Mục | Mô tả ngắn | Vì sao cần cho MVP công khai | Công sức | Phụ thuộc | Kết luận |
| --- | --- | --- | --- | --- | --- |
| Public REST API + Personal Access Token (PAT) | Cho phép người dùng tạo API token có phạm vi (read/write) và thời hạn, dùng trên nền `docs/api-contract.yaml` sẵn có | Mở cửa cho lập trình viên, script cá nhân, n8n/Zapier; không chặn người dùng phổ thông | M | Rate limit S3 | `Post-MVP` |
| MCP Server cho trợ lý AI | Cung cấp MCP server (kết nối Claude, ChatGPT, Cursor) đọc lịch rảnh/bận, lịch âm và tạo sự kiện qua PAT | Điểm khác biệt rất hấp dẫn với nhóm người dùng công nghệ; làm nhanh sau khi có PAT | M | Public REST API + PAT | `Post-MVP` |
| Webhooks | Gửi HTTP callback có chữ ký HMAC khi tạo/sửa/xóa sự kiện hoặc có người đặt lịch hẹn | Dành cho tích hợp tự động hóa doanh nghiệp | M | Public REST API | `Post-MVP` |

### (e) Thông báo (Notifications)

| Mục | Mô tả ngắn | Vì sao cần cho MVP công khai | Công sức | Phụ thuộc | Kết luận |
| --- | --- | --- | --- | --- | --- |
| Email giao dịch thật | Hỗ trợ SMTP TLS + Auth hoặc HTTP API (Resend/Postmark/SES), cấu hình SPF/DKIM/DMARC, giới hạn số lần retry outbox và xử lý bounce | **Chặn tuyệt đối:** xác thực email, quên mật khẩu, lời mời và đặt lịch đều không hoạt động nếu chỉ có Mailpit | M | Tên miền + Nhà cung cấp email | **`MVP-must`** |
| Thông báo đẩy trình duyệt (Web Push / VAPID) | Gửi push notification qua Service Worker khi đóng tab/khóa màn hình (hỗ trợ Android Chrome & iOS Safari PWA 16.4+) | Người dùng lịch cần được nhắc họp ngay cả khi không mở trình duyệt | M | HTTPS + PWA đã kiểm thử | `MVP-should` |
| Nhắc lịch qua Zalo OA / ZNS hoặc SMS | Gửi tin nhắn nhắc sự kiện/lịch hẹn qua Zalo ZNS hoặc SMS | Tỷ lệ đọc rất cao tại Việt Nam, nhưng cần pháp nhân đăng ký Zalo OA/Brandname và có chi phí theo tin nhắn | M | Pháp nhân VN + Thanh toán | `Post-MVP` |

### (f) Vận hành & Hạ tầng (Operations)

| Mục | Mô tả ngắn | Vì sao cần cho MVP công khai | Công sức | Phụ thuộc | Kết luận |
| --- | --- | --- | --- | --- | --- |
| Sửa S5: HTTPS, `Origin` theo `PUBLIC_URL`, cookie `Secure` & security headers | Kiểm tra `Origin` khớp `PUBLIC_URL`, bật cờ `Secure` cho session cookie khi dùng HTTPS; thêm `X-Content-Type-Options`, `Referrer-Policy`, `CSP frame-ancestors 'none'` | **Chặn tuyệt đối:** hiện mọi yêu cầu ghi qua HTTPS đều bị trả lỗi 403 | S | Không | **`MVP-must`** |
| Sửa S4: Tắt `SEED_DEMO` mặc định | Mặc định `SEED_DEMO=0` trong binary và `Dockerfile`, chỉ bật `SEED_DEMO=1` ở `docker-compose.yml` local | **Chặn tuyệt đối:** tránh lộ tài khoản `admin` với mật khẩu công khai trên production | S | Không | **`MVP-must`** |
| Sửa S3: Rate limit & chống lạm dụng | Giới hạn tần suất theo IP/tài khoản cho đăng ký, đăng nhập, quên mật khẩu, đặt lịch công khai và gửi mail; mật khẩu ≥ 8 ký tự; giới hạn số khách/độ dài trường; bật Turnstile/bot check mức nhẹ cho đăng ký/booking công khai | **Chặn tuyệt đối:** không có rate limit sẽ bị spam mail (khóa tài khoản gửi mail) hoặc brute-force mật khẩu | M | Không | **`MVP-must`** |
| Tên miền & HTTPS (TLS) | Mua tên miền, cấu hình DNS + chứng chỉ TLS tự động (Cloudflare/Fly/Caddy) | Bắt buộc cho cookie `Secure`, PWA, Web Push và niềm tin người dùng | S | Quyết định tên miền | **`MVP-must`** |
| Triển khai Production (App + PostgreSQL 17) | Deploy container Rust + web và PostgreSQL 17 (có `pgcrypto`, `btree_gist`) với cấu hình bí mật qua env/secrets | Cần môi trường chạy ổn định 24/7 cho công chúng | M | Quyết định hosting | **`MVP-must`** |
| Sao lưu & diễn tập khôi phục DB | Tự động backup PostgreSQL hằng ngày (giữ ≥ 7–30 ngày, mã hóa, lưu ngoài server chính) và chạy thử khôi phục trước khi mở | Mất dữ liệu lịch cá nhân sẽ phá hủy hoàn toàn niềm tin người dùng | S | Hạ tầng DB | **`MVP-must`** |
| Migration an toàn trên production | Quy trình sao lưu trước khi migrate, kiểm tra tương thích ngược, chạy migration trước khi bật traffic bản mới | Tránh hỏng dữ liệu khi cập nhật phiên bản mới | S | Triển khai Production | **`MVP-must`** |
| Giám sát, log, healthcheck & cảnh báo lỗi | `/healthz` kiểm tra kết nối DB; log JSON có cấu trúc; tự khởi động lại worker mail/alarm nếu panic; theo dõi lỗi (Sentry/GlitchTip) và cảnh báo uptime | Phát hiện ngay khi mail nghẽn, DB đầy hoặc server sập thay vì chờ người dùng báo | S | Triển khai Production | **`MVP-must`** |
| Rà soát bảo mật & refactor typing (S16) | Chuyển các handler chính sang struct định kiểu chặt chẽ hơn, bổ sung test tích hợp ACL/concurrency trong Rust, kiểm tra phụ thuộc (`cargo audit`, `pnpm audit`) | Giảm nguy cơ lỗi kiểu dữ liệu kiểu B1/B2 khi thêm nhiều tính năng mới | M | Không | `MVP-should` |
| Chuẩn bị tải & mở rộng ngang | Đo tải (load test) cho 100–500 người dùng đồng thời; tách hoặc đảm bảo an toàn khi chạy >1 bản sao (lock theo lịch/resource thay vì global advisory lock S14) | 1 instance Rust nhỏ đã gánh tốt vài trăm–vài nghìn người dùng đầu tiên; chỉ cần tách lock khi tăng tải | M | Giám sát thực tế | `Post-MVP` |

#### So sánh nhanh phương án Hosting (ước tính cho 100–1.000 người dùng đầu tiên)

Kiến trúc hiện tại rất nhẹ (1 binary Rust phục vụ cả API và file tĩnh PWA + 1 PostgreSQL 17 cần `pgcrypto` và `btree_gist`).

| Phương án | Chi phí ước tính / tháng | Ưu điểm | Nhược điểm |
| --- | --- | --- | --- |
| **Fly.io (Singapore `sin`) + Managed Postgres (Neon/Supabase SG)** *(Khuyến nghị)* | ~$10–25 (~250k–650k VNĐ) | Độ trễ về VN ~35–50ms; deploy thẳng `Dockerfile`; tự cấp HTTPS; backup DB tự động; ít tốn công vận hành | Cần chú ý giới hạn kết nối (connection pool) của gói Postgres giá rẻ |
| **VPS Singapore/VN (Hetzner SG / DigitalOcean / Vietnix) + Docker Compose + Caddy + backup S3/R2** | ~$6–15 (~150k–400k VNĐ) | Rẻ nhất; toàn quyền cài PostgreSQL 17 + extensions; không lo giới hạn RAM/pool của PaaS | Tự quản trị bảo mật OS, cấu hình backup/restore và giám sát |
| **Railway / Render (Singapore)** | ~$15–35 (~400k–900k VNĐ) | Nhanh nhất từ GitHub; UI dễ dùng | Chi phí tăng nhanh khi cần RAM/DB lớn hơn |

#### So sánh nhanh nhà cung cấp Email giao dịch

| Nhà cung cấp | Chi phí khởi điểm | Ghi chú |
| --- | --- | --- |
| **Resend** *(Khuyến nghị)* | Miễn phí 3.000 email/tháng (100/ngày); Pro $20/tháng | API hiện đại, hỗ trợ cả SMTP TLS, cấu hình SPF/DKIM nhanh, dashboard dễ theo dõi bounce |
| **Postmark** | $15/tháng (10.000 email) | Tỷ lệ vào inbox rất cao cho email giao dịch; yêu cầu kiểm duyệt domain kỹ hơn |
| **Amazon SES** | ~$0.10 / 1.000 email | Rẻ nhất ở quy mô lớn; nhưng phải xin thoát sandbox và tự dựng quản lý bounce/complaint |

### (g) Pháp lý & Niềm tin cho người dùng Việt Nam

| Mục | Mô tả ngắn | Vì sao cần cho MVP công khai | Công sức | Phụ thuộc | Kết luận |
| --- | --- | --- | --- | --- | --- |
| Chính sách quyền riêng tư & Điều khoản sử dụng (VN) | Trang công khai bằng tiếng Việt nêu rõ dữ liệu thu thập, mục đích xử lý, bên thứ 3 (hosting, email), thời gian lưu trữ và liên hệ | Bắt buộc về pháp lý và là điều kiện cần để sau này xin duyệt Google OAuth | S | Quyết định tên miền & đơn vị vận hành | **`MVP-must`** |
| Tuân thủ Nghị định 13/2023/NĐ-CP (bảo vệ dữ liệu cá nhân) | Checkbox đồng ý rõ ràng (không tích sẵn) khi đăng ký; lưu thời điểm đồng ý; cung cấp quyền xem, sửa, rút lại đồng ý và xóa dữ liệu; hồ sơ đánh giá tác động xử lý dữ liệu khi vận hành chính thức | Bắt buộc theo pháp luật Việt Nam khi thu thập tên, email, lịch cá nhân của công dân VN | S | Chính sách quyền riêng tư + Xóa tài khoản | **`MVP-must`** |
| Thông báo cookie phiên | Ghi rõ trong chính sách rằng app chỉ dùng cookie phiên thiết yếu (`HttpOnly`, `Secure`), không gắn tracker quảng cáo | Minh bạch với người dùng; không cần banner phức tạp nếu không dùng cookie theo dõi bên thứ 3 | S | Chính sách quyền riêng tư | **`MVP-must`** |
| Xuất toàn bộ dữ liệu cá nhân | Nút tải toàn bộ lịch (`.ics`), danh bạ, việc cần làm và cài đặt (`.json`) | Đáp ứng quyền nhận bản sao dữ liệu (NĐ 13/2023) và tạo niềm tin "không khóa chặt dữ liệu" | S | Không | **`MVP-must`** |

### (h) Di động (Mobile)

| Mục | Mô tả ngắn | Vì sao cần cho MVP công khai | Công sức | Phụ thuộc | Kết luận |
| --- | --- | --- | --- | --- | --- |
| Kiểm thử PWA thực tế trên iOS Safari & Android Chrome | Thử cài lên màn hình chính, icon, splash, cookie phiên, thao tác vuốt/chạm và xem offline trên điện thoại thật | Hiện mới test bằng trình duyệt giả lập; lỗi thực tế trên iOS Safari PWA thường chỉ lộ trên máy thật | S | Staging HTTPS | **`MVP-must`** |
| Ghi offline & đồng bộ hàng đợi | Cho phép tạo/sửa sự kiện khi mất mạng rồi tự đồng bộ lại (xử lý xung đột) | Hữu ích khi đi tàu/máy bay, nhưng hiện tại chỉ đọc offline đã đủ cho MVP | L | Không | `Post-MVP` |
| Ứng dụng Native (iOS / Android) | App gốc trên App Store / Google Play (hoặc Capacitor/React Native) để có widget màn hình chính và đồng bộ lịch hệ thống | Tốn chi phí duy trì 2 kho ứng dụng; chỉ làm sau khi PWA chứng minh được nhu cầu | L | Public API ổn định | `Post-MVP` |

### (i) Tính năng AI (Post-MVP)

| Mục | Mô tả ngắn | Vì sao cần cho MVP công khai | Công sức | Phụ thuộc | Kết luận |
| --- | --- | --- | --- | --- | --- |
| Nhập liệu ngôn ngữ tự nhiên tiếng Việt | Gõ "Họp với Linh 3h chiều thứ Ba tuần sau" hoặc "Giỗ ông nội 14/7 âm lịch hằng năm" để tự điền form | Tiện và tạo dấu ấn riêng cho người Việt, không bắt buộc cho MVP | M | Không | `Post-MVP` |
| Trợ lý hỏi đáp & tóm tắt lịch | Hỏi "Tuần này tôi rảnh lúc nào?", tóm tắt lịch ngày/tuần | Nên kết hợp qua MCP hoặc tích hợp LLM khi đã có chi phí/mô hình doanh thu | M | MCP / LLM API | `Post-MVP` |

### (j) Chất lượng (Quality)

| Mục | Mô tả ngắn | Vì sao cần cho MVP công khai | Công sức | Phụ thuộc | Kết luận |
| --- | --- | --- | --- | --- | --- |
| Môi trường Staging + chạy E2E tự động | Dựng 1 môi trường staging giống production (HTTPS, DB riêng) và chạy smoke/E2E trước khi phát hành | Bắt lỗi cấu hình HTTPS, cookie, email và migration trước khi ảnh hưởng người dùng thật | S | Triển khai Production | **`MVP-must`** |
| Chuẩn hóa thông báo lỗi tiếng Việt | Việt hóa các thông báo lỗi API/ICS còn tiếng Anh (ví dụ F5 khi nhập file `.ics` lỗi) | Trải nghiệm nhất quán cho người dùng phổ thông tiếng Việt | S | Không | `MVP-should` |
| Kiểm tra truy cập (Accessibility WCAG AA) | Kiểm tra độ tương phản, điều hướng bàn phím đầy đủ, trình đọc màn hình trên các luồng chính | Đảm bảo dễ dùng trên mọi thiết bị và hỗ trợ người dùng bàn phím/khiếm thị | S | Không | `MVP-should` |
| Ngân sách hiệu năng (Performance budget) | Đo thực tế thời gian mở lưới, lưu sự kiện, chuyển chế độ xem với dữ liệu thật (500–2.000 sự kiện) và đặt ngưỡng CI | Tránh app chậm dần khi người dùng tích lũy lịch qua nhiều năm | S | Staging | `MVP-should` |
| Đa ngôn ngữ (i18n Anh – Việt) | Cho phép chuyển giao diện sang tiếng Anh (hiện mới có tiếng Việt) | Hữu ích khi mời khách nước ngoài hoặc người dùng song ngữ, chưa chặn MVP tiếng Việt | M | Không | `Post-MVP` |

---

## 4. Kế hoạch theo mốc (Milestones) & Đường găng

### Các mốc đề xuất

| Mốc | Phạm vi chính | Tiêu chí hoàn thành (Done-means) |
| --- | --- | --- |
| **MVP-1: An toàn, Tài khoản & Pháp lý** | Cô lập tài khoản cá nhân khỏi org demo; sửa S3, S4, S5; tích hợp email giao dịch thật; xác thực email, quên/đặt lại mật khẩu, đổi mật khẩu, tự xóa tài khoản; trang Quyền riêng tư/Điều khoản + đồng ý NĐ 13/2023 + xuất toàn bộ dữ liệu. | Người lạ đăng ký bằng email thật, xác thực, tạo lịch riêng không thấy dữ liệu ai khác, đặt lại mật khẩu, xuất dữ liệu và xóa tài khoản thành công qua HTTPS; kiểm thử rate limit và chặn spam đạt. |
| **MVP-2: Triển khai & Ra mắt công khai (Soft Launch)** | Mua tên miền + HTTPS; deploy production & staging (app Rust + Postgres 17); backup DB tự động + diễn tập restore; `/healthz` kiểm tra DB, log JSON, tự restart worker, Sentry/uptime alert; chạy E2E trên staging và kiểm thử PWA trên iOS/Android thật. | App chạy ổn định trên tên miền thật, chứng chỉ TLS hợp lệ, backup chạy hằng ngày và đã test khôi phục, email vào inbox (pass SPF/DKIM), sẵn sàng mở cho người dùng thật. |
| **MVP-3: Liên thông lịch & Giữ chân người dùng** *(`MVP-should`)* | Tìm kiếm toàn thời gian; trường URL họp trực tuyến; ICS publish & subscribe; đăng nhập Google + đồng bộ 2 chiều Google Calendar; Web Push Notifications; hoàn thiện các mục P1 UI/UX còn lại (cài đặt phân mục, bottom sheet mobile, toggle gửi lời mời) & Việt hóa lỗi; refactor typing S16. | Người dùng dùng VietCalendar song song với Google/Apple Calendar mà không lệch lịch, nhận nhắc lịch kể cả khi đóng trình duyệt, tìm được mọi sự kiện cũ/mới. |
| **MVP-4: Nền tảng mở rộng & Doanh nghiệp** *(`Post-MVP`)* | Multi-org / Workspace cho nhóm & công ty (danh bạ, phòng họp cô lập); Public REST API + PAT; MCP Server cho trợ lý AI; Webhooks; đồng bộ Outlook & CalDAV; Zalo ZNS/SMS; AI nhập liệu tiếng Việt; i18n Anh–Việt; ứng dụng native (nếu cần). | Lập trình viên & trợ lý AI kết nối qua API/MCP; nhóm/công ty tự tạo workspace riêng với phòng họp và danh bạ nội bộ. |

### Đường găng (Critical Path) đến ngày mở công khai

```text
[Quyết định chủ sở hữu: Domain + Hosting + Email + Mô hình cá nhân]
        │
        ▼
[Sửa S4/S5 + Cô lập tài khoản cá nhân] ──▶ [Email thật (SPF/DKIM)] ──▶ [Xác thực email + Quên MK + Xóa TK + Pháp lý NĐ 13]
                                                                                  │
                                                                                  ▼
                                                                      [Sửa S3 Rate limit + Anti-abuse]
                                                                                  │
                                                                                  ▼
                                                            [Deploy Staging/Prod + Backup + Giám sát + Test PWA thật]
                                                                                  │
                                                                                  ▼
                                                                     >>> MỞ CÔNG KHAI (MVP) <<<
                                                                                  │
                                                                                  ▼
                                                        [Gửi duyệt Google OAuth cho Đăng nhập & Đồng bộ 2 chiều (MVP-3)]
```

*(Lưu ý quan trọng: Google OAuth verification yêu cầu sẵn tên miền công khai + trang Privacy Policy đang chạy, nên **MVP-2 phải xong trước** mới nộp duyệt cho **MVP-3**.)*

---

## 5. Câu hỏi mở cần chủ sở hữu quyết định

| # | Quyết định cần chốt | Các lựa chọn | Khuyến nghị |
| --- | --- | --- | --- |
| 1 | **Mô hình tài khoản cho MVP-1** | (A) **Cá nhân trước**: mỗi người đăng ký là tài khoản độc lập, chia sẻ lịch bằng email; tách tính năng org/danh bạ/phòng họp sang MVP-4.<br>(B) Làm Multi-org đầy đủ ngay từ MVP-1. | **(A) Cá nhân trước.** Nhanh hơn 3–4 tuần, loại bỏ ngay nguy cơ rò rỉ dữ liệu người lạ và đúng tinh thần "bản tối thiểu dùng được". |
| 2 | **Hạ tầng triển khai (Hosting)** | (A) **Fly.io (Singapore) + Managed Postgres (Neon/Supabase SG)** (~$10–25/tháng).<br>(B) **VPS Singapore/VN + Docker Compose + Caddy** (~$6–15/tháng).<br>(C) Railway/Render (~$15–35/tháng). | **(A) Fly.io + Managed Postgres** để tiết kiệm công vận hành và có backup sẵn (hoặc **(B)** nếu chủ sở hữu quen quản trị VPS và muốn chi phí tối thiểu). |
| 3 | **Nhà cung cấp email giao dịch** | (A) **Resend** (miễn phí 3.000 mail/tháng).<br>(B) Postmark ($15/tháng).<br>(C) Amazon SES (~$0.10/1.000 mail). | **(A) Resend.** Miễn phí cho giai đoạn đầu, hỗ trợ cả HTTP API và SMTP TLS, dễ cấu hình SPF/DKIM/DMARC. |
| 4 | **Tên miền & bảo vệ biên** | Mua tên miền `.vn` / `.app` / `.com` + dùng Cloudflare DNS/WAF miễn phí hay DNS mặc định của nhà cung cấp. | **Mua 1 tên miền ngắn + đặt Cloudflare (gói Free)** phía trước để có DNS nhanh, chống DDoS cơ bản và Turnstile chống bot miễn phí. |
| 5 | **Thứ tự liên thông lịch (Interop)** | (A) **ICS feed (publish/subscribe) trước**, sau đó **đồng bộ 2 chiều Google Calendar**, để Outlook/CalDAV sang Post-MVP.<br>(B) Làm đồng bộ 2 chiều Google Calendar ngay trong MVP-1. | **(A) ICS feed → Google Calendar 2 chiều (MVP-3) → Outlook/CalDAV (Post-MVP).** Google OAuth cần app công khai + duyệt 2–4 tuần, không nên chặn ngày ra mắt MVP-2. |
| 6 | **Phương thức đăng nhập ở MVP-1** | (A) **Email + Mật khẩu (có xác thực email)** trước; thêm Google Sign-In ở MVP-3.<br>(B) Làm cả Google Sign-In ngay MVP-1. | **(A) Email + Mật khẩu trước** để tránh phụ thuộc tiến độ duyệt Google OAuth; bổ sung Google Sign-In cùng đợt đồng bộ Google Calendar ở MVP-3. |

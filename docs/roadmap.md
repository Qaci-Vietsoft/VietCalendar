# Lộ trình MVP công khai — VietCalendar

**Mục tiêu (cập nhật theo quyết định ngày 07/12/2026):**
> "MVP là app mà mọi người dùng được luôn (public app), là bản TỐI THIỂU mà người dùng dùng được."

Phiên bản MVP chạy thực tế trước tiên là **Test MVP miễn phí** (công khai qua HTTPS để thử các tính năng chỉ chạy được khi live: email thật, Google OAuth, Web Push, link đặt lịch công khai, cài PWA trên điện thoại), với phạm vi đầy đủ **MVP-1 + MVP-2 + MVP-3** và kiến trúc **đa tổ chức (multi-org)** ngay từ đầu.

---

## Quyết định đã chốt của chủ sở hữu (07/12/2026)

| # | Hạng mục | Quyết định đã chốt | Tác động chính |
| --- | --- | --- | --- |
| 1 | **Phạm vi MVP** | **MVP-1 + MVP-2 + MVP-3** đều nằm trong MVP. | Đăng nhập Google + đồng bộ 2 chiều Google Calendar, ICS publish/subscribe, Web Push và các mục UI P1 còn lại đều thuộc phạm vi MVP. |
| 2 | **Mô hình tài khoản** | **Đa tổ chức (Multi-org) ngay từ đầu**, không bỏ tính năng org/phòng họp/danh bạ. | Tự đăng ký tạo không gian/tổ chức cá nhân riêng (không rò rỉ dữ liệu người lạ); tham gia tổ chức khác qua lời mời hoặc xác minh tên miền; danh bạ, phòng họp, `Tìm người` và free/busy cô lập theo tổ chức. |
| 3 | **Hạ tầng triển khai** | **Test MVP miễn phí** là bản chạy thật để kiểm nghiệm tính năng live (có thể chạy một phần trên máy Linux của chủ sở hữu bằng Docker, công khai qua HTTPS). | Giữ cấu hình Production trả phí trong tài liệu chỉ làm **ví dụ tham khảo** cho giai đoạn mở rộng sau. |
| 4 | **Email giao dịch** | **Miễn phí.** | Dùng nhà cung cấp gửi mail miễn phí hoạt động không cần tên miền riêng (khuyến nghị Gmail SMTP + App Password cho Test MVP; chuyển sang Resend/Brevo khi có tên miền). |
| 5 | **Tên miền** | Chủ sở hữu đã có tài khoản Cloudflare nhưng **chưa mua tên miền**; Test MVP phải miễn phí. | Dùng tunnel HTTPS miễn phí có URL ổn định (khuyến nghị Tailscale Funnel `*.ts.net` thay cho Quick Tunnel đổi URL mỗi lần khởi động lại); ghi rõ các mục thay đổi do chưa có tên miền riêng. |

---

## 1. Hiện trạng (Baseline)

VietCalendar hiện là bản **PoC chạy local** (Docker Compose trên `localhost:3000`, Rust Axum API + React/Vite PWA + PostgreSQL 17 + Mailpit), đã được đặc tả trong `openspec/` (**12 capabilities, 36 requirements**):

- **Đã có (mạnh):** Lịch âm & lặp theo âm lịch, ngày lễ Việt Nam + nghỉ bù/làm bù, 5 chế độ xem + thao tác nhanh/kéo thả/hoàn tác/phím tắt (UI v2), lời mời RSVP + đề xuất giờ, tìm giờ chung & tìm người, phòng/thiết bị chống trùng lịch, trang đặt lịch hẹn công khai, việc cần làm + nhắc việc, nhập/xuất `.ics`, PWA xem offline chỉ đọc, tài liệu hướng dẫn tiếng Việt.
- **Chặn đưa ra internet ngay hôm nay:**
  - Mọi tài khoản tự đăng ký đều vào chung **1 tổ chức `demo` duy nhất** với `org_default = 'busy'` và danh bạ chung `/directory/people` → người lạ thấy tên, email và lịch bận của nhau.
  - Chưa có email thật (chỉ dùng Mailpit, SMTP chưa có TLS/Auth và retry vô hạn).
  - Các mục bảo mật đã hoãn trong `docs/review/api-rs.md`: **S3** (chưa giới hạn tần suất/chống spam), **S4** (tự seed tài khoản `admin@vietcalendar.local` với mật khẩu công khai trừ khi đặt `SEED_DEMO=0`), **S5** (chặn HTTPS `Origin` trả 403 và cookie thiếu `Secure`), **S16** (refactor kiểu dữ liệu & test tích hợp).
  - Chưa có xác thực email, quên mật khẩu, xóa tài khoản, chính sách pháp lý (Nghị định 13/2023), hạ tầng triển khai HTTPS, sao lưu và giám sát.

---

## 2. Tiêu chí phân loại

| Mức | Ý nghĩa (áp dụng sau quyết định 07/12/2026) |
| --- | --- |
| **`MVP-1`** | Nền tảng bắt buộc trước khi mở HTTPS công khai: đa tổ chức cô lập dữ liệu, bảo mật (S3/S4/S5), email thật, vòng đời tài khoản & tuân thủ Nghị định 13/2023. |
| **`MVP-2`** | Triển khai Test MVP miễn phí qua HTTPS, sao lưu DB, giám sát/healthcheck, chạy E2E trên URL thật và kiểm thử PWA thực tế trên iOS/Android. |
| **`MVP-3`** | Liên thông lịch (ICS publish/subscribe, đăng nhập Google + đồng bộ 2 chiều Google Calendar), Web Push (VAPID), hoàn thiện các mục UI/UX P1 còn lại và refactor S16. **Nằm trong phạm vi MVP.** |
| **`Post-MVP`** | Mở rộng sau khi Test MVP đã chứng minh nhu cầu (Production trả phí, Outlook/CalDAV, API/PAT, MCP, Zalo ZNS, AI, Native app). |

**Quy ước công sức (Effort):** `S` (1–3 ngày), `M` (1–2 tuần), `L` (3+ tuần).

---

## 3. Kiểm kê các hạng mục

### (a) Khoảng cách sản phẩm so với Google Calendar (dùng hằng ngày)

*(Các mục P0 và 5 lỗi P1 của UI v2 đã được xử lý ở các PR trước; bên dưới là phần còn tồn đọng từ `docs/gap-google-calendar.md`, `README.md` và `qa/`.)*

| Mục | Mô tả ngắn | Vì sao cần cho MVP | Công sức | Phụ thuộc | Đợt |
| --- | --- | --- | --- | --- | --- |
| Tìm kiếm toàn thời gian | Tìm sự kiện trên toàn bộ lịch (có phân trang) thay vì mặc định chỉ trong khoảng đang xem | Người dùng tìm cuộc họp tháng trước/tháng sau sẽ tưởng mất dữ liệu nếu chỉ tìm trong tuần hiện tại | S | Không | **`MVP-3`** |
| Trường link họp trực tuyến (URL) | Thêm trường riêng cho link họp (Meet/Zoom/Teams) hiển thị nút "Tham gia" 1 bấm trên popover | Hầu hết lịch họp hằng ngày đều có link online; chưa cần API tự sinh phòng họp | S | Không | **`MVP-3`** |
| Cài đặt phân mục (tabs/sidebar) | Tách modal cài đặt dài thành từng mục: Chung, Lịch âm & ngày lễ, Giờ làm việc, Tổ chức, Tài khoản, Bảo mật, Liên thông (P1) | Dễ tìm mục bảo mật/tài khoản/tổ chức/đồng bộ khi thêm nhiều tính năng MVP | S | Không | **`MVP-3`** |
| Bottom sheet tạo nhanh trên điện thoại | Dùng bottom sheet gọn cho `+` trên mobile thay vì modal toàn màn hình (P1) | Thao tác 1 tay trên điện thoại nhanh hơn rõ rệt | S | Không | **`MVP-3`** |
| Chọn phòng chung trong bộ chọn khách | Gộp tìm phòng/thiết bị của tổ chức hiện tại vào cùng ô chọn khách mời có biểu tượng phòng (P1) | Giảm 1 modal thừa; tận dụng ngay kiến trúc multi-org ở MVP-1 | S | Multi-org | **`MVP-3`** |
| Toggle "Gửi lời mời" & trạng thái từng khách | Công tắc gửi/không gửi mail khi lưu và icon trạng thái RSVP ngay danh sách khách (P1) | Tránh gửi nhầm mail rác khi chỉnh sửa nháp | S | Email thật | **`MVP-3`** |
| Đồng bộ danh sách "Tìm người" qua máy chủ | Lưu danh sách đồng nghiệp đang ghim (theo tổ chức) lên DB thay vì `localStorage` từng máy | Đổi thiết bị không mất danh sách lịch đang theo dõi | S | Multi-org | **`MVP-3`** |
| Tích hợp tạo link Meet / Zoom / Teams tự động | Nút tự sinh phòng họp Google Meet, Zoom, Microsoft Teams qua OAuth | Cần duyệt thêm scope bên thứ 3 | L | OAuth Google/MS | `Post-MVP` |
| Nhập sự kiện bằng kéo thả / đính kèm tệp | Đính kèm file PDF/ảnh vào sự kiện | Cần object storage (S3/R2), quét virus và hạn mức dung lượng | M | Storage S3/R2 | `Post-MVP` |

### (b) Tài khoản, Đa tổ chức và Định danh

| Mục | Mô tả ngắn | Vì sao cần cho MVP | Công sức | Phụ thuộc | Đợt |
| --- | --- | --- | --- | --- | --- |
| Đa tổ chức (Multi-org) & không gian cá nhân mặc định | Mỗi người tự đăng ký nhận **1 không gian/tổ chức cá nhân riêng** (`is_personal = true`, `org_default = 'none'`); tạo tổ chức nhóm, mời thành viên bằng link/email, tùy chọn xác minh tên miền tổ chức, chuyển đổi tổ chức đang xem; danh bạ, phòng họp, `Tìm người` và `/availability` cô lập nghiêm ngặt theo `org_id` | **Chặn tuyệt đối:** ngăn hoàn toàn rò rỉ dữ liệu người lạ đồng thời giữ trọn thế mạnh tổ chức/phòng họp/danh bạ ngay từ MVP-1 | L | Migration DB | **`MVP-1`** |
| Xác thực email khi đăng ký | Gửi link xác thực có hạn dùng trước khi kích hoạt đầy đủ (gửi lời mời, đặt lịch, tạo/mời vào tổ chức) | Chặn tài khoản rác, bảo vệ giới hạn gửi mail miễn phí và chống chiếm email người khác | M | Email thật | **`MVP-1`** |
| Quên và đặt lại mật khẩu | Luồng quên mật khẩu gửi token 1 lần có hạn dùng (30 phút) qua email, hủy các phiên cũ | Người dùng quên mật khẩu sẽ mất tài khoản vĩnh viễn nếu không có luồng này | S | Email thật | **`MVP-1`** |
| Đổi mật khẩu & quản lý phiên | Đổi mật khẩu trong Cài đặt, nút "Đăng xuất khỏi mọi thiết bị" và dọn dẹp phiên hết hạn định kỳ | Cơ bản về an toàn tài khoản khi dùng trên máy lạ | S | Không | **`MVP-1`** |
| Tự xóa tài khoản & dữ liệu | Xóa vĩnh viễn tài khoản, lịch cá nhân, sự kiện, liên hệ, phiên (có xác nhận mật khẩu, gửi hủy lịch cho khách và xử lý bàn giao/rời tổ chức) | Bắt buộc theo Nghị định 13/2023 và tiêu chuẩn sản phẩm công khai | M | Multi-org + Email thật | **`MVP-1`** |
| Đăng nhập Google (OAuth 2.0) | Đăng ký/đăng nhập 1 bấm bằng tài khoản Google (chạy ở chế độ **Testing** ≤100 test user cho Test MVP; duyệt công khai khi lên Production) | Giảm ma sát đăng ký trên di động và dùng chung OAuth client với đồng bộ Google Calendar | M | URL HTTPS ổn định (MVP-2) | **`MVP-3`** |
| Đăng nhập Microsoft | Đăng nhập bằng tài khoản Microsoft 365 / Outlook | Hữu ích cho doanh nghiệp dùng M365, chưa cần cho MVP | M | Domain + HTTPS | `Post-MVP` |

### (c) Liên thông lịch (Interop)

| Mục | Mô tả ngắn | Vì sao cần cho MVP | Công sức | Phụ thuộc | Đợt |
| --- | --- | --- | --- | --- | --- |
| Xuất feed `.ics` (ICS Publish) | Sinh URL bí mật (có thể tạo lại/thu hồi) chỉ đọc cho từng lịch để nhúng vào Apple Calendar, Google Calendar, Outlook | Cách nhanh nhất để xem lịch âm/cá nhân trên ứng dụng lịch có sẵn | S | URL HTTPS ổn định (MVP-2) | **`MVP-3`** |
| Đăng ký lịch ngoài qua URL `.ics` (ICS Subscribe) | Cho phép dán URL `.ics` bên ngoài và đồng bộ định kỳ (polling theo `ETag`/`Last-Modified`, chống SSRF chặn IP nội bộ/loopback) | Mang lịch công ty/trường học vào xem chung với lịch âm | M | Bảo vệ chống SSRF | **`MVP-3`** |
| Đồng bộ 2 chiều Google Calendar | Kết nối Google Calendar API (OAuth + incremental sync qua `syncToken`, đồng bộ sự kiện 2 chiều). Test MVP dùng polling 1–5 phút (chưa cần domain verified cho push webhook); bật push channel khi có tên miền Production | Tính năng chuyển đổi lớn nhất cho người Việt đang dùng Google Calendar | L | URL HTTPS ổn định + Google OAuth | **`MVP-3`** |
| Đồng bộ 2 chiều Outlook / Microsoft 365 | Kết nối Microsoft Graph Calendar API 2 chiều | Phục vụ nhóm doanh nghiệp dùng Outlook | L | Azure App registration | `Post-MVP` |
| Máy chủ CalDAV | Hỗ trợ giao thức CalDAV (RFC 4791) để đồng bộ gốc với Apple Calendar, Thunderbird, DAVx5 | Độ phức tạp triển khai và bảo trì rất cao | L | Auth token riêng | `Post-MVP` |

### (d) Nền tảng mở rộng (Platform)

| Mục | Mô tả ngắn | Vì sao cần cho MVP | Công sức | Phụ thuộc | Đợt |
| --- | --- | --- | --- | --- | --- |
| Public REST API + Personal Access Token (PAT) | API token có phạm vi (read/write) và thời hạn trên nền `docs/api-contract.yaml` | Mở cửa cho lập trình viên, script, n8n/Zapier | M | Rate limit S3 | `Post-MVP` |
| MCP Server cho trợ lý AI | MCP server (Claude, ChatGPT, Cursor) đọc rảnh/bận, lịch âm và tạo sự kiện qua PAT | Điểm khác biệt cho nhóm công nghệ | M | Public REST API + PAT | `Post-MVP` |
| Webhooks | HTTP callback có chữ ký HMAC khi có thay đổi sự kiện/đặt lịch | Tự động hóa doanh nghiệp | M | Public REST API | `Post-MVP` |

### (e) Thông báo (Notifications)

| Mục | Mô tả ngắn | Vì sao cần cho MVP | Công sức | Phụ thuộc | Đợt |
| --- | --- | --- | --- | --- | --- |
| Email giao dịch thật (miễn phí cho Test MVP) | Hỗ trợ SMTP TLS (`STARTTLS`/SMTPS) + Auth và adapter HTTP API; giới hạn số lần retry outbox + dead-letter; xử lý lỗi vĩnh viễn. Test MVP dùng Gmail SMTP + App Password (không cần tên miền); Production bật SPF/DKIM/DMARC + Resend/Brevo | **Chặn tuyệt đối:** xác thực email, quên mật khẩu, lời mời tổ chức/cuộc họp và đặt lịch đều cần mail thật | M | Tài khoản SMTP miễn phí | **`MVP-1`** |
| Thông báo đẩy trình duyệt (Web Push / VAPID) | Gửi push notification qua Service Worker khi đóng tab/khóa màn hình (Android Chrome & iOS Safari PWA 16.4+ đã thêm vào Màn hình chính) | Nhắc họp trực tiếp trên điện thoại mà hoàn toàn miễn phí (VAPID tự sinh) | M | URL HTTPS ổn định + PWA đã kiểm thử | **`MVP-3`** |
| Nhắc lịch qua Zalo OA / ZNS hoặc SMS | Gửi tin nhắn nhắc sự kiện/lịch hẹn qua Zalo ZNS hoặc SMS | Cần pháp nhân VN và trả phí theo tin | M | Pháp nhân VN + Thanh toán | `Post-MVP` |

### (f) Vận hành & Hạ tầng (Operations)

| Mục | Mô tả ngắn | Vì sao cần cho MVP | Công sức | Phụ thuộc | Đợt |
| --- | --- | --- | --- | --- | --- |
| Sửa S5: HTTPS, `Origin` theo `PUBLIC_URL`, cookie `Secure` & security headers | Kiểm tra `Origin` khớp `PUBLIC_URL`, bật cờ `Secure` cho session cookie khi dùng HTTPS; thêm `X-Content-Type-Options`, `Referrer-Policy`, `CSP frame-ancestors 'none'` | **Chặn tuyệt đối:** hiện mọi yêu cầu ghi qua HTTPS đều bị trả lỗi 403 | S | Không | **`MVP-1`** |
| Sửa S4: Tắt `SEED_DEMO` mặc định | Mặc định `SEED_DEMO=0` trong binary và `Dockerfile`, chỉ bật `SEED_DEMO=1` ở `docker-compose.yml` local | **Chặn tuyệt đối:** tránh lộ tài khoản `admin` với mật khẩu công khai khi mở ra internet | S | Không | **`MVP-1`** |
| Sửa S3: Rate limit & chống lạm dụng | Giới hạn tần suất theo IP/tài khoản cho đăng ký, đăng nhập, quên mật khẩu, đặt lịch công khai và gửi mail; mật khẩu ≥ 8 ký tự; giới hạn số khách/độ dài trường; cơ chế chống bot (honeypot/PoW nhẹ cho Test MVP; Turnstile khi có tên miền Cloudflare) | **Chặn tuyệt đối:** bảo vệ hạn mức gửi mail miễn phí (500 mail/ngày) và chống brute-force | M | Không | **`MVP-1`** |
| Triển khai Test MVP miễn phí (Docker Linux + HTTPS Tunnel ổn định) | Chạy App Rust + PostgreSQL 17 qua Docker Compose trên máy Linux của chủ sở hữu (hoặc PaaS miễn phí), công khai HTTPS qua tunnel có URL ổn định (khuyến nghị Tailscale Funnel `*.ts.net`) | Bắt buộc để thử trực tiếp OAuth, Web Push, email thật, booking công khai và PWA trên điện thoại | M | Quyết định Tunnel | **`MVP-2`** |
| Sao lưu & diễn tập khôi phục DB | Tự động `pg_dump` hằng đêm trên máy host (nén + xoay vòng 14–30 ngày, tùy chọn đồng bộ bản sao mã hóa lên Google Drive/Cloudflare R2 miễn phí) và chạy thử khôi phục | Bảo vệ dữ liệu lịch thực tế khi chạy trên máy cá nhân hoặc DB miễn phí | S | Hạ tầng Test MVP | **`MVP-2`** |
| Migration an toàn | Quy trình sao lưu trước khi migrate, kiểm tra tương thích ngược, chạy migration trước khi bật bản mới | Tránh hỏng dữ liệu khi cập nhật | S | Hạ tầng Test MVP | **`MVP-2`** |
| Giám sát, log, healthcheck & cảnh báo lỗi | `/healthz` kiểm tra kết nối DB; log JSON có cấu trúc; tự khởi động lại worker mail/alarm nếu panic; Docker `restart: unless-stopped`; Sentry Free + UptimeRobot Free | Phát hiện ngay khi tunnel rớt, mail nghẽn hoặc server sập | S | Hạ tầng Test MVP | **`MVP-2`** |
| Rà soát bảo mật & refactor typing (S16) | Chuyển các handler chính sang struct định kiểu chặt chẽ hơn, bổ sung test tích hợp multi-org/ACL/concurrency trong Rust, `cargo audit`, `pnpm audit` | Giảm nguy cơ lỗi kiểu dữ liệu kiểu B1/B2 khi thêm nhiều tính năng mới | M | Không | **`MVP-3`** |
| Hạ tầng Production trả phí & mở rộng ngang | Mua tên miền riêng, chuyển lên VPS/Fly.io + Managed Postgres + SPF/DKIM/DMARC + khóa theo lịch/resource thay cho global advisory lock (S14) + load test | Chỉ cần khi mở rộng cho công chúng rộng rãi 24/7 | M | Kết quả Test MVP | `Post-MVP` |

---

### (f.1) Hạ tầng Test MVP (Miễn phí — môi trường chạy thực tế)

Mục tiêu của **Test MVP** là chạy thật được 100% tính năng live (email thật, Google OAuth, Web Push, public booking links, ICS feeds, cài PWA trên iOS/Android) với chi phí **0 VNĐ/tháng**, tận dụng máy Linux chạy Docker sẵn có của chủ sở hữu.

#### 1. Công khai HTTPS không cần tên miền riêng (Tunnel)

| Phương án | Chi phí | URL ổn định? | Giới hạn & Lưu ý quan trọng (Gotchas) | Kết luận |
| --- | --- | --- | --- | --- |
| **Tailscale Funnel (`https://<máy>.<tailnet>.ts.net`)** *(Khuyến nghị)* | **Miễn phí** (tài khoản Tailscale Free) | **Có — cố định sau khi khởi động lại** | Tự cấp chứng chỉ Let's Encrypt HTTPS chuẩn; hỗ trợ cổng 443; hỗ trợ SSE/WebSocket; độ trễ đi qua relay Tailscale (đủ tốt cho test cohort); uptime phụ thuộc máy Linux bật nguồn. URL cố định nên **Google OAuth redirect URI, Web Push origin, PWA install và link đặt lịch/ICS không bị vỡ** khi restart container/máy. | **Khuyến nghị số 1 cho Test MVP 0 đồng** |
| **Cloudflare Quick Tunnel (`*.trycloudflare.com`)** | **Miễn phí** (không cần tài khoản/domain) | **Không — đổi URL ngẫu nhiên mỗi lần restart** | Giới hạn 200 concurrent in-flight requests (quá trả 429), không hỗ trợ SSE. **Gotcha lớn:** mỗi lần khởi động lại `cloudflared` sẽ đổi origin → vỡ toàn bộ Google OAuth Redirect URI, mất Web Push subscription, hỏng link booking/ICS đã chia sẻ, PWA trên điện thoại thành app khác. Chỉ hợp để demo nhanh trong 1 phiên. | Chỉ dùng cho demo tạm thời, **không hợp** cho Test MVP dài ngày |
| **Cloudflare Named Tunnel + Subdomain miễn phí (`eu.org`, `dpdns.org`, `is-a.dev`)** | **Miễn phí** | Có | Named Tunnel cần 1 zone nằm trong Cloudflare DNS. Subdomain miễn phí trên Public Suffix List có nhiều rủi ro: `eu.org` chờ duyệt nhiều tháng/tạm ngưng; `dpdns.org` đôi khi bị Google OAuth hoặc bộ lọc spam đánh giá thấp; `is-a.dev` chỉ cho trang cá nhân/dev. | Không khuyến nghị do rủi ro duyệt & độ tin cậy |
| **Cloudflare Named Tunnel + Tên miền giá rẻ (~$1–10/năm)** | ~$1–2/năm (`.xyz` 6 số / `.ovh`) hoặc ~$10/năm (`.com` qua Cloudflare Registrar) | Có — toàn quyền DNS | Mở khóa ngay Cloudflare Named Tunnel, Cloudflare Turnstile, Resend/Brevo với SPF/DKIM/DMARC và Google Calendar push webhook. Tuy nhiên không còn 0 đồng. | Phương án nâng cấp rẻ nhất nếu chủ sở hữu sẵn sàng chi ~$2–10/năm |

#### 2. Cơ sở dữ liệu PostgreSQL 17 (cần `pgcrypto`, `btree_gist`)

| Phương án | Chi phí | Ưu điểm | Giới hạn & Gotchas | Kết luận |
| --- | --- | --- | --- | --- |
| **PostgreSQL 17 cục bộ trong Docker trên máy Linux + `pg_dump` hằng đêm** *(Khuyến nghị)* | **Miễn phí** | Không giới hạn dung lượng (500 MB), không cold-start/auto-pause, đủ `pgcrypto` + `btree_gist`, độ trễ DB < 1ms. Kèm cron `pg_dump` nén + mã hóa hằng đêm và tùy chọn `rclone` đẩy bản sao sang Google Drive/Cloudflare R2 Free (10 GB). | Uptime gắn với máy Linux của chủ sở hữu; cần giữ cron backup chạy đều và diễn tập restore. | **Khuyến nghị cho Test MVP** |
| **Neon Free Tier** | **Miễn phí** | Managed Postgres 17 (có `pgcrypto`, `btree_gist`), tự động backup ngắn hạn, tách rời khỏi máy host. | Giới hạn 0.5 GB dung lượng, 100 CU-giờ/tháng, tự ngủ (scale-to-zero) gây cold-start ~0.5–1s ở request đầu tiên. | Tốt nếu muốn DB nằm trên cloud |
| **Supabase Free Tier** | **Miễn phí** | 500 MB Postgres, UI quản trị tiện. | **Tự tạm dừng (pause) sau 7 ngày không có truy cập**; giới hạn 2 project miễn phí. | Kém tiện hơn local/Neon cho test không đều |

#### 3. Email giao dịch miễn phí (không cần tên miền riêng)

| Phương án | Chi phí & Hạn mức | Có gửi cho người khác không cần domain? | Gotchas quan trọng | Kết luận |
| --- | --- | --- | --- | --- |
| **Gmail SMTP + App Password** *(Khuyến nghị khi chưa có domain)* | **Miễn phí** (~500 email/ngày) | **Có** — gửi tới bất kỳ địa chỉ nào | Cần tạo 1 tài khoản `@gmail.com` riêng cho Test MVP (ví dụ `vietcalendar.test@...`), bật 2FA và tạo App Password (16 ký tự). `From:` bắt buộc là địa chỉ Gmail đó; Google tự ký SPF/DKIM nên vào inbox tốt cho nhóm thử nghiệm nhỏ. Không có dashboard tracking bounce như SaaS chuyên dụng. | **Khuyến nghị số 1 khi chưa có tên miền** |
| **Brevo Free** | **Miễn phí** (300 email/ngày) | **Hạn chế** — Single-sender verification nhưng **chặn domain webmail miễn phí (`@gmail.com`, `@yahoo.com`)** làm người gửi theo chính sách DMARC | Chỉ dùng được nếu đã có hộp thư trên 1 tên miền riêng; gắn footer "Sent with Brevo" ở gói miễn phí. | Phù hợp ngay khi có tên miền |
| **Resend Free** | **Miễn phí** (3.000/tháng, 100/ngày) | **Không** — địa chỉ mặc định `onboarding@resend.dev` chỉ gửi được tới chính email chủ tài khoản Resend | Cần xác minh tên miền (DNS SPF/DKIM) mới gửi được cho người dùng khác. | **Khuyến nghị số 1 ngay khi có tên miền** |

#### 4. Google OAuth, Web Push & Giám sát trên Test MVP miễn phí

- **Google OAuth 2.0 (chế độ `Testing`):** Miễn phí, **không cần quy trình duyệt (Verification) của Google**, cho phép tối đa **100 test users** (thêm thủ công trong Google Cloud Console).
  - **Gotcha quan trọng:** Với các scope nhạy cảm như Google Calendar (`calendar.events`), Google tự hết hạn `refresh_token` sau **7 ngày** ở chế độ `Testing` (người dùng sẽ thấy trạng thái cần bấm "Kết nối lại Google Calendar"). Scope đăng nhập cơ bản (`openid`, `email`, `profile`) không bị hết hạn 7 ngày.
  - **Gotcha đồng bộ 2 chiều:** Google Calendar Push Channel (`events.watch` webhook) yêu cầu **xác minh quyền sở hữu tên miền** trên Google Search Console. Ở Test MVP không có tên miền, hệ thống dùng **đồng bộ tăng dần bằng `syncToken` (polling 1–5 phút)**; khi lên Production có tên miền sẽ bật thêm webhook đẩy tức thời.
- **Web Push (VAPID):** Hoàn toàn **miễn phí** (tự sinh cặp khóa VAPID trong env, đẩy trực tiếp tới endpoint chuẩn của FCM/Mozilla/Apple). Cần **HTTPS với origin cố định** và Service Worker; trên iOS (16.4+) người dùng phải bấm "Thêm vào Màn hình chính" (Add to Home Screen) mới nhận được push.
- **Giám sát & Uptime:** `/healthz` kiểm tra kết nối PostgreSQL + Docker `restart: unless-stopped` + **Sentry Free** (5.000 lỗi/tháng) + **UptimeRobot Free** (ping `/healthz` mỗi 5 phút).

#### 5. Các hạng mục MVP thay đổi do chạy Test MVP miễn phí (chưa có tên miền)

| Hạng mục MVP | Trên Test MVP miễn phí (chưa có tên miền) | Khi chuyển sang Production (có tên miền riêng) |
| --- | --- | --- |
| **SPF / DKIM / DMARC** | **Không cấu hình DNS được** — dựa vào chữ ký mặc định của Gmail SMTP (`@gmail.com`). | Cấu hình đầy đủ SPF/DKIM/DMARC trên Cloudflare DNS cho Resend/Brevo. |
| **Địa chỉ gửi email (`From:`)** | Địa chỉ Gmail riêng (ví dụ `vietcalendar.test@gmail.com`), giới hạn ~500 mail/ngày. | `noreply@<domain>`, nâng hạn mức & theo dõi bounce qua webhook. |
| **Google OAuth & 2-way Sync** | Chế độ `Testing` (≤100 test user, refresh token Calendar hết hạn sau 7 ngày); đồng bộ 2 chiều bằng polling `syncToken` (1–5 phút). | Nộp Google OAuth Verification (mở không giới hạn, token không hết hạn 7 ngày); bật Google Calendar Push Channel (`watch`) trên domain đã xác minh. |
| **Chống bot đăng ký / đặt lịch (S3)** | Rate limit theo IP/tài khoản + honeypot/thời gian tối thiểu; **chưa bật Cloudflare Turnstile** (vì chưa qua Cloudflare DNS). | Bật Cloudflare WAF + Turnstile miễn phí trên domain Cloudflare. |
| **Xác minh tên miền tổ chức (Multi-org)** | Tắt hoặc kiểm thử cục bộ; tham gia tổ chức bằng **link/email mời** (invite-only). | Bật xác minh DNS TXT cho tổ chức muốn tự động duyệt thành viên theo email công ty. |
| **Độ sẵn sàng (Uptime)** | Phụ thuộc máy Linux của chủ sở hữu (chấp nhận downtime khi tắt máy/mất điện). | 24/7 trên VPS/Fly.io + Managed Postgres. |

---

### (f.2) Hạ tầng Production (Trả phí — ví dụ tham khảo)

*(Giữ nguyên làm tài liệu tham khảo cho giai đoạn mở rộng sau Test MVP; không triển khai ở Test MVP.)*

#### Ví dụ Hosting (ước tính cho 100–1.000 người dùng)

Kiến trúc hiện tại rất nhẹ (1 binary Rust phục vụ cả API và file tĩnh PWA + 1 PostgreSQL 17 cần `pgcrypto` và `btree_gist`).

| Phương án | Chi phí ước tính / tháng | Ưu điểm | Nhược điểm |
| --- | --- | --- | --- |
| **Fly.io (Singapore `sin`) + Managed Postgres (Neon/Supabase SG)** *(Ví dụ khuyến nghị)* | ~$10–25 (~250k–650k VNĐ) | Độ trễ về VN ~35–50ms; deploy thẳng `Dockerfile`; tự cấp HTTPS; backup DB tự động; ít tốn công vận hành | Cần chú ý giới hạn kết nối (connection pool) của gói Postgres giá rẻ |
| **VPS Singapore/VN (Hetzner SG / DigitalOcean / Vietnix) + Docker Compose + Caddy + backup S3/R2** | ~$6–15 (~150k–400k VNĐ) | Rẻ nhất; toàn quyền cài PostgreSQL 17 + extensions; không lo giới hạn RAM/pool của PaaS | Tự quản trị bảo mật OS, cấu hình backup/restore và giám sát |
| **Railway / Render (Singapore)** | ~$15–35 (~400k–900k VNĐ) | Nhanh nhất từ GitHub; UI dễ dùng | Chi phí tăng nhanh khi cần RAM/DB lớn hơn |

#### Ví dụ nhà cung cấp Email giao dịch (khi đã có tên miền)

| Nhà cung cấp | Chi phí khởi điểm | Ghi chú |
| --- | --- | --- |
| **Resend** *(Ví dụ khuyến nghị)* | Miễn phí 3.000 email/tháng (100/ngày); Pro $20/tháng | API hiện đại, hỗ trợ cả SMTP TLS, cấu hình SPF/DKIM nhanh, dashboard dễ theo dõi bounce |
| **Postmark** | $15/tháng (10.000 email) | Tỷ lệ vào inbox rất cao cho email giao dịch; yêu cầu kiểm duyệt domain kỹ hơn |
| **Amazon SES** | ~$0.10 / 1.000 email | Rẻ nhất ở quy mô lớn; nhưng phải xin thoát sandbox và tự dựng quản lý bounce/complaint |

---

### (g) Pháp lý & Niềm tin cho người dùng Việt Nam

| Mục | Mô tả ngắn | Vì sao cần cho MVP | Công sức | Phụ thuộc | Đợt |
| --- | --- | --- | --- | --- | --- |
| Chính sách quyền riêng tư & Điều khoản sử dụng (VN) | Trang công khai bằng tiếng Việt nêu rõ dữ liệu thu thập, mục đích xử lý, bên thứ 3, thời gian lưu trữ và liên hệ | Bắt buộc về pháp lý và là điều kiện cần cho Google OAuth consent screen | S | Không | **`MVP-1`** |
| Tuân thủ Nghị định 13/2023/NĐ-CP (bảo vệ dữ liệu cá nhân) | Checkbox đồng ý rõ ràng (không tích sẵn) khi đăng ký; lưu thời điểm & phiên bản đồng ý; quyền xem, sửa, rút lại đồng ý và xóa dữ liệu | Bắt buộc theo pháp luật Việt Nam khi thu thập tên, email, lịch cá nhân | S | Chính sách quyền riêng tư + Xóa tài khoản | **`MVP-1`** |
| Thông báo cookie phiên | Ghi rõ trong chính sách rằng app chỉ dùng cookie phiên thiết yếu (`HttpOnly`, `Secure`), không gắn tracker quảng cáo | Minh bạch với người dùng | S | Chính sách quyền riêng tư | **`MVP-1`** |
| Xuất toàn bộ dữ liệu cá nhân | Nút tải toàn bộ lịch (`.ics`), danh bạ, việc cần làm và cài đặt (`.json`) | Đáp ứng quyền nhận bản sao dữ liệu (NĐ 13/2023) và tạo niềm tin | S | Không | **`MVP-1`** |

### (h) Di động (Mobile)

| Mục | Mô tả ngắn | Vì sao cần cho MVP | Công sức | Phụ thuộc | Đợt |
| --- | --- | --- | --- | --- | --- |
| Kiểm thử PWA thực tế trên iOS Safari & Android Chrome | Thử cài lên màn hình chính, icon, splash, cookie phiên, thao tác vuốt/chạm, xem offline và nhận Web Push trên điện thoại thật | Lỗi thực tế trên iOS Safari PWA và Web Push chỉ lộ trên máy thật | S | Test MVP HTTPS (MVP-2) | **`MVP-2`** *(và lặp lại ở `MVP-3` cho Push)* |
| Ghi offline & đồng bộ hàng đợi | Cho phép tạo/sửa sự kiện khi mất mạng rồi tự đồng bộ lại | Chỉ đọc offline đã đủ cho MVP | L | Không | `Post-MVP` |
| Ứng dụng Native (iOS / Android) | App gốc trên App Store / Google Play | Chỉ làm sau khi PWA chứng minh nhu cầu | L | Public API ổn định | `Post-MVP` |

### (i) Tính năng AI (Post-MVP)

| Mục | Mô tả ngắn | Vì sao cần cho MVP | Công sức | Phụ thuộc | Đợt |
| --- | --- | --- | --- | --- | --- |
| Nhập liệu ngôn ngữ tự nhiên tiếng Việt | Gõ "Họp với Linh 3h chiều thứ Ba tuần sau" hoặc "Giỗ ông nội 14/7 âm lịch hằng năm" để tự điền form | Tiện và tạo dấu ấn riêng, chưa bắt buộc cho MVP | M | Không | `Post-MVP` |
| Trợ lý hỏi đáp & tóm tắt lịch | Hỏi "Tuần này tôi rảnh lúc nào?", tóm tắt lịch ngày/tuần | Nên kết hợp qua MCP/LLM sau MVP | M | MCP / LLM API | `Post-MVP` |

### (j) Chất lượng (Quality)

| Mục | Mô tả ngắn | Vì sao cần cho MVP | Công sức | Phụ thuộc | Đợt |
| --- | --- | --- | --- | --- | --- |
| Môi trường kiểm thử giống thật + E2E tự động | Profile Compose giống Test MVP (HTTPS/reverse proxy, `SEED_DEMO=0`, DB riêng) + smoke/E2E trước khi phát hành | Bắt lỗi cấu hình HTTPS, cookie, email, multi-org và migration | S | Test MVP (MVP-2) | **`MVP-2`** |
| Chuẩn hóa thông báo lỗi tiếng Việt | Việt hóa các thông báo lỗi API/ICS còn tiếng Anh (ví dụ F5 khi nhập file `.ics` lỗi) | Trải nghiệm nhất quán cho người dùng tiếng Việt | S | Không | **`MVP-3`** |
| Kiểm tra truy cập (Accessibility WCAG AA) | Kiểm tra độ tương phản, điều hướng bàn phím đầy đủ, trình đọc màn hình trên các luồng chính | Đảm bảo dễ dùng trên mọi thiết bị | S | Không | **`MVP-3`** |
| Ngân sách hiệu năng (Performance budget) | Đo thực tế thời gian mở lưới, lưu sự kiện, chuyển chế độ xem với 500–2.000 sự kiện | Tránh app chậm dần khi dữ liệu tăng | S | Test MVP (MVP-2) | **`MVP-3`** |
| Đa ngôn ngữ (i18n Anh – Việt) | Cho phép chuyển giao diện sang tiếng Anh | Chưa chặn MVP tiếng Việt | M | Không | `Post-MVP` |

---

## 4. Kế hoạch theo mốc (Milestones), OpenSpec & Đường găng

Các hạng mục MVP đã được tách thành **9 OpenSpec change proposals** đang hoạt động trong `openspec/changes/`:

| Mốc | Phạm vi chính | Change proposals (`openspec/changes/`) | Tiêu chí hoàn thành (Done-means) |
| --- | --- | --- | --- |
| **MVP-1: Đa tổ chức, Bảo mật, Email thật & Tài khoản** | Multi-org với không gian cá nhân mặc định và cô lập danh bạ/phòng họp/free-busy; sửa S3, S4, S5 + security headers; gửi email thật qua SMTP TLS/Auth (Gmail SMTP cho Test MVP) + retry/dead-letter; xác thực email, quên/đặt lại MK, đổi MK, xóa tài khoản, đồng ý NĐ 13/2023, trang Pháp lý & xuất dữ liệu. | `add-multi-org-tenancy`<br>`harden-public-security`<br>`add-real-email-delivery`<br>`add-account-lifecycle` | Người lạ tự đăng ký qua HTTPS nhận không gian cá nhân riêng (không thấy dữ liệu ai khác), nhận email xác thực thật, đặt lại mật khẩu, tạo/mời vào tổ chức nhóm với phòng họp & danh bạ riêng, xuất dữ liệu và xóa tài khoản thành công; kiểm thử rate limit và chống spam đạt. |
| **MVP-2: Triển khai Test MVP miễn phí (HTTPS live)** | Chạy Docker Compose trên máy Linux của chủ sở hữu + HTTPS tunnel URL ổn định (Tailscale Funnel `*.ts.net`); `/healthz` kiểm tra DB, log JSON, tự restart worker; `pg_dump` hằng đêm + diễn tập restore; chạy smoke/E2E trên URL thật và kiểm thử cài PWA trên iOS Safari & Android Chrome thật. | `add-test-mvp-deployment` | App chạy công khai qua HTTPS trên URL cố định, chứng chỉ TLS hợp lệ, email thật vào inbox, link đặt lịch công khai hoạt động, backup hằng đêm và đã diễn tập restore, cài đặt PWA thành công trên điện thoại thật. |
| **MVP-3: Liên thông lịch, Web Push & Hoàn thiện UI P1** *(trong phạm vi MVP)* | ICS publish (URL bí mật) & subscribe (chống SSRF); đăng nhập Google + đồng bộ 2 chiều Google Calendar (Testing mode + `syncToken` polling); Web Push (VAPID) trên Android & iOS PWA; hoàn thiện P1 UI/UX (tìm kiếm toàn thời gian, link họp online, cài đặt phân mục, bottom sheet mobile, chọn phòng trong ô khách, toggle gửi lời mời, đồng bộ `Tìm người` trên server, Việt hóa lỗi) & refactor typing S16. | `add-ics-feeds`<br>`add-google-signin-and-sync`<br>`add-web-push`<br>`finish-ui-p1` | Người dùng đăng nhập bằng Google, đồng bộ 2 chiều với Google Calendar, xuất/nhập feed `.ics`, nhận thông báo Web Push khi đóng trình duyệt/trên PWA điện thoại, tìm được mọi sự kiện cũ/mới và dùng trọn vẹn bộ giao diện P1. |
| **Post-MVP: Production trả phí & Nền tảng mở rộng** | Mua tên miền + Cloudflare DNS/WAF/Turnstile + Resend SPF/DKIM/DMARC; chuyển lên Fly.io/VPS + Managed Postgres; duyệt Google OAuth công khai + Push webhook; Public REST API + PAT; MCP Server; Webhooks; Outlook/CalDAV; Zalo ZNS; AI tiếng Việt; i18n Anh–Việt; Native app. | *(Chưa tạo — lập sau khi kiểm nghiệm Test MVP)* | Vận hành 24/7 cho công chúng không giới hạn 100 test user, mở hệ sinh thái API/MCP. |

### Đường găng (Critical Path) đến khi hoàn tất Test MVP (MVP-1 + MVP-2 + MVP-3)

```text
[Chốt câu hỏi còn lại: Tunnel (Tailscale Funnel) + Email (Gmail SMTP) + DB (Local Docker)]
        │
        ├──▶ [1. add-multi-org-tenancy (L)] ───────────────────────┐
        ├──▶ [2. harden-public-security (M): S3/S4/S5] ────────────┼──▶ [4. add-account-lifecycle (M)]
        └──▶ [3. add-real-email-delivery (M): SMTP TLS + retry] ───┘              │
                                                                                  ▼
                                                            [5. add-test-mvp-deployment (M)]
                                                            (HTTPS URL cố định + Backup + Giám sát + Test PWA)
                                                                                  │
                                                  ┌───────────────────────────────┼───────────────────────────────┐
                                                  ▼                               ▼                               ▼
                                     [6. add-ics-feeds (M)]       [7. add-google-signin-and-sync (L)]     [8. add-web-push (M)]
                                     (Publish + Subscribe)        (OAuth Testing + 2-way syncToken)       (VAPID + iOS/Android PWA)
                                                  │                               │                               │
                                                  └───────────────────────────────┼───────────────────────────────┘
                                                                                  ▼
                                                                    [9. finish-ui-p1 (M)]
                                                                    (có thể chạy song song từng phần từ sau MVP-1)
                                                                                  │
                                                                                  ▼
                                                            >>> HOÀN TẤT TEST MVP ĐẦY ĐỦ (MVP-1..3) <<<
```

*(Lưu ý đường găng: `add-multi-org-tenancy` là hạng mục lớn nhất của MVP-1 và là tiền đề cho `add-account-lifecycle` (xử lý rời/xóa tổ chức khi xóa tài khoản) và các tính năng tổ chức trong `finish-ui-p1`. `add-test-mvp-deployment` cần hoàn tất để có **URL HTTPS cố định** trước khi kiểm thử live `add-google-signin-and-sync`, `add-web-push` và `add-ics-feeds`.)*

---

## 5. Câu hỏi mở còn lại cần chủ sở hữu quyết định

*(Các quyết định về phạm vi MVP, multi-org, hosting miễn phí, email miễn phí và chưa mua tên miền đã được chốt ngày 07/12/2026 ở đầu tài liệu. Dưới đây chỉ giữ các lựa chọn kỹ thuật cụ thể còn lại cho Test MVP.)*

| # | Quyết định cần chốt | Các lựa chọn | Khuyến nghị |
| --- | --- | --- | --- |
| 1 | **Giải pháp HTTPS Tunnel cho Test MVP** | (A) **Tailscale Funnel (`*.ts.net`)**: miễn phí, URL cố định sau restart, tự cấp Let's Encrypt TLS.<br>(B) **Cloudflare Quick Tunnel (`*.trycloudflare.com`)**: không cần tài khoản nhưng đổi URL mỗi lần restart (vỡ OAuth/Push/PWA/booking).<br>(C) **Cloudflare Named Tunnel + mua 1 tên miền giá rẻ (~$2–10/năm)**: tốn ít chi phí nhưng mở khóa luôn Cloudflare DNS, Turnstile và Resend. | **(A) Tailscale Funnel** để giữ đúng 0 đồng và có URL HTTPS cố định cho OAuth, Web Push, PWA và link đặt lịch. (Chỉ chuyển sang **(C)** nếu muốn bỏ giới hạn Gmail SMTP và Google OAuth webhook sớm.) |
| 2 | **Tài khoản gửi email miễn phí (khi chưa có domain)** | (A) **Tạo 1 tài khoản `@gmail.com` riêng + bật 2FA + App Password** (~500 mail/ngày, hoạt động ngay không cần domain).<br>(B) Dùng Brevo/Resend Free (yêu cầu có 1 tên miền riêng để gửi cho người khác). | **(A) Gmail SMTP + App Password** cho giai đoạn Test MVP 0 đồng; giữ cấu hình adapter SMTP/HTTP sạch để đổi sang Resend chỉ bằng biến môi trường khi có domain. |
| 3 | **Vị trí lưu PostgreSQL 17 cho Test MVP** | (A) **PostgreSQL 17 trong Docker trên máy Linux của chủ sở hữu** + cron `pg_dump` hằng đêm (tùy chọn `rclone` đẩy bản sao mã hóa lên Google Drive/Cloudflare R2 Free).<br>(B) **Neon Free** (0.5 GB, scale-to-zero) hoặc **Supabase Free** (500 MB, tự ngủ sau 7 ngày không truy cập). | **(A) PostgreSQL 17 trên máy Linux + backup hằng đêm** để không dính giới hạn 500 MB hay auto-pause, tận dụng luôn `docker-compose.yml` hiện có. |
| 4 | **Xác minh tên miền tổ chức (Domain Verification) trong Multi-org** | (A) **Chỉ dùng lời mời (email/link mời) trong Test MVP**, để phần xác minh DNS TXT tự động gia nhập theo tên miền công ty ở trạng thái feature flag cho Production.<br>(B) Xây đầy đủ kiểm tra DNS TXT ngay trong Test MVP. | **(A) Invite-only trong Test MVP + bật sẵn cấu trúc dữ liệu/flag cho xác minh tên miền.** Giúp MVP-1 gọn hơn và tránh phải kiểm thử DNS TXT khi Test MVP chưa có tên miền công ty thật. |

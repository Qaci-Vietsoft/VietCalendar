# VietCalendar

Lịch cho người Việt: lịch âm, ngày lễ Việt Nam, mời họp, đặt phòng và lịch hẹn công khai trong một ứng dụng web (PWA). Đây là bản PoC chạy local, dùng để demo và phát triển tiếp.

_VietCalendar is a Vietnamese-first calendar PoC: lunar calendar, Vietnamese holidays, invitations, rooms and public booking, as a responsive PWA. English notes are at the end._

<table>
  <tr>
    <td><img src="apps/web/screenshots/desktop-light-month.png" alt="Lịch tháng, sáng: âm lịch dưới mỗi ngày, ngày lễ và sự kiện" /></td>
    <td><img src="apps/web/screenshots/desktop-dark-week.png" alt="Lịch tuần, tối" /></td>
  </tr>
  <tr>
    <td><img src="apps/web/screenshots/desktop-light-quick-create.png" alt="Tạo nhanh sự kiện ngay trên lưới giờ" /></td>
    <td><img src="apps/web/screenshots/desktop-light-popover.png" alt="Xem nhanh sự kiện và trả lời lời mời" /></td>
  </tr>
  <tr>
    <td><img src="apps/web/screenshots/m2-desktop-scheduler.png" alt="Tìm giờ chung cho nhiều người" /></td>
    <td><img src="apps/web/screenshots/m3-desktop-booking.png" alt="Trang đặt lịch hẹn công khai" /></td>
  </tr>
</table>

Hướng dẫn sử dụng đầy đủ, từng bước cho mọi tính năng: [docs/huong-dan-su-dung.md](docs/huong-dan-su-dung.md). Trong ứng dụng, bấm **?** rồi **Hướng dẫn sử dụng**.

Đặc tả hành vi hiện tại và lịch sử thay đổi nằm trong [openspec/](openspec/).

## Tính năng

- **Lịch âm**: ngày âm dưới mỗi ô lịch, năm can chi, tháng nhuận được ghi rõ. Tiết khí, ngày và giờ hoàng đạo bật hoặc tắt trong cài đặt.
- **Lặp theo âm lịch**: rằm và mùng 1 hằng tháng, giỗ và sinh nhật âm hằng năm. Ngày không có (ví dụ 30 âm trong tháng thiếu) được bỏ qua.
- **Ngày lễ và nghỉ bù**: Tết Dương lịch, Tết Nguyên đán, Giỗ Tổ (10/3 âm) và các ngày lễ khác. Quản trị ghi nghỉ bù, làm bù; số ngày làm việc gợi ý thay đổi theo.
- **Thao tác nhanh**: kéo trên lưới để tạo, kéo để dời hoặc kéo mép để đổi thời lượng, popover xem nhanh, hoàn tác khi xóa hoặc dời, phím tắt (`?` xem danh sách).
- **Lặp lại**: theo RRULE; sửa một lần, các lần sau, hoặc cả chuỗi.
- **Mời và phản hồi**: mời người trong tổ chức hoặc email ngoài. Người được mời trả lời Tham dự, Có thể hoặc Không tham dự, ghi chú, hoặc đề xuất giờ khác. Thư mời có file ICS.
- **Tìm giờ chung**: so lịch bận rảnh của nhiều người theo múi giờ của từng người, theo giờ làm việc đã cài.
- **Phòng và thiết bị**: lọc theo tầng, sức chứa, trang bị; báo trùng lịch đặt.
- **Lịch hẹn công khai**: người ngoài chọn giờ trống và để lại tên, email; nhận đường dẫn đổi hoặc hủy.
- **Việc cần làm, nhắc việc, thông báo** trong ứng dụng và qua email.
- **Tìm kiếm** tiêu đề, địa điểm, mô tả, không cần gõ dấu; **nhập và xuất ICS**; **chia sẻ** lịch với quyền xem bận, xem chi tiết, sửa hoặc quản lý.
- **PWA**: cài lên máy, xem lại các khoảng lịch đã mở khi mất mạng (chỉ đọc). Giao diện sáng, tối hoặc theo hệ thống.

## Có gì khác Google Calendar

Khảo sát giao diện trong `docs/gap-google-calendar.md` cho thấy VietCalendar đã có các điểm sau mà Google Calendar không có sẵn theo khảo sát đó:

- Lịch âm trên từng ngày, lặp theo rằm, mùng 1, giỗ và sinh nhật âm.
- Ngày lễ Việt Nam và danh sách nghỉ bù, làm bù.
- Giờ làm việc theo từng thứ, dùng cho gợi ý giờ họp.
- Việc cần làm, nhắc việc và thông báo có sẵn trong ứng dụng.
- Phòng và thiết bị là tài nguyên hạng nhất, có sức chứa và vị trí.

Phần giao diện chung với Google Calendar còn một số khoảng cách, ghi trong cùng khảo sát.

## Chạy nhanh bằng Docker

Cần Docker và Docker Compose v2. Lần chạy đầu sẽ build cả web và API Rust, mất vài phút.

```sh
docker compose up --build -d --wait
```

Mở [http://localhost:3000](http://localhost:3000). Dịch vụ `app` chờ PostgreSQL, chạy migration và seed demo, rồi phục vụ cả web lẫn API trên cổng 3000.

- Nếu báo `permission denied` với Docker socket, chạy `newgrp docker` rồi thử lại, hoặc bọc lệnh: `sg docker -c "docker compose up --build -d --wait"`.
- Nếu cổng 3000 đang bận, đổi cổng. `PUBLIC_URL` phải trùng địa chỉ trình duyệt mở, vì link trong email dùng giá trị này:

  ```sh
  APP_PORT=3081 POSTGRES_PORT=5481 SMTP_PORT=1081 MAILPIT_PORT=8081 \
  PUBLIC_URL=http://127.0.0.1:3081 \
    docker compose -p vcdocs up --build -d --wait
  ```

  Khi dùng `-p`, đặt thêm `COMPOSE_PROJECT_NAME` cùng tên đó khi chạy `check-review.py`.

- Dừng: `docker compose down` giữ dữ liệu; `docker compose down -v` xóa cả dữ liệu PostgreSQL.

## Tài khoản demo

Mật khẩu chung: `VietCalendarDemo`

| Email                      | Tên      | Phòng ban | Múi giờ          |
| -------------------------- | -------- | --------- | ---------------- |
| `admin@vietcalendar.local` | Quản trị | Vận hành  | Asia/Ho_Chi_Minh |
| `linh@vietcalendar.local`  | Linh     | Vận hành  | Asia/Ho_Chi_Minh |
| `minh@vietcalendar.local`  | Minh     | Kỹ thuật  | America/New_York |

`admin` có quyền quản trị (ghi nghỉ bù, làm bù). Dữ liệu demo được seed khi `SEED_DEMO` không phải `0`; mặc định Compose đặt `SEED_DEMO=1`. Mật khẩu demo nằm công khai trong repo, nên không đưa bản này ra internet.

## Địa chỉ

| Dịch vụ               | Địa chỉ                                           |
| --------------------- | ------------------------------------------------- |
| Ứng dụng (web và API) | http://localhost:3000                             |
| Kiểm tra sức khỏe     | http://localhost:3000/healthz                     |
| Trang đặt lịch demo   | http://localhost:3000/book/tu-van                 |
| Mailpit (xem email)   | http://localhost:8025                             |
| PostgreSQL            | `127.0.0.1:5432`, user và database `vietcalendar` |

Trong Compose, SMTP là `mailpit:1025`. Mọi cổng host chỉ lắng nghe trên loopback.

## Phát triển

Cần Node.js 22.13 trở lên, Corepack (pnpm 10.15.1 theo `packageManager`), và Rust 1.95 trở lên kèm `rustfmt` và `clippy`.

```sh
corepack enable
pnpm install --frozen-lockfile
docker compose up -d --wait postgres mailpit
cargo run --locked --manifest-path apps/api-rs/Cargo.toml   # API ở cổng 3000
```

Mở terminal khác, chạy `pnpm dev`, rồi vào [http://localhost:5173](http://localhost:5173). Vite chuyển tiếp `/healthz` và `/api/v1` tới cổng 3000, và địa chỉ này đang cố định trong `apps/web/vite.config.ts`. Nếu API không chạy ở 3000 thì sẽ phải sửa file này. Dừng app Compose trước khi chạy API ở cổng 3000.

Biến môi trường của API:

- `DATABASE_URL`: mặc định `postgresql://vietcalendar:vietcalendar@127.0.0.1:5432/vietcalendar`.
- `PORT`, `HOST`: mặc định `3000` và `127.0.0.1`.
- `SEED_DEMO=0`: tắt seed dữ liệu demo.
- `SMTP_HOST`, `SMTP_PORT`, `PUBLIC_URL`: gửi mail và tạo link trong email.

Nếu cổng 5432, 1025 hoặc 8025 trên máy đã bị dịch vụ khác dùng, đặt `POSTGRES_PORT`, `SMTP_PORT`, `MAILPIT_PORT` cho Compose và `DATABASE_URL` cho API.

## Kiểm thử

Chạy từ thư mục gốc:

```sh
pnpm lint
pnpm test
pnpm build
pnpm qa:openapi
```

Kiểm tra Rust, từ thư mục gốc:

```sh
cargo fmt --manifest-path apps/api-rs/Cargo.toml --check
cargo clippy --manifest-path apps/api-rs/Cargo.toml --locked --all-targets -- -D warnings
cargo test --manifest-path apps/api-rs/Cargo.toml --locked
```

Các kiểm thử sau cần stack đang chạy. Đặt `E2E_BASE_URL` và `MAILPIT_URL` nếu không dùng cổng mặc định:

```sh
export E2E_BASE_URL=http://127.0.0.1:3000 MAILPIT_URL=http://127.0.0.1:8025
pnpm qa:contract                               # đối chiếu API với hợp đồng OpenAPI
python3 apps/api-rs/scripts/check-mail.py      # vòng đời lời mời qua Mailpit
python3 apps/api-rs/scripts/check-review.py    # hồi quy từ review backend (cần COMPOSE_PROJECT_NAME nếu dùng -p)
pnpm --filter @vietcalendar/web exec playwright install --with-deps chromium webkit
pnpm --filter @vietcalendar/web e2e            # Playwright: desktop, điện thoại, iPhone WebKit
```

Khi đổi `docs/api-contract.yaml`, chạy `pnpm gen` và commit kết quả trong `packages/shared/src/generated/`. CI kiểm tra lệch. `pnpm --filter @vietcalendar/web screenshots` làm mới ảnh trong `apps/web/screenshots/`.

## Cấu trúc repo

| Đường dẫn                     | Nội dung                                                      |
| ----------------------------- | ------------------------------------------------------------- |
| `apps/web`                    | React 19 và Vite: giao diện, PWA, test Vitest, e2e Playwright |
| `apps/api-rs`                 | API Axum (Rust), migration, `seed.sql`, script kiểm tra       |
| `packages/shared`             | Âm lịch, RRULE, mã sinh từ OpenAPI, fixture dùng chung        |
| `docs/api-contract.yaml`      | Hợp đồng API (OpenAPI)                                        |
| `docs/spec.md`                | Yêu cầu sản phẩm và tiêu chí chấp nhận                        |
| `docs/handoff/`               | Ghi chú bàn giao cho frontend và backend                      |
| `docs/review/`                | Kết quả review web và API Rust                                |
| `docs/gap-google-calendar.md` | Khảo sát khoảng cách với Google Calendar                      |
| `docs/demo-script.md`         | Kịch bản demo 10 phút                                         |
| `qa/final-report.md`          | Báo cáo QA cuối PoC                                           |
| `e2e/`                        | Kiểm tra hợp đồng API                                         |

## Giới hạn và việc còn lại

Đây là bản demo chạy local. Trước khi đưa ra ngoài cần làm thêm:

- **Bảo mật**: chưa có HTTPS và cookie `Secure` (S5 trong `docs/review/api-rs.md`); chưa có giới hạn tần suất cho đăng ký, đăng nhập, đặt lịch và gửi mail (S3); mật khẩu demo công khai.
- **Lịch của người khác**: các lịch cá nhân của người khác hiện kèm tên chủ lịch và mặc định ẩn. Danh sách lịch đồng nghiệp đang hiển thị được lưu theo từng thiết bị, không đồng bộ giữa các máy.
- **Tìm kiếm** mặc định chỉ trong khoảng đang xem.
- **Offline** chỉ đọc; thông báo chỉ hiện khi app đang mở, không có push; cài PWA và thông báo chưa thử trên điện thoại thật.
- **Tích hợp**: chưa có đồng bộ Google hoặc Outlook, CalDAV, link Meet, Zoom, Teams, nhập liệu bằng AI, Zalo hoặc SMS, thanh toán, ứng dụng native (xem mục “Later” trong `docs/spec.md`).
- **Khoảng cách với Google Calendar** còn các mục P1 và P2 trong `docs/gap-google-calendar.md`.

Chi tiết từng lỗi và cách tái hiện nằm trong `docs/review/`, `qa/final-report.md` và `docs/handoff/`.

---

## English

VietCalendar is a PoC calendar for Vietnamese users: lunar dates and recurrence, Vietnamese holidays and compensation days, invitations with RSVP, a scheduling assistant, rooms and equipment, public booking pages, and an installable offline-read PWA.

```sh
docker compose up --build -d --wait     # then open http://localhost:3000
```

Demo accounts: `admin@`, `linh@` or `minh@vietcalendar.local`, password `VietCalendarDemo`. Mailpit is at http://localhost:8025. Development, tests, repository layout and known limits are in the Vietnamese sections above. The 10-minute demo walkthrough is in [docs/demo-script.md](docs/demo-script.md).

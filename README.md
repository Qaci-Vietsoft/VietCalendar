# VietCalendar

Ứng dụng lịch gốc trên máy tính (**desktop**) dành cho hệ sinh thái **F-Eco / VietSoft**: lịch âm Việt Nam, ngày lễ và nghỉ bù, mời họp, tìm giờ đồng nghiệp, đặt phòng họp và làm việc ngoại tuyến. Đây là bản **PoC** (chưa đánh số phiên bản chính thức), giao tiếp với máy chủ Rust Axum + PostgreSQL; ứng dụng web React (`apps/web`) vẫn được duy trì như một bản dựng web phụ.

_VietCalendar is a PoC native Rust + `egui` desktop calendar for the F-Eco / VietSoft ecosystem, backed by a Rust Axum + PostgreSQL server (`apps/api-rs`), with a secondary React/Vite web build (`apps/web`). Short English notes are at the end._

<table>
  <tr>
    <td><img src="apps/desktop/screenshots/week-light.png" alt="Lịch tuần, giao diện sáng" /></td>
    <td><img src="apps/desktop/screenshots/week-dark.png" alt="Lịch tuần, giao diện tối" /></td>
  </tr>
  <tr>
    <td><img src="apps/desktop/screenshots/month-light.png" alt="Lịch tháng, sáng: hiển thị ngày âm lịch" /></td>
    <td><img src="apps/desktop/screenshots/month-dark.png" alt="Lịch tháng, tối" /></td>
  </tr>
  <tr>
    <td><img src="apps/desktop/screenshots/quick-create-light.png" alt="Tạo nhanh sự kiện trên lưới giờ" /></td>
    <td><img src="apps/desktop/screenshots/people-overlay-light.png" alt="Tìm người và so sánh lịch đồng nghiệp" /></td>
  </tr>
  <tr>
    <td colspan="2"><img src="apps/desktop/screenshots/popover-rsvp-light.png" alt="Xem nhanh sự kiện và trả lời lời mời (RSVP)" /></td>
  </tr>
</table>

Đặc tả hành vi, đề xuất thay đổi và kiến trúc nằm trong [openspec/](openspec/) và [docs/roadmap.md](docs/roadmap.md).

## Tính năng chính

- **5 chế độ xem UI v2**: Ngày, Tuần, Tháng, Năm và Lịch biểu với giao diện sáng/tối.
- **Lịch âm và ngày lễ Việt Nam**: quy đổi lịch âm (1900–2099), hiển thị mùng 1, rằm, tháng nhuận (chú thích đầy đủ "âm lịch" khi di chuột và trong chi tiết), lặp lại theo âm lịch (mùng 1, rằm, giỗ, sinh nhật âm), ngày lễ Việt Nam và ngày nghỉ bù/làm bù.
- **Thao tác nhanh trên desktop**: tạo nhanh (`C`, `Enter`), kéo trên lưới để tạo, dời hoặc đổi thời lượng (bám bước 15 phút), hoàn tác (`Ctrl/Cmd+Z`), trình soạn sự kiện đầy đủ (múi giờ IANA theo sự kiện, lặp lại RRULE `this`/`following`/`all`), phím tắt (`?`), hướng dẫn sử dụng ngoại tuyến (`?`) và tour 4 bước.
- **Cộng tác và đặt chỗ**: mời họp nội bộ/ngoài và trả lời RSVP (`Có` / `Không` / `Có thể`, đề xuất giờ khác), **Tìm người** đối chiếu lịch tối đa 5 đồng nghiệp, đặt phòng/thiết bị tránh trùng lịch, chia sẻ lịch, trang đặt lịch hẹn công khai (`/book/{slug}`), nhập/xuất `.ics`.
- **Thông báo và ngoại tuyến**: nhắc lịch gốc trên Windows/macOS/Linux (bấm thông báo để mở sự kiện) và nhắc qua email; bộ nhớ đệm SQLite cục bộ theo tài khoản (`FECO_APP_DATA_DIR`), hàng đợi đồng bộ FIFO, xử lý xung đột `409`, lịch sử phiên bản cục bộ, lưu token trong OS keychain và liên kết sâu `vietcalendar://`.
- **Bản dựng web phụ (`apps/web`)**: ứng dụng React + Vite (PWA) được máy chủ API phục vụ sẵn cho trình duyệt.

## Kiến trúc

- **`apps/desktop`**: Ứng dụng desktop gốc bằng Rust + `egui`/`eframe` (`wgpu`), hỗ trợ Windows, macOS và Linux (phát triển). Đăng nhập qua F-Eco (mã khởi chạy F-Launcher hoặc PKCE trên trình duyệt) hoặc tài khoản dev cục bộ.
- **`crates/vietcal-core` & `crates/vietcal-client`**: Thư viện Rust dùng chung — `vietcal-core` chứa logic thuần (lịch âm 1900–2099, ngày lễ, RRULE, múi giờ/DST, `.ics`) chia sẻ giữa desktop và API; `vietcal-client` là HTTP client định kiểu theo `docs/api-contract.yaml`.
- **`apps/api-rs`**: Máy chủ API Rust Axum + PostgreSQL, xử lý dữ liệu lịch, lời mời/outbox SMTP, nhắc lịch và phục vụ bản dựng tĩnh của `apps/web`.
- **`apps/web`**: Bản dựng web phụ (React 19 + Vite, PWA), dùng chung thư viện TypeScript `packages/shared`.

## Chạy cục bộ

### 1. Khởi chạy máy chủ bằng Docker Compose

Yêu cầu Docker và Docker Compose v2. Lần đầu chạy sẽ build API Rust và bản web tĩnh.

```sh
docker compose up --build -d --wait
```

Nếu các cổng mặc định (`3000`, `5432`, `1025`, `8025`) đang bận, chạy trong một project Compose tách biệt:

```sh
APP_PORT=3211 MAILPIT_PORT=8211 POSTGRES_PORT=5611 SMTP_PORT=1211 \
  PUBLIC_URL=http://127.0.0.1:3211 \
  docker compose -p vietcal-local up --build -d --wait
```

Dừng stack: `docker compose down` (hoặc `docker compose -p vietcal-local down -v` để xóa cả volume PostgreSQL).

### 2. Chạy ứng dụng desktop

Yêu cầu Rust `1.95` trở lên (theo `rust-version` trong `Cargo.toml`):

```sh
cargo run --release -p vietcalendar-desktop
```

- Mặc định ứng dụng kết nối tới `http://127.0.0.1:3000`. Nếu chạy máy chủ ở cổng khác (ví dụ `3211`), đặt biến môi trường:
  ```sh
  VIETCALENDAR_SERVER_URL=http://127.0.0.1:3211 cargo run --release -p vietcalendar-desktop
  ```
- Trên màn hình đăng nhập, nhập email/mật khẩu tài khoản demo bên dưới (chế độ dev nội bộ), hoặc dùng **Đăng nhập với F-Eco** (PKCE qua trình duyệt khi đã cấu hình `FECO_CLIENT_ID`, `FECO_ISSUER_URL`, `FECO_SERVER_URL`; xem thêm [docs/handoff/desktop.md](docs/handoff/desktop.md)).

### 3. Chạy bản web (tùy chọn)

Compose đã phục vụ sẵn bản web tại `http://localhost:3000` (hoặc `PUBLIC_URL` bạn đã chọn). Nếu muốn chạy Vite dev server (yêu cầu Node.js `>=22.13.0` và Corepack / `pnpm@10.15.1`):

```sh
corepack enable
pnpm install --frozen-lockfile
pnpm dev
```

Mở [http://localhost:5173](http://localhost:5173) (Vite chuyển tiếp `/healthz` và `/api/v1` tới `http://127.0.0.1:3000`).

### Tài khoản demo và địa chỉ mặc định

Mật khẩu chung cho cả 3 tài khoản demo: `VietCalendarDemo` (tự động seed khi `SEED_DEMO` khác `0`).

| Email                      | Tên      | Phòng ban | Múi giờ            |
| -------------------------- | -------- | --------- | ------------------ |
| `admin@vietcalendar.local` | Quản trị | Vận hành  | `Asia/Ho_Chi_Minh` |
| `linh@vietcalendar.local`  | Linh     | Vận hành  | `Asia/Ho_Chi_Minh` |
| `minh@vietcalendar.local`  | Minh     | Kỹ thuật  | `America/New_York` |

| Dịch vụ             | Địa chỉ mặc định                                     |
| ------------------- | ---------------------------------------------------- |
| API & Web           | `http://localhost:3000` (`/healthz`, `/book/tu-van`) |
| Mailpit (xem email) | `http://localhost:8025`                              |
| PostgreSQL          | `127.0.0.1:5432` (user/db: `vietcalendar`)           |

## Chạy trong F-Eco / F-Launcher

Tích hợp VietCalendar vào hệ sinh thái F-Eco / F-Launcher nằm trong repo F-Eco tại thư mục `integrations/vietcalendar` (hiện ở nhánh `integrate/vietcalendar`) kèm hướng dẫn `THU-NGHIEM.md` riêng. Việc build VietCalendar từ đó cần **quyền đọc (read access)** tới repo private này (`XyzHuy/vietcalendar`).

Manifest đóng gói nằm tại [apps/desktop/f-app.toml](apps/desktop/f-app.toml) cùng script `apps/desktop/scripts/package-feco.sh`. Việc cập nhật ứng dụng do F-Launcher (TUF) đảm nhiệm; client desktop không có trình tự cập nhật riêng.

## Kiểm thử và CI

Kiểm tra toàn bộ workspace Rust (API, desktop, `vietcal-core`, `vietcal-client`):

```sh
cargo fmt --all --check
cargo clippy --workspace --locked --all-targets -- -D warnings
cargo test --workspace --locked
cargo build --workspace --locked
```

- Test tích hợp F-Eco của API (`apps/api-rs`) với PostgreSQL sử dụng `VIETCAL_TEST_DATABASE_URL`.
- Test E2E của desktop (`tests/client_tests.rs`, `--ignored`) sử dụng `VIETCALENDAR_E2E_URL` trỏ tới một stack Compose tách biệt.

Kiểm tra Node / Web, OpenAPI và OpenSpec (sau `pnpm install --frozen-lockfile`):

```sh
pnpm qa:openapi
pnpm lint
pnpm test
pnpm build
```

Kiểm thử đầu-cuối (E2E) với stack Compose đang chạy (đặt `E2E_BASE_URL` và `MAILPIT_URL` nếu đổi cổng):

```sh
export E2E_BASE_URL=http://127.0.0.1:3000 MAILPIT_URL=http://127.0.0.1:8025
pnpm qa:contract
python3 apps/api-rs/scripts/check-mail.py
python3 apps/api-rs/scripts/check-review.py
pnpm --filter @vietcalendar/web exec playwright install --with-deps chromium webkit
pnpm --filter @vietcalendar/web e2e
```

CI trong [.github/workflows/ci.yml](.github/workflows/ci.yml) chạy 4 job: `rust` (API + PostgreSQL), `desktop` (ma trận `ubuntu-latest`, `windows-latest`, `macos-latest`), `workspace` (OpenAPI, OpenSpec `--strict`, kiểm tra mã sinh `packages/shared/src/generated`, lint/test/build), và `compose` (Mailpit, review regressions, contract, Playwright).

## Cấu trúc repo

| Đường dẫn         | Nội dung                                                                                |
| ----------------- | --------------------------------------------------------------------------------------- |
| `apps/desktop`    | Ứng dụng desktop gốc (Rust + `egui`/`eframe`), F-SDK, SQLite offline, `f-app.toml`      |
| `apps/api-rs`     | Máy chủ API Axum (Rust), migration PostgreSQL, `seed.sql`, script kiểm tra              |
| `apps/web`        | Bản dựng web phụ (React 19 + Vite, PWA), test Vitest và Playwright E2E                  |
| `crates/*`        | `vietcal-core` (logic lịch âm, ngày lễ, RRULE, `.ics`) và `vietcal-client` (API client) |
| `packages/shared` | Thư viện TypeScript (âm lịch, RRULE, mã sinh từ OpenAPI, fixture chung)                 |
| `openspec`        | Đặc tả hành vi hiện tại (`specs/`) và các đề xuất thay đổi (`changes/`)                 |
| `docs`            | Hợp đồng OpenAPI, ADR, lộ trình (`roadmap.md`), tài liệu bàn giao & hướng dẫn           |

## Giới hạn và bước tiếp theo

Theo [docs/roadmap.md](docs/roadmap.md) và [docs/f-eco-alignment.md](docs/f-eco-alignment.md), đây là bản PoC nội bộ nên chưa sẵn sàng cho môi trường production công khai:

- **Bảo mật & phát hành**: chưa có đánh số phiên bản chính thức; mật khẩu demo công khai; cần hoàn thiện cấu hình production (HTTPS/`Secure` cookie, rate limiting, `SEED_DEMO=0`).
- **Wave 1 đang hoàn thiện (`openspec/changes/`)**: `add-feco-sso` (webhook vòng đời user & đa tổ chức), `add-birthdays-canchi` (Can Chi & sinh nhật âm/dương lịch), `add-signed-holiday-source` (gói ngày lễ ký số Ed25519 gồm Tết 2027), `add-vietnamese-name-sort` (sắp xếp theo tên tiếng Việt), `add-invite-approval` (giữ lời mời từ người lạ chờ duyệt), `add-vietmail-bridge`, `add-nl-quick-create` (nhập liệu ngôn ngữ tự nhiên dạng plug-in), `add-feco-integration-package` và `add-device-notifications` (SMTP TLS/Auth & thông báo F-Eco).
- **Wave 2 & giai đoạn sau**: phản hồi iMIP `.ics` qua email, vCard (`.vcf`), đồng bộ danh bạ tổ chức từ F-Eco, đăng ký URL `.ics` ngoài, nhập thời khóa biểu, đồng bộ hai chiều Google/Apple/Outlook, chế độ in, khối giờ OOO/Focus.
- **Ngoài phạm vi VietCalendar (ranh giới bộ VietSoft)**: họp video (thuộc VietMeet; VietCalendar chỉ gắn link) và quản lý công việc (thuộc VietNotion — giao diện việc cần làm từ bản PoC sẽ ẩn/loại bỏ trong hồ sơ F-Eco).

---

## English

VietCalendar is a PoC (unversioned) **native Rust + `egui` desktop calendar** for the **F-Eco / VietSoft** ecosystem (`apps/desktop`, targeting Windows and macOS, with Linux for development). It signs in via F-Eco (F-Launcher launch code or browser PKCE) and talks to a **Rust Axum + PostgreSQL** server (`apps/api-rs`), sharing domain logic through `crates/vietcal-core` and `crates/vietcal-client`. The React/Vite PWA (`apps/web`) remains as a secondary web build.

```sh
# 1. Start the API + PostgreSQL + Mailpit server
docker compose up --build -d --wait

# 2. Run the native desktop client (connects to http://127.0.0.1:3000 by default)
cargo run --release -p vietcalendar-desktop
```

Demo accounts (password `VietCalendarDemo`): `admin@vietcalendar.local`, `linh@vietcalendar.local`, `minh@vietcalendar.local`. Mailpit is at `http://localhost:8025`.

For F-Eco / F-Launcher integration, see `integrations/vietcalendar` (currently on branch `integrate/vietcalendar`) and its `THU-NGHIEM.md` in the F-Eco repository; building VietCalendar there requires read access to this private repo. Architecture, tests, CI matrix, repository layout, and roadmap limits are detailed in the Vietnamese sections above and in [docs/roadmap.md](docs/roadmap.md).

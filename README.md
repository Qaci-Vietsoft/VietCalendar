# VietCalendar

Ứng dụng lịch gốc trên máy tính (**desktop**) dành cho người dùng Việt và hệ sinh thái **F-Eco / VietSoft**: dùng ngay không cần đăng nhập (lưu lịch trên máy), tùy chọn liên kết Google, Microsoft, Apple (CalDAV), link `.ics` và máy chủ Rust Axum + PostgreSQL. Đã đạt mốc **MVP** với bản thử nghiệm đầu tiên **[v0.1.0](https://github.com/Qaci-Vietsoft/VietCalendar/releases/tag/v0.1.0)**.

_VietCalendar is a native Rust + `egui` desktop calendar (MVP test release [v0.1.0](https://github.com/Qaci-Vietsoft/VietCalendar/releases/tag/v0.1.0)) with local-first storage, optional Google/Microsoft/Apple CalDAV/`.ics` sync, and a Rust Axum + PostgreSQL backend (`apps/api-rs`). Short English notes are at the end._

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

## Trạng thái dự án

> Repo theo [quy trình phát triển VietSoft ECO-QT-01 v1.3](docs/quy-trinh/README.md).

- **Đặc tả:** Hoàn thiện theo chuẩn OpenSpec **2.3.0**, gồm **13 nhóm chức năng**, **64 yêu cầu** và **105 kịch bản** (`openspec/specs/`).
- **Phát triển:** Đạt mốc **MVP** với bản phát hành thử nghiệm đầu tiên **[v0.1.0](https://github.com/Qaci-Vietsoft/VietCalendar/releases/tag/v0.1.0)** kèm bộ cài đặt cho Windows, macOS và Linux. Tính năng đã hoàn thiện: dùng không cần đăng nhập, lịch lưu trên máy; liên kết và đồng bộ 2 chiều Google/Microsoft, Apple qua CalDAV, link `.ics` chỉ đọc; xem lịch người khác; lịch âm và ngày lễ Việt Nam; lời mời họp tương thích Gmail, duyệt lời mời người lạ; nhắc lịch. Bộ test Rust toàn workspace chạy **147 bài test** (logic lịch âm, ngày lễ, RRULE, `.ics`, lưu trữ cục bộ, API, client desktop, giao diện); CI trên GitHub Actions đang xanh.
- **Tiếp theo:** Thử nghiệm bản v0.1.0 và ghi nhận phản hồi; kiểm thử Apple Calendar trên macOS; tích hợp F-Eco (VietMail, VietMeet); chuyển từ hạ tầng thử nghiệm sang môi trường production.

## Tính năng chính

- **5 chế độ xem UI v2**: Ngày, Tuần, Tháng, Năm và Lịch biểu với giao diện sáng/tối.
- **Lịch âm và ngày lễ Việt Nam**: quy đổi lịch âm (1900–2099), hiển thị mùng 1, rằm, tháng nhuận (chú thích đầy đủ "âm lịch" khi di chuột và trong chi tiết), lặp lại theo âm lịch (mùng 1, rằm, giỗ, sinh nhật âm), ngày lễ Việt Nam và ngày nghỉ bù/làm bù.
- **Thao tác nhanh trên desktop**: tạo nhanh (`C`, `Enter`), kéo trên lưới để tạo, dời hoặc đổi thời lượng (bám bước 15 phút), hoàn tác (`Ctrl/Cmd+Z`), trình soạn sự kiện đầy đủ (múi giờ IANA theo sự kiện, lặp lại RRULE `this`/`following`/`all`), phím tắt (`?`), hướng dẫn sử dụng ngoại tuyến (`?`) và tour 4 bước.
- **Cộng tác và đặt chỗ**: mời họp nội bộ/ngoài và trả lời RSVP (`Có` / `Không` / `Có thể`, đề xuất giờ khác), **Tìm người** đối chiếu lịch tối đa 5 đồng nghiệp, đặt phòng/thiết bị tránh trùng lịch, chia sẻ lịch, nhập/xuất `.ics`.
- **Thông báo và ngoại tuyến**: nhắc lịch gốc trên Windows/macOS/Linux (bấm thông báo để mở sự kiện) và nhắc qua email; bộ nhớ đệm SQLite cục bộ theo tài khoản (`FECO_APP_DATA_DIR`), hàng đợi đồng bộ FIFO, xử lý xung đột `409`, lịch sử phiên bản cục bộ, lưu token trong OS keychain và liên kết sâu `vietcalendar://`.

## Kiến trúc

- **`apps/desktop`**: Ứng dụng desktop gốc bằng Rust + `egui`/`eframe` (`wgpu`), hỗ trợ Windows, macOS và Linux. Mở trực tiếp lịch trên máy không cần đăng nhập; tùy chọn liên kết Google, Microsoft, Apple (CalDAV), link `.ics` hoặc đăng nhập F-Eco.
- **`crates/vietcal-core` & `crates/vietcal-client`**: Thư viện Rust dùng chung — `vietcal-core` chứa logic thuần (lịch âm 1900–2099, ngày lễ, RRULE, múi giờ/DST, `.ics`) chia sẻ giữa desktop và API; `vietcal-client` là HTTP client định kiểu theo `docs/api-contract.yaml`.
- **`apps/api-rs`**: Máy chủ API Rust Axum + PostgreSQL, xử lý dữ liệu lịch, lời mời/outbox SMTP, nhắc lịch.

## Chạy cục bộ

### 1. Khởi chạy máy chủ bằng Docker Compose

Yêu cầu Docker và Docker Compose v2. Lần đầu chạy sẽ build API Rust.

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
- Ứng dụng mở thẳng lịch lưu trên máy mà không cần đăng nhập. Nếu muốn thử đồng bộ với máy chủ cục bộ, mở menu tài khoản để đăng nhập bằng tài khoản demo bên dưới hoặc **Đăng nhập với F-Eco** (PKCE qua trình duyệt khi đã cấu hình `FECO_CLIENT_ID`, `FECO_ISSUER_URL`, `FECO_SERVER_URL`; xem thêm [docs/handoff/desktop.md](docs/handoff/desktop.md)).

### Tài khoản demo và địa chỉ mặc định

Mật khẩu chung cho cả 3 tài khoản demo: `VietCalendarDemo` (tự động seed khi `SEED_DEMO` khác `0`).

| Email                      | Tên      | Phòng ban | Múi giờ            |
| -------------------------- | -------- | --------- | ------------------ |
| `admin@vietcalendar.local` | Quản trị | Vận hành  | `Asia/Ho_Chi_Minh` |
| `linh@vietcalendar.local`  | Linh     | Vận hành  | `Asia/Ho_Chi_Minh` |
| `minh@vietcalendar.local`  | Minh     | Kỹ thuật  | `America/New_York` |

| Dịch vụ             | Địa chỉ mặc định                                     |
| ------------------- | ---------------------------------------------------- |
| API                | `http://localhost:3000` (`/healthz`, `/api/v1`)       |
| Mailpit (xem email) | `http://localhost:8025`                              |
| PostgreSQL          | `127.0.0.1:5432` (user/db: `vietcalendar`)           |

### SMTP cho môi trường thật

Cấu hình các biến môi trường cho tiến trình API. `SMTP_SECURITY=starttls` (mặc định, cổng 587) yêu cầu nâng cấp TLS trước khi đăng nhập. Chọn `SMTP_SECURITY=tls` để dùng TLS ngay khi kết nối (cổng 465). Đặt `SMTP_HOST`, `SMTP_USER`, `SMTP_PASS` và địa chỉ gửi đã được nhà cung cấp xác thực trong `SMTP_FROM`. Có thể đặt `SMTP_PORT` khi nhà cung cấp dùng cổng khác. Cấp mật khẩu qua cấu hình bí mật của môi trường chạy.

Máy chủ thử lại lỗi tạm thời với thời gian chờ tăng dần, tối đa `SMTP_MAX_ATTEMPTS` lần (mặc định 6). Lỗi vĩnh viễn và thư hết số lần thử được giữ trong outbox cùng mã lỗi. Docker Compose cục bộ dùng `SMTP_SECURITY=plain` với Mailpit.

## Chạy trong F-Eco / F-Launcher

Tích hợp VietCalendar vào hệ sinh thái F-Eco / F-Launcher nằm trong repo F-Eco tại thư mục `integrations/vietcalendar` (hiện ở nhánh `integrate/vietcalendar`) kèm hướng dẫn `THU-NGHIEM.md` riêng, sử dụng mã nguồn từ repo công khai `Qaci-Vietsoft/VietCalendar`.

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

Kiểm tra OpenAPI và OpenSpec **2.3.0** (yêu cầu Node.js 22 và npm):

```sh
npm ci
npm run qa:openapi
OPENSPEC_TELEMETRY=0 npm run qa:openspec
```

Kiểm thử đầu-cuối (E2E) với stack Compose đang chạy (đặt `E2E_BASE_URL` và `MAILPIT_URL` nếu đổi cổng):

```sh
export E2E_BASE_URL=http://127.0.0.1:3000 MAILPIT_URL=http://127.0.0.1:8025
npm run qa:contract
python3 apps/api-rs/scripts/check-mail.py
python3 apps/api-rs/scripts/check-review.py
```

CI trong [.github/workflows/ci.yml](.github/workflows/ci.yml) dùng runner GitHub-hosted. Các job desktop chạy trên `ubuntu-latest`, `windows-latest` và `macos-latest` khi PR đổi mã desktop hay thư viện dùng chung, khi PR có nhãn `full-ci`, khi push vào `main`, theo lịch chạy đêm hoặc khi chạy thủ công. Job `ci-ok` tổng hợp kết quả kiểm tra.

Job `coverage` chạy bộ test Rust toàn workspace với PostgreSQL và in bảng `cargo llvm-cov` trong log và phần tóm tắt của GitHub Actions. Độ phủ dòng toàn workspace hiện đạt **71,48%** (11.442/16.007 dòng đo được, bỏ qua mã vendor và tệp test riêng), vượt mục tiêu **≥ 70%** của VietSoft. CI báo cáo số liệu độ phủ này trong phần tóm tắt của mỗi lượt chạy.

[Bảng truy vết kiểm thử](docs/truy-vet-kiem-thu.md) dẫn tới các test hiện có và ghi phần còn thiếu theo từng kịch bản. CI build và chạy bộ test tự động trên Windows/macOS. Cài mới gói phát hành, chạy ứng dụng qua F-Launcher và xác minh độc lập trên bản build vẫn là các bước riêng trước khi nộp bản phát hành.

## Cấu trúc repo

| Đường dẫn         | Nội dung                                                                                |
| ----------------- | --------------------------------------------------------------------------------------- |
| `apps/desktop`    | Ứng dụng desktop gốc (Rust + `egui`/`eframe`), F-SDK, SQLite offline, `f-app.toml`      |
| `apps/api-rs`     | Máy chủ API Axum (Rust), migration PostgreSQL, `seed.sql`, script kiểm tra              |
| `crates/*`        | `vietcal-core` (logic lịch âm, ngày lễ, RRULE, `.ics`) và `vietcal-client` (API client) |
| `openspec`        | Đặc tả hành vi hiện tại (`specs/`) và các đề xuất thay đổi (`changes/`)                 |
| `docs`            | Hợp đồng OpenAPI, ADR, lộ trình (`roadmap.md`), tài liệu bàn giao & hướng dẫn           |

## Giới hạn và bước tiếp theo

Bản phát hành thử nghiệm `v0.1.0` dùng hạ tầng thử nghiệm với dữ liệu demo khi bật máy chủ cục bộ. Trước khi chuyển sang production, tắt dữ liệu demo (`SEED_DEMO=0`), cấu hình HTTPS và giới hạn tần suất cho API.

Các hạng mục tiếp theo gồm kiểm thử Apple Calendar trên macOS, tích hợp F-Eco (VietMail, VietMeet) và chuyển sang hạ tầng production theo [lộ trình](docs/roadmap.md).

---

## English

VietCalendar is an MVP test release ([v0.1.0](https://github.com/Qaci-Vietsoft/VietCalendar/releases/tag/v0.1.0)) **native Rust + `egui` desktop calendar** for Vietnamese users and the **F-Eco / VietSoft** ecosystem (`apps/desktop`, targeting Windows, macOS, and Linux). It works local-first without sign-in and optionally syncs with Google, Microsoft, Apple CalDAV, read-only `.ics` feeds, or a **Rust Axum + PostgreSQL** server (`apps/api-rs`), sharing domain logic through `crates/vietcal-core` and `crates/vietcal-client`.

```sh
# 1. Start the API + PostgreSQL + Mailpit server
docker compose up --build -d --wait

# 2. Run the native desktop client (connects to http://127.0.0.1:3000 by default)
cargo run --release -p vietcalendar-desktop
```

Demo accounts (password `VietCalendarDemo`): `admin@vietcalendar.local`, `linh@vietcalendar.local`, `minh@vietcalendar.local`. Mailpit is at `http://localhost:8025`.

For F-Eco / F-Launcher integration, see `integrations/vietcalendar` (currently on branch `integrate/vietcalendar`) and its `THU-NGHIEM.md` in the F-Eco repository, which builds from this public `Qaci-Vietsoft/VietCalendar` repository. Architecture, tests, CI matrix, repository layout, and roadmap limits are detailed in the Vietnamese sections above and in [docs/roadmap.md](docs/roadmap.md).

For the MVP test deployment setup, see [deploy/test/README.md](deploy/test/README.md).

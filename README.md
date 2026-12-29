# VietCalendar

Ứng dụng lịch gốc trên máy tính (**desktop**) dành cho người dùng Việt và hệ sinh thái **F-Eco / VietSoft**: dùng ngay không cần đăng nhập (lưu lịch trên máy), tùy chọn liên kết Google, Microsoft, Apple (CalDAV), link `.ics`. Ứng dụng phát hành không kèm địa chỉ máy chủ nào; máy chủ Rust Axum + PostgreSQL trong repo chỉ là tùy chọn khi tự vận hành. Đã đạt mốc **MVP** với bản thử nghiệm hiện tại **[v0.1.4](https://github.com/Qaci-Vietsoft/VietCalendar/releases/tag/v0.1.4)**.

_VietCalendar is a native Rust + `egui` desktop calendar (current MVP test release [v0.1.4](https://github.com/Qaci-Vietsoft/VietCalendar/releases/tag/v0.1.4)) with local-first storage and optional Google/Microsoft/Apple CalDAV/`.ics` sync. The app has no built-in server; the Rust Axum + PostgreSQL backend (`apps/api-rs`) is optional and self-hosted. Short English notes are at the end._

<table>
  <tr>
    <td><img src="apps/desktop/screenshots/week-light.png" alt="Lịch tuần, giao diện sáng, với lịch thu nhỏ và thanh bên Lịch của tôi" /></td>
    <td><img src="apps/desktop/screenshots/week-dark.png" alt="Lịch tuần, giao diện tối" /></td>
  </tr>
  <tr>
    <td><img src="apps/desktop/screenshots/month-light.png" alt="Lịch tháng, giao diện sáng, hiển thị ngày âm lịch mọi ngày và ngày lễ" /></td>
    <td><img src="apps/desktop/screenshots/month-dark.png" alt="Lịch tháng, giao diện tối, hiển thị ngày âm lịch mọi ngày" /></td>
  </tr>
  <tr>
    <td><img src="apps/desktop/screenshots/sidebar-accounts.png" alt="Thanh bên: lịch thu nhỏ, Lịch của tôi nhóm theo tài khoản Google và Microsoft, nút + Thêm lịch và mục Lịch người khác" /></td>
    <td><img src="apps/desktop/screenshots/add-calendar-chooser.png" alt="Hộp chọn + Thêm lịch với biểu tượng Google, Microsoft, Apple và Khác (.ics)" /></td>
  </tr>
  <tr>
    <td><img src="apps/desktop/screenshots/org-sidebar-search.png" alt="Tìm người trong thanh bên với kết quả nhóm theo Google Workspace và Microsoft 365, nút Thêm và Họp với…" /></td>
    <td><img src="apps/desktop/screenshots/org-meeting-dialog.png" alt="Hộp thoại Họp với… hiển thị khung giờ bận của từng khách mời và gợi ý giờ rảnh chung" /></td>
  </tr>
  <tr>
    <td colspan="2"><img src="apps/desktop/screenshots/event-dialog-calendar-picker.png" alt="Hộp thoại tạo sự kiện với danh sách chọn Lịch nhóm theo tài khoản, lịch chỉ đọc bị khóa" /></td>
  </tr>
</table>

_Ảnh chụp từ bản build release với dữ liệu mẫu (tài khoản và đồng nghiệp trong ảnh là dữ liệu thử nghiệm, không phải tài khoản thật)._

## Cài đặt bản v0.1.4

Tải bộ cài từ trang [v0.1.4](https://github.com/Qaci-Vietsoft/VietCalendar/releases/tag/v0.1.4):

| Hệ điều hành | Tệp tải về |
| ------------ | ---------- |
| Windows (x64) | [VietCalendar-windows-x64.exe](https://github.com/Qaci-Vietsoft/VietCalendar/releases/download/v0.1.4/VietCalendar-windows-x64.exe) |
| macOS (Apple Silicon) | [VietCalendar-macos-arm64.dmg](https://github.com/Qaci-Vietsoft/VietCalendar/releases/download/v0.1.4/VietCalendar-macos-arm64.dmg) |
| Linux (x64, Debian/Ubuntu) | [VietCalendar-linux-x64.deb](https://github.com/Qaci-Vietsoft/VietCalendar/releases/download/v0.1.4/VietCalendar-linux-x64.deb) |

- **Windows:** bộ cài chưa được ký số nên SmartScreen có thể hiện "Windows protected your PC". Bấm **More info**, rồi **Run anyway**.
- **macOS:** ứng dụng chưa được Apple công chứng. Mở tệp `.dmg`, kéo VietCalendar vào Applications, rồi bấm chuột phải vào ứng dụng và chọn **Open** (hoặc vào **System Settings → Privacy & Security** và bấm **Open Anyway** sau lần mở đầu tiên bị chặn).
- **Linux:** cài bằng `sudo apt install ./VietCalendar-linux-x64.deb`.
- **Dùng ngay, không cần tài khoản:** lịch được lưu trên máy bạn. Liên kết Google, Microsoft, Apple hay `.ics` là tùy chọn qua nút **+ Thêm lịch**.
- **Đăng nhập Google trong giai đoạn thử nghiệm:** ứng dụng Google đang ở chế độ Testing, chỉ các tài khoản nằm trong danh sách người dùng thử mới đăng nhập được. Nếu Google chặn đăng nhập, hãy nhờ người phụ trách thêm email của bạn vào danh sách.

Đặc tả hành vi, đề xuất thay đổi và kiến trúc nằm trong [openspec/](openspec/) và [docs/roadmap.md](docs/roadmap.md).

## Trạng thái dự án

> Repo theo [quy trình phát triển VietSoft ECO-QT-01 v1.3](docs/quy-trinh/README.md).

- **Đặc tả:** Hoàn thiện theo chuẩn OpenSpec **2.3.0**, gồm **13 nhóm chức năng**, **89 yêu cầu** và **182 kịch bản** (`openspec/specs/`).
- **Phát triển:** Bản thử nghiệm **[v0.1.4](https://github.com/Qaci-Vietsoft/VietCalendar/releases/tag/v0.1.4)** kèm bộ cài đặt cho Windows, macOS và Linux chạy hoàn toàn không cần máy chủ VietCalendar: danh bạ, sinh nhật và giờ làm việc nằm trên máy; mời khách và trả lời lời mời đi qua chính tài khoản Google hoặc Microsoft bạn đã liên kết. Dữ liệu của v0.1.3 được giữ nguyên khi nâng cấp. Bộ test Rust toàn workspace có **281 bài test pass** (0 lỗi, 8 bài `--ignored` cần môi trường riêng), gồm logic lịch âm, ngày lễ, RRULE, `.ics`, lưu trữ cục bộ, API, client desktop và giao diện.
- **Tiếp theo:** Workspace chung VietSoft cùng VietMail/V-Eco; kiểm thử Apple Calendar trên macOS; chuyển sang môi trường production.

## Tính năng chính

- **Dùng ngay, không cần đăng nhập**: mở ứng dụng là có lịch **Cá nhân** lưu trên máy (SQLite cục bộ), xem và sửa được cả khi ngoại tuyến.
- **Thanh bên Lịch của tôi / Lịch người khác**: lịch nhóm theo tài khoản, mỗi lịch có ô chọn để ẩn hoặc hiện trên lưới, đổi màu từng lịch. Dùng **Tìm người** để thêm lịch đồng nghiệp qua tài khoản công ty Google Workspace hoặc Microsoft 365.
- **Thêm lịch bằng một lần đăng nhập**: **+ Thêm lịch** cho **Google** và **Microsoft (Outlook)** đăng nhập qua trình duyệt; **Apple (iCloud)** qua CalDAV (trên macOS dùng Lịch của máy, trên Windows/Linux dùng mật khẩu riêng cho ứng dụng); **Khác** dán liên kết `.ics` (chỉ đọc, có biểu tượng khóa). Token và mật khẩu lưu trong kho khóa của hệ điều hành.
- **Đồng bộ 2 chiều**: sự kiện tạo hoặc sửa ở lịch Google, Microsoft, Apple được ghi ngược lên nơi gốc. Khi chưa gửi được, thay đổi vẫn được giữ trên máy với nhãn **chưa đồng bộ** và nút **Thử lại ngay**. Trong hộp tạo sự kiện, ô **Lịch** nhóm theo tài khoản; lịch chỉ đọc bị khóa.
- **Các chế độ xem**: Ngày, Tuần, Tháng, Năm và Lịch biểu, giao diện sáng/tối. Bấm một ngày trong chế độ Tháng để mở chế độ Ngày của ngày đó.
- **Lịch âm và ngày lễ Việt Nam**: quy đổi lịch âm (1900–2099), nút bật/tắt hiển thị ngày âm cho mọi ngày (làm nổi bật mùng 1 và rằm) kèm tháng nhuận, lặp lại theo âm lịch (mùng 1, rằm, giỗ, sinh nhật âm), ngày lễ Việt Nam và ngày nghỉ bù/làm bù.
- **Thao tác nhanh**: tạo nhanh (`C`, `Enter`, có cả nhập theo câu tiếng Việt), kéo trên lưới để tạo, dời hoặc đổi thời lượng (bám bước 15 phút), hoàn tác (`Ctrl/Cmd+Z`), trình soạn sự kiện đầy đủ (múi giờ IANA, lặp lại RRULE `this`/`following`/`all`), nhập/xuất `.ics`, phím tắt (`?`), hướng dẫn sử dụng ngoại tuyến và tour 4 bước lần đầu mở ứng dụng.
- **Mời khách qua tài khoản của bạn**: trên lịch **Google** hoặc **Outlook** đã liên kết, thêm khách từ danh bạ, thư mục công ty hoặc bằng email; Google hoặc Microsoft gửi lời mời, cập nhật và thư hủy. Xem câu trả lời của khách và trả lời **Có**, **Không**, **Có thể** ngay trong chi tiết sự kiện.
- **Tìm giờ chung**: gợi ý giờ trống trong giờ làm việc, tránh giờ bận trên các lịch của bạn (kể cả lịch đang ẩn) và giờ bận của đồng nghiệp mà tài khoản công ty cho phép đọc.
- **Danh bạ và sinh nhật**: nút **Danh bạ** ở thanh bên lưu liên hệ trên máy; sinh nhật dương lịch hoặc âm lịch hiện mỗi năm trên lớp **Sinh nhật**, và liên hệ được gợi ý khi thêm khách.
- **Giờ làm việc**: đặt ngày và giờ trong **Cài đặt** (mặc định T2–T6, 08:00–17:00); chế độ Ngày và Tuần tô mờ phần ngoài giờ.
- **Nhắc lịch**: thông báo gốc trên Windows/macOS/Linux (bấm thông báo để mở sự kiện); liên kết sâu `vietcalendar://` mở thẳng sự kiện. Lịch Google có thêm lựa chọn nhắc qua email, do Google gửi.

## Kiến trúc

- **`apps/desktop`**: Ứng dụng desktop gốc bằng Rust + `egui`/`eframe` (`wgpu`), hỗ trợ Windows, macOS và Linux. Mở trực tiếp lịch trên máy không cần đăng nhập; tùy chọn liên kết Google, Microsoft, Apple (CalDAV) hoặc link `.ics`.
- **`crates/vietcal-core` & `crates/vietcal-client`**: Thư viện Rust dùng chung — `vietcal-core` chứa logic thuần (lịch âm 1900–2099, ngày lễ, RRULE, múi giờ/DST, `.ics`) chia sẻ giữa desktop và API; `vietcal-client` là HTTP client định kiểu theo `docs/api-contract.yaml`.
- **`apps/api-rs`**: Máy chủ API Rust Axum + PostgreSQL, xử lý dữ liệu lịch, lời mời và hàng đợi gửi thư (Mailjet hoặc SMTP), nhắc lịch.

## Máy chủ

- **Bản phát hành không dùng máy chủ VietCalendar:** không có địa chỉ dựng sẵn và không gọi máy chủ VietCalendar nào. Lịch, danh bạ, sinh nhật, giờ làm việc nằm trên máy; Google, Microsoft, Apple và `.ics` kết nối thẳng tới nhà cung cấp. Vì vậy bản phát hành không có đăng nhập V-Eco, chia sẻ lịch, đặt phòng họp hay lời mời do máy chủ gửi.
- **Dành cho nhà phát triển:** mã máy chủ (`apps/api-rs`) vẫn nằm trong repo. Các chức năng trên chỉ hiện khi bạn tự vận hành máy chủ đó và đặt `VIETCALENDAR_SERVER_URL`, hoặc khi máy đã lưu một địa chỉ riêng khác địa chỉ mặc định cũ và máy chủ thử nghiệm đã ngừng ([deploy/test/README.md](deploy/test/README.md)).
- **Phát triển cục bộ:** Docker Compose dựng API + PostgreSQL + Mailpit (xem thư thử) như bên dưới.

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

- Mặc định ứng dụng không kết nối máy chủ nào. Để dùng máy chủ cục bộ, đặt địa chỉ bằng biến môi trường (đổi cổng nếu cần, ví dụ `3211`):
  ```sh
  VIETCALENDAR_SERVER_URL=http://127.0.0.1:3211 cargo run --release -p vietcalendar-desktop
  ```
- Ứng dụng mở thẳng lịch lưu trên máy mà không cần đăng nhập. Khi đã cấu hình máy chủ cục bộ, bấm **Đăng nhập V-Eco** ở cuối thanh bên rồi mở **Nâng cao · Máy chủ và mật khẩu** để dùng tài khoản demo bên dưới, hoặc dùng nút **Đăng nhập V-Eco** (PKCE qua trình duyệt khi đã cấu hình `FECO_CLIENT_ID`, `FECO_ISSUER_URL`, `FECO_SERVER_URL`; xem thêm [docs/handoff/desktop.md](docs/handoff/desktop.md)).
- Mặc định ứng dụng ưu tiên GPU tích hợp (`PowerPreference::LowPower`) để tránh đánh thức card đồ họa rời trên laptop (đặc biệt trên Windows). Nếu muốn dùng GPU hiệu năng cao, đặt `VIETCAL_GPU=high` (hoặc `WGPU_POWER_PREF=high`).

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

### SMTP cho máy chủ tự vận hành

Chỉ cần khi chạy cục bộ hoặc tự vận hành máy chủ với `MAIL_TRANSPORT=smtp`; cấu hình gửi qua Mailjet xem [deploy/test/README.md](deploy/test/README.md). Đặt `SMTP_HOST`, `SMTP_USER`, `SMTP_PASS` và địa chỉ gửi đã được nhà cung cấp xác thực trong `SMTP_FROM`; có thể đặt `SMTP_PORT`. `SMTP_SECURITY=starttls` (mặc định, cổng 587) yêu cầu nâng cấp TLS trước khi đăng nhập; `SMTP_SECURITY=tls` dùng TLS ngay khi kết nối (cổng 465). Cấp mật khẩu qua cấu hình bí mật của môi trường chạy.

Máy chủ thử lại lỗi tạm thời với thời gian chờ tăng dần, tối đa `SMTP_MAX_ATTEMPTS` lần (mặc định 6). Lỗi vĩnh viễn và thư hết số lần thử được giữ trong outbox cùng mã lỗi. Docker Compose cục bộ dùng `SMTP_SECURITY=plain` với Mailpit.

## Chạy trong V-Eco / V-Launcher

Tích hợp VietCalendar vào hệ sinh thái V-Eco / V-Launcher nằm trong repo V-Eco tại thư mục `integrations/vietcalendar` (hiện ở nhánh `integrate/vietcalendar`) kèm hướng dẫn `THU-NGHIEM.md` riêng, sử dụng mã nguồn từ repo công khai `Qaci-Vietsoft/VietCalendar`.

Manifest đóng gói nằm tại [apps/desktop/f-app.toml](apps/desktop/f-app.toml) cùng script `apps/desktop/scripts/package-feco.sh`. Việc cập nhật ứng dụng do V-Launcher (TUF) đảm nhiệm; client desktop không có trình tự cập nhật riêng.

Khi đăng bản phát hành lên cửa hàng V-Eco, dùng tệp ZIP tương ứng và đặt `entry` theo đường dẫn tính từ thư mục gốc của ZIP. Tên tệp có dạng `<app-id>-<version>-<platform>.zip`, với `id` và `version` lấy từ manifest.

| Nền tảng | Tệp ZIP | `entry` |
| --- | --- | --- |
| Windows x64 | `vietcalendar-<version>-windows-x64.zip` | `vietcalendar-desktop.exe` |
| macOS arm64 | `vietcalendar-<version>-macos-arm64.zip` | `VietCalendar.app/Contents/MacOS/vietcalendar-desktop` |
| Linux x64 | `vietcalendar-<version>-linux-x64.zip` | `vietcalendar-desktop` |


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

Job `coverage` chạy bộ test Rust toàn workspace với PostgreSQL và in bảng `cargo llvm-cov` trong log và phần tóm tắt của GitHub Actions để theo dõi độ phủ.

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

- Bản `v0.1.4` là **bản thử nghiệm**, chưa phải production. Bộ cài chưa được ký số (Windows) hay công chứng (macOS), nên hệ điều hành cảnh báo ở lần mở đầu tiên.
- Đăng nhập Google đang ở chế độ Testing: chỉ người dùng thử được thêm vào danh sách mới đăng nhập được.
- Mời khách cần lịch Google hoặc Outlook; lịch trên máy, Apple và `.ics` không mời được. Với chuỗi lặp có khách, một số thay đổi cho riêng một lần chưa làm được, ứng dụng báo rõ khi bấm lưu. Chưa đề xuất được giờ khác khi trả lời lời mời.
- Phần mời khách mới được kiểm thử tự động với máy chủ giả lập Google và Microsoft, chưa xác minh trên tài khoản thật.
- Chia sẻ lịch, đặt phòng họp và đăng nhập V-Eco không có trong bản phát hành. **Tìm người** cần tài khoản công ty Google Workspace hoặc Microsoft 365.
- Trước khi chuyển sang production: tắt dữ liệu demo (`SEED_DEMO=0`), cấu hình HTTPS và giới hạn tần suất cho API.

Không gian làm việc chung của VietSoft cùng VietMail và V-Eco là kế hoạch do nhóm ngoài VietCalendar phụ trách. Các hạng mục tiếp theo gồm kiểm thử Apple Calendar trên macOS, tích hợp V-Launcher, kết nối workspace chung VietSoft sau này và chuyển sang hạ tầng production theo [lộ trình](docs/roadmap.md).

---

## English

VietCalendar is a **native Rust + `egui` desktop calendar** for Vietnamese users and the **F-Eco / VietSoft** ecosystem (`apps/desktop`, for Windows, macOS, and Linux). This is the MVP **test release** [v0.1.4](https://github.com/Qaci-Vietsoft/VietCalendar/releases/tag/v0.1.4), not production. It works local-first with no sign-in: your calendar is stored on the device. Optional sign-in adds Google and Microsoft calendars (two-way sync), Apple via CalDAV, and read-only `.ics` feeds. It also shows lunar dates and Vietnamese holidays, keeps contacts, solar and lunar birthdays and working hours on the device, and suggests free time inside those hours. On a linked Google or Outlook calendar you can invite guests, see their answers and reply to invitations; Google or Microsoft sends the messages. This part is tested against mock provider servers, not yet with live accounts. The released app uses no VietCalendar server, so it has no V-Eco sign-in, calendar sharing, room booking or server invitations. People search requires a company Google Workspace or Microsoft 365 account. Domain logic is shared through `crates/vietcal-core` and `crates/vietcal-client`.

**Install:** download the [Windows `.exe`](https://github.com/Qaci-Vietsoft/VietCalendar/releases/download/v0.1.4/VietCalendar-windows-x64.exe), [macOS Apple Silicon `.dmg`](https://github.com/Qaci-Vietsoft/VietCalendar/releases/download/v0.1.4/VietCalendar-macos-arm64.dmg), or [Linux `.deb`](https://github.com/Qaci-Vietsoft/VietCalendar/releases/download/v0.1.4/VietCalendar-linux-x64.deb). The installers are unsigned: on Windows choose **More info → Run anyway**; on macOS right-click the app and choose **Open**, or allow it in **System Settings → Privacy & Security**. During testing, Google sign-in works only for accounts on the OAuth test-user list.

**Servers:** the released app needs none and calls none. The optional **Rust Axum + PostgreSQL** server (`apps/api-rs`) stays in the repository for developers; its features appear only when `VIETCALENDAR_SERVER_URL` or a saved address other than the former default and the retired test server points at one you run. Docker Compose runs the API, PostgreSQL, and Mailpit locally:

```sh
# 1. Start the API + PostgreSQL + Mailpit server
docker compose up --build -d --wait

# 2. Run the native desktop client against the local server
VIETCALENDAR_SERVER_URL=http://127.0.0.1:3000 cargo run --release -p vietcalendar-desktop
```

Demo accounts for the local stack only (password `VietCalendarDemo`): `admin@vietcalendar.local`, `linh@vietcalendar.local`, `minh@vietcalendar.local`. Mailpit is at `http://localhost:8025`. `SMTP_*` variables apply only to local or self-hosted servers using `MAIL_TRANSPORT=smtp`.

For V-Eco / V-Launcher integration, see `integrations/vietcalendar` (currently on branch `integrate/vietcalendar`) and its `THU-NGHIEM.md` in the V-Eco repository, which builds from this public `Qaci-Vietsoft/VietCalendar` repository. Architecture, tests, CI matrix, repository layout, and roadmap limits are detailed in the Vietnamese sections above and in [docs/roadmap.md](docs/roadmap.md).

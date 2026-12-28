# Desktop Handoff (D1–D4 Complete)

Milestones D1, D2, D3, and D4 (`add-egui-desktop-client` + `add-device-notifications`) are complete in `apps/desktop`. This note covers the crate layout, data/auth/offline flow, UI parity, tests, packaging, and local E2E setup.

## 1. Crate & Module Layout (`apps/desktop`)

- `src/main.rs`: `eframe::run_native` entry point (`1280x800`, min `720x480`), starts `VietCalendarApp::default()` (live mode).
- `src/lib.rs`: Exports modules for binary and integration tests.
- `src/app.rs`: `VietCalendarApp` state, `tokio` multi-thread runtime owner, `AuthUiState`, keyboard shortcuts (`c, t, n/p, j/k, d/w/m/y/a, /, Esc, ?, L`, `Ctrl/Cmd+Z`), undo stack + `"Hoàn tác"` snackbar, header/sidebar/canvas/popover/editor orchestration.
- `src/auth.rs`: Startup auth (`FECO_LAUNCH_CODE` -> keychain refresh token -> Sign-in UI), browser PKCE (`fsdk::login_with_browser`), dev email/password fallback (`Client::login`), `TokenStore` trait (`KeyringTokenStore` via `keyring` crate, `InMemoryTokenStore` for tests).
- `src/cache.rs`: Per-account SQLite `OfflineStore` under `FECO_APP_DATA_DIR/accounts/<fnv1a-hash>/cache.db` (fallback to OS data dir), wiped on logout; caches calendars/occurrences/events, queues offline mutations FIFO (`pending_mutations`), and stores up to 20 local revisions per event (`event_history`).
- `src/data.rs`: `CalendarSource` trait, `VietCalClientSource` (online + offline fallback + FIFO replay + `409 Conflict` resolution), `InMemoryFixtureSource`.
- `src/lunar.rs`: `LunarDate`, `LunarDisplayMode`, and `solar_to_lunar` backed by `vietcal_core::lunar::solar_to_lunar`.
- `src/people.rs`: Vietnamese diacritic-insensitive matching (`fold_vi`, `matches_vi`), 5-person colleague palette (`person_color`), interval subtraction (`subtract_intervals`), and per-user `people-<id>.txt` persistence.
- `src/notifications.rs`: Pure `compute_due_alarms` reminder scheduler, `AlarmManager`, `OsNotificationBackend` (`notify-rust` on Windows/macOS/Linux with click-to-focus), and `RecordingNotificationBackend` for unit tests.
- `src/theme.rs`: `ThemeMode`, `ThemeTokens` (UI v2 light/dark + 6 event colours), WCAG 4.5:1 `chip_text_color`, `apply_theme`.
- `src/fonts.rs`: OS Vietnamese font probing (`Segoe UI`, `Arial`, `Noto Sans`, `DejaVu Sans`, `Liberation Sans`, or `VIETCALENDAR_FONT`) and `MissingGlyphPolicy::Tofu` so arbitrary server emoji never panics in debug/test builds.
- `src/icons.rs`: 20px vector outline icons (`1.7px` stroke) + `icon_button` with AccessKit `Role::Button` labels.
- `src/widgets/mod.rs`: 64px header (view dropdown, moon toggle, Bell invitation list, `?` help menu, settings with notifications/ICS/theme/lunar/server URL/sign-out) and 256px collapsible sidebar (`+ Tạo` quick-create, mini-month with lunar Option A, `Tìm người` colleague search & up-to-5-person list, calendar group checkboxes).
- `src/widgets/d3.rs`: `.ics` import/export dialog (`rfd` file dialogs + test overrides) and Bell `Lời mời & Thông báo` panel with quick RSVP.
- `src/widgets/popovers.rs`: Anchored 400px `QuickCreate` popover (160ms animation, auto-focused title, type tabs, `Enter` saves, `Esc` cancels, `"Thêm tùy chọn"`), `EventPopover` (`Sửa`/`Xóa`/`Đóng`, full lunar date, organizer guest response list, RSVP `Có`/`Không`/`Có thể` + note + `"Đề xuất giờ khác"`), and `ScopeDialog` (`this`/`following`/`all`).
- `src/widgets/editor.rs`: Full event editor modal (title, all-day, date/time, per-event IANA timezone, guest autocomplete with Vietnamese-name-aware matching, `"Tìm giờ chung"` slot suggestions, room/resource picker with conflict warnings, reminders, calendar, Solar RRULE presets + Lunar monthly/yearly recurrence for rằm/mùng 1/giỗ + custom RRULE).
- `src/widgets/help.rs`: `?` help menu, `Shortcuts` dialog, 4-step `Tour` overlay (persisted in `desktop-prefs.txt`), and offline searchable Vietnamese `Manual` embedding `apps/desktop/assets/help/*.md`.
- `src/views/`: `mod.rs` (overlap column layout, `dd/mm/yyyy`, Monday-first helpers), `time_grid.rs` (Day & Week + 15-min snap drag-to-create/move/resize, lifted chip + ghost with live time label, instant outlined draft block), `month.rs`, `agenda.rs`, `year.rs`.
- `f-app.toml`, `LICENSE`, `assets/vietcalendar-icon.{svg,png}`, `scripts/package-feco.sh`: F-Eco manifest (`productivity` category, `windows-x64` / `macos-arm64` / `macos-x64`), 128x128 PNG + SVG app icon, and release build + `f-dev validate`/`pack` script (no built-in self-updater).
- `vendor/fsdk/`: Vendored `sdk/rust` from `thanhlnt3/f-ecosystem-software` (`MIT OR Apache-2.0`, see `vendor/fsdk/NOTICE` for pinned commit). To update: fetch `sdk/rust/src/lib.rs` at the target commit, update `vendor/fsdk/Cargo.toml` if deps changed, update `NOTICE`, and run `cargo check --workspace --tests` to refresh `Cargo.lock`.

## 2. Data & Auth Flow

1. **Startup:** `VietCalendarApp::live()` spawns `spawn_startup_auth`:
   - If `FECO_LAUNCH_CODE` is set -> `fsdk::session_from_launch`.
   - Else if `KeyringTokenStore` has a refresh token and `FECO_*` env is set -> `fsdk::Session::resume`.
   - Else shows the Vietnamese Sign-in screen (configurable `Máy chủ` URL from `VIETCALENDAR_SERVER_URL` or a saved setting; there is no built-in server).
2. **F-Eco -> VietCalendar exchange:** `finish_feco_exchange` saves the refresh token in OS keychain (`keyring::Entry("vietcalendar-desktop", "feco-refresh-token")`), calls `vietcal_client::Client::new(&server_url)?.exchange_feco(&access_token, false)`, and attaches `Client::with_session(vc_session.access_token)`.
3. **Dev fallback:** `Client::login(&Credentials { email, password })` attaches `vc_session` bearer token the same way.
4. **Calendar loading:** `VietCalClientSource` fetches `client.calendars()` on sign-in, then `client.occurrences(&Range, &cal_ids, None)` lazily per visible date range. Loading/error states render in Vietnamese (`Đang tải lịch...`, error banner + `Thử lại`).

## 3. UI Structure & Tokens vs UI v2

- **Matches `docs/ui-v2-spec.md`:** Flat `--surface` (`#ffffff` / `#121314`), `1px --line` hairlines, `--accent` jade (`#0f6e5c` / `#6cc9b0`), `--now` (`#c5372c` / `#ff8a7e`), solid title-first chips (`4px` radius, `1px` surface border on overlaps), Monday week start, `dd/mm/yyyy`, lunar Option A (`1/11` / `15/11` + mini-month dotted underline + full `"âm lịch"` tooltips and headers).
- **Intentional differences / `egui` limits:**
  - Header adds the Moon toggle (`L`) directly; theme switch and 3-way lunar mode sit in `⚙` Settings.
  - `egui` single proportional font lacks automatic `400`/`500`/`600` weight switching and CSS `box-shadow` blur (menus/popovers use crisp `1px --line` borders).
  - Chip labels clip at `chip_rect` rather than inserting `…`.

## 4. Tests & Screenshots

- **CI suite (headless on GitHub-hosted Linux, plus Windows on pushes to main and PRs labeled `full-ci`):**
  ```sh
  cargo fmt --all --check
  cargo clippy --workspace --locked --all-targets -- -D warnings
  cargo test --workspace --locked
  ```
  - `tests/ui_tests.rs`: `egui_kittest` tests for view switching, theme toggle, lunar toggle (`L` + button), quick-create (`C` + `Enter`/`Esc` + undo), editor save with recurring `ScopeDialog`, drag/resize 15-min snap + `Ctrl/Cmd+Z` undo, shortcuts (`n`/`p`/`j`/`k`/`?`), offline manual search, 4-step tour, D3 guest autocomplete (no diacritics), RSVP/proposal/organizer view/invitation list, `Tìm người` 5-person overlay (details vs `Bận`), room conflict detection, `.ics` round-trip, and notification click-to-focus.
  - `tests/client_tests.rs`: `egui_kittest` + mock `TcpListener` HTTP server for dev login, HTTP 500 + `Thử lại` recovery, `exchange_feco`, `InMemoryTokenStore`, plus ignored E2E tests against isolated Compose.
- **Screenshots (`apps/desktop/screenshots/`):** `week-light.png`, `week-dark.png`, `month-light.png`, `month-dark.png`, `sidebar-accounts.png`, `add-calendar-chooser.png`, `event-dialog-calendar-picker.png` (used by the README, taken from the release build with demo data). No test regenerates them.

## 5. Local E2E Setup (Isolated Ports)

Never touch the owner stack on port `3000`. Use an isolated Compose project on `3181`/`8181`/`5581`:
```sh
APP_PORT=3181 MAILPIT_PORT=8181 POSTGRES_PORT=5581 SMTP_PORT=1181 PUBLIC_URL=http://127.0.0.1:3181 \
  docker compose -p vietcal-d3-e2e up --build --wait
VIETCALENDAR_E2E_URL=http://127.0.0.1:3181 \
  cargo test -p vietcalendar-desktop --test client_tests -- --ignored
docker compose -p vietcal-d3-e2e down -v
```
Demo credentials: `admin@vietcalendar.local` / `VietCalendarDemo`.

## 6. Known Notes & Packaging

- **Missing glyph panics (`epaint` 0.37):** `fonts.rs` sets `MissingGlyphPolicy::Tofu` so user-entered emoji from the server (e.g. `🔥`) never panics in debug/test builds. UI symbols still use `icons.rs`.
- **Accessibility check in `egui_kittest`:** Interactive widgets without labels/hints (e.g. `ComboBox`, `DragValue`, custom `allocate_exact_size` buttons) fail `egui_kittest`'s default accessibility assertion. Always set `.labelled_by(...)` or `resp.widget_info(...)`.
- **Vietnamese IME:** `egui` `TextEdit` receives `Event::Ime` (`Preedit`/`Commit`) and `Event::Text` via `egui-winit` 0.37. Focus is requested only once on popover/editor open (`focus_requested` guard) and global shortcuts are gated with `ctx.egui_wants_keyboard_input()`.
- **F-Launcher packaging:** Run `./apps/desktop/scripts/package-feco.sh` (`host` or `all` targets) with `f-dev` on `PATH` (or `FDEV_BIN=...`) to build, validate `apps/desktop/f-app.toml`, and pack release bundles; Authenticode / Developer ID signing is applied in release CI before `f-dev publish`.
- **Deep links:** `vietcalendar://event/<event_id>[?instanceKey=<key>]` via CLI argument, `VIETCALENDAR_DEEP_LINK`, or `VietCalendarApp::open_deep_link` focuses the window and opens the event popover.
- **GPU power preference & idle repaints:** `src/main.rs` requests `wgpu::PowerPreference::LowPower` by default so Windows laptops keep the discrete GPU asleep; set `VIETCAL_GPU=high` (or `WGPU_POWER_PREF=high`) to opt in to the discrete GPU. The clock/now-line refreshes on minute boundaries via `request_repaint_after` rather than continuous frame repaints (set `VIETCAL_LOG_FRAMES=1` to log frame passes to stderr).

## 7. Thử với F-Eco trên máy

Khi chạy F-Eco dev stack trên host (ví dụ cổng `8080`/`4444`) và muốn thử VietCalendar trong Docker trên Linux (cổng tách biệt `3201`/`8201`/`5601`, không đụng stack khác):

1. Khởi chạy VietCalendar server với `host.docker.internal` và cờ dev cho HTTP issuer nội bộ (production mặc định luôn bắt buộc HTTPS cho issuer ngoài loopback):
   ```sh
   APP_PORT=3201 MAILPIT_PORT=8201 POSTGRES_PORT=5601 SMTP_PORT=1201 \
     PUBLIC_URL=http://127.0.0.1:3201 \
     FECO_ISSUER_URL=http://host.docker.internal:4444 \
     FECO_SERVER_URL=http://host.docker.internal:8080 \
     FECO_AUDIENCE=vietcalendar \
     FECO_CLIENT_ID=vietcalendar-desktop \
     FECO_ALLOW_INSECURE_HTTP=true \
     FECO_INSECURE_HOSTS=host.docker.internal \
     docker compose -p vietcal-feco-trial up --build --wait
   ```
2. Chạy desktop app (`apps/desktop/src/auth.rs` luôn yêu cầu `openid offline_access profile email` và gộp thêm các scope từ `FSDK_SCOPES` nếu có):
   ```sh
   VIETCALENDAR_SERVER_URL=http://127.0.0.1:3201 \
     FECO_CLIENT_ID=vietcalendar-desktop \
     FECO_ISSUER_URL=http://127.0.0.1:4444 \
     FECO_SERVER_URL=http://127.0.0.1:8080 \
     cargo run -p vietcalendar-desktop
   ```
   Bấm **Đăng nhập với F-Eco** để mở trình duyệt PKCE, cấp quyền `email`, và đổi token lấy phiên VietCalendar.

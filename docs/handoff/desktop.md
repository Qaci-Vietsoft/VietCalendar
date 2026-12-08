# Desktop Handoff (D1 + D2 -> D3)

Milestones D1 and D2 (`add-egui-desktop-client`) are complete in `apps/desktop`. This note covers the crate layout, data/auth flow, UI parity, tests, local E2E setup, IME notes, and D3 pitfalls.

## 1. Crate & Module Layout (`apps/desktop`)

- `src/main.rs`: `eframe::run_native` entry point (`1280x800`, min `720x480`), starts `VietCalendarApp::default()` (live mode).
- `src/lib.rs`: Exports modules for binary and integration tests.
- `src/app.rs`: `VietCalendarApp` state, `tokio` multi-thread runtime owner, `AuthUiState`, keyboard shortcuts (`c, t, n/p, j/k, d/w/m/y/a, /, Esc, ?, L`, `Ctrl/Cmd+Z`), undo stack + `"Hoàn tác"` snackbar, header/sidebar/canvas/popover/editor orchestration.
- `src/auth.rs`: Startup auth (`FECO_LAUNCH_CODE` -> keychain refresh token -> Sign-in UI), browser PKCE (`fsdk::login_with_browser`), dev email/password fallback (`Client::login`), `TokenStore` trait (`KeyringTokenStore` via `keyring` crate, `InMemoryTokenStore` for tests).
- `src/data.rs`: `CalendarSource` trait (read + `create_event`, `fetch_event`, `update_event`, `delete_event` with `Scope::This`/`Following`/`All` and `MutationOutcome` for undo), `VietCalClientSource`, `InMemoryFixtureSource`.
- `src/lunar.rs`: `LunarDate`, `LunarDisplayMode`, and `solar_to_lunar` backed by `vietcal_core::lunar::solar_to_lunar`.
- `src/theme.rs`: `ThemeMode`, `ThemeTokens` (UI v2 light/dark + 6 event colours), WCAG 4.5:1 `chip_text_color`, `apply_theme`.
- `src/fonts.rs`: OS Vietnamese font probing (`Segoe UI`, `Arial`, `Noto Sans`, `DejaVu Sans`, `Liberation Sans`, or `VIETCALENDAR_FONT`) and `MissingGlyphPolicy::Tofu` so arbitrary server emoji never panics in debug/test builds.
- `src/icons.rs`: 20px vector outline icons (`1.7px` stroke) + `icon_button` with AccessKit `Role::Button` labels.
- `src/widgets/mod.rs`: 64px header (view dropdown, moon toggle, `?` help menu, settings/server URL/sign-out) and 256px collapsible sidebar (`+ Tạo` quick-create, mini-month with lunar Option A, `Tìm người` placeholder, calendar group checkboxes).
- `src/widgets/popovers.rs`: Anchored 400px `QuickCreate` popover (160ms animation, auto-focused title, type tabs, `Enter` saves, `Esc` cancels, `"Thêm tùy chọn"`), `EventPopover` (`Sửa`/`Xóa`/`Đóng`, full lunar date), and `ScopeDialog` (`this`/`following`/`all`).
- `src/widgets/editor.rs`: Full event editor modal (title, all-day, date/time, per-event IANA timezone, reminders, calendar, Solar RRULE presets + Lunar monthly/yearly recurrence for rằm/mùng 1/giỗ + custom RRULE).
- `src/widgets/help.rs`: `?` help menu, `Shortcuts` dialog, 4-step `Tour` overlay (persisted in `desktop-prefs.txt`), and offline searchable Vietnamese `Manual` embedding `apps/web/src/help/*.md`.
- `src/views/`: `mod.rs` (overlap column layout, `dd/mm/yyyy`, Monday-first helpers), `time_grid.rs` (Day & Week + 15-min snap drag-to-create/move/resize, lifted chip + ghost with live time label, instant outlined draft block), `month.rs`, `agenda.rs`, `year.rs`.
- `vendor/fsdk/`: Vendored `sdk/rust` from `thanhlnt3/f-ecosystem-software` (`MIT OR Apache-2.0`, see `vendor/fsdk/NOTICE` for pinned commit). To update: fetch `sdk/rust/src/lib.rs` at the target commit, update `vendor/fsdk/Cargo.toml` if deps changed, update `NOTICE`, and run `cargo check --workspace --tests` to refresh `Cargo.lock`.

## 2. Data & Auth Flow

1. **Startup:** `VietCalendarApp::live()` spawns `spawn_startup_auth`:
   - If `FECO_LAUNCH_CODE` is set -> `fsdk::session_from_launch`.
   - Else if `KeyringTokenStore` has a refresh token and `FECO_*` env is set -> `fsdk::Session::resume`.
   - Else shows the Vietnamese Sign-in screen (configurable `Máy chủ` URL, default `http://127.0.0.1:3000` or `VIETCALENDAR_SERVER_URL`).
2. **F-Eco -> VietCalendar exchange:** `finish_feco_exchange` saves the refresh token in OS keychain (`keyring::Entry("vietcalendar-desktop", "feco-refresh-token")`), calls `vietcal_client::Client::new(&server_url)?.exchange_feco(&access_token, false)`, and attaches `Client::with_session(vc_session.access_token)`.
3. **Dev fallback:** `Client::login(&Credentials { email, password })` attaches `vc_session` bearer token the same way.
4. **Calendar loading:** `VietCalClientSource` fetches `client.calendars()` on sign-in, then `client.occurrences(&Range, &cal_ids, None)` lazily per visible date range. Loading/error states render in Vietnamese (`Đang tải lịch...`, error banner + `Thử lại`).

## 3. UI Structure & Tokens vs UI v2

- **Matches `docs/ui-v2-spec.md`:** Flat `--surface` (`#ffffff` / `#121314`), `1px --line` hairlines, `--accent` jade (`#0f6e5c` / `#6cc9b0`), `--now` (`#c5372c` / `#ff8a7e`), solid title-first chips (`4px` radius, `1px` surface border on overlaps), Monday week start, `dd/mm/yyyy`, lunar Option A (`ÂL 1/11` / `15/11` + mini-month dotted underline).
- **Intentional differences / `egui` limits:**
  - Header adds the Moon toggle (`L`) directly; theme switch and 3-way lunar mode sit in `⚙` Settings.
  - `egui` single proportional font lacks automatic `400`/`500`/`600` weight switching and CSS `box-shadow` blur (menus/popovers use crisp `1px --line` borders).
  - Chip labels clip at `chip_rect` rather than inserting `…`.

## 4. Tests & Screenshots

- **CI suite (runs headless on Linux/macOS/Windows):**
  ```sh
  cargo fmt --all --check
  cargo clippy --workspace --locked --all-targets -- -D warnings
  cargo test --workspace --locked
  ```
  - `tests/ui_tests.rs`: `egui_kittest` tests for view switching, theme toggle, lunar toggle (`L` + button), quick-create (`C` + `Enter`/`Esc` + undo), editor save with recurring `ScopeDialog`, drag/resize 15-min snap + `Ctrl/Cmd+Z` undo, shortcuts (`n`/`p`/`j`/`k`/`?`), offline manual search, and 4-step tour.
  - `tests/client_tests.rs`: `egui_kittest` + mock `TcpListener` HTTP server for dev login, HTTP 500 + `Thử lại` recovery, `exchange_feco`, and `InMemoryTokenStore`.
- **Screenshots (`apps/desktop/screenshots/`):** `week-light.png`, `week-dark.png`, `month-light.png`, `month-dark.png`, `quick-create-light.png`, `week-live.png`.
  - Regenerate UI v2 fixtures: `cargo test -p vietcalendar-desktop --test ui_tests -- --ignored` (requires GPU/wgpu).

## 5. Local E2E Setup (Isolated Ports)

Never touch the owner stack on port `3000`. Use an isolated Compose project on `3171`/`8171`/`5571`:
```sh
APP_PORT=3171 MAILPIT_PORT=8171 POSTGRES_PORT=5571 SMTP_PORT=1171 PUBLIC_URL=http://127.0.0.1:3171 \
  docker compose -p vietcal-d2-e2e up --build --wait
VIETCALENDAR_E2E_URL=http://127.0.0.1:3171 \
  cargo test -p vietcalendar-desktop --test client_tests -- --ignored
docker compose -p vietcal-d2-e2e down -v
```
Demo credentials: `admin@vietcalendar.local` / `VietCalendarDemo`.

## 6. Known Gaps & D3 Notes

- **Missing glyph panics (`epaint` 0.37):** `fonts.rs` sets `MissingGlyphPolicy::Tofu` so user-entered emoji from the server (e.g. `🔥`) never panics in debug/test builds. UI symbols still use `icons.rs`.
- **Accessibility check in `egui_kittest`:** Interactive widgets without labels/hints (e.g. `ComboBox`, `DragValue`, custom `allocate_exact_size` buttons) fail `egui_kittest`'s default accessibility assertion. Always set `.labelled_by(...)` or `resp.widget_info(...)`.
- **Vietnamese IME:** `egui` `TextEdit` receives `Event::Ime` (`Preedit`/`Commit`) and `Event::Text` via `egui-winit` 0.37. Focus is requested only once on popover/editor open (`focus_requested` guard) and global shortcuts are gated with `ctx.egui_wants_keyboard_input()`. Tested in `egui_kittest` on Linux with `Event::Text("Họp kế hoạch Tết")`; real Windows (Unikey/EVKey) and macOS (Telex/VNI) IME composition could not be run on this Linux host and still needs manual verification on Windows/macOS.
- **Read-only placeholders for D3:** `Tìm người` colleague overlay, Search (`/`), Bell, and RSVP footer / `.ics` import-export / native OS notifications remain for D3.

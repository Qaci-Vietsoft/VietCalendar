# Desktop Handoff (D1 -> D2)

Milestone D1 (`add-egui-desktop-client`) is complete in `apps/desktop`. This note covers the crate layout, data/auth flow, UI parity, tests, local E2E setup, and D2 pitfalls.

## 1. Crate & Module Layout (`apps/desktop`)

- `src/main.rs`: `eframe::run_native` entry point (`1280x800`, min `720x480`), starts `VietCalendarApp::default()` (live mode).
- `src/lib.rs`: Exports modules for binary and integration tests.
- `src/app.rs`: `VietCalendarApp` state, `tokio` multi-thread runtime owner, `AuthUiState` (`Fixture` / `Checking` / `SignIn` / `Submitting` / `SignedIn`), keyboard shortcuts, header/sidebar/canvas orchestration.
- `src/auth.rs`: Startup auth (`FECO_LAUNCH_CODE` -> keychain refresh token -> Sign-in UI), browser PKCE (`fsdk::login_with_browser`), dev email/password fallback (`Client::login`), `TokenStore` trait (`KeyringTokenStore` via `keyring` crate, `InMemoryTokenStore` for tests).
- `src/data.rs`: `CalendarSource` trait, `VietCalClientSource` (async `mpsc` + `ctx.request_repaint()`), `InMemoryFixtureSource` (for UI snapshot tests).
- `src/lunar.rs`: `LunarDate`, `LunarDisplayMode`, and `solar_to_lunar` backed by `vietcal_core::lunar::solar_to_lunar`.
- `src/theme.rs`: `ThemeMode`, `ThemeTokens` (UI v2 light/dark + 6 event colours), WCAG 4.5:1 `chip_text_color`, `apply_theme`.
- `src/fonts.rs`: OS Vietnamese font probing (`Segoe UI`, `Arial`, `Noto Sans`, `DejaVu Sans`, `Liberation Sans`, or `VIETCALENDAR_FONT`).
- `src/icons.rs`: 20px vector outline icons (`1.7px` stroke) + `icon_button` with AccessKit `Role::Button` labels.
- `src/widgets/mod.rs`: 64px header (view dropdown, moon toggle, settings/server URL/sign-out) and 256px collapsible sidebar (`+ Tạo` placeholder, mini-month with lunar Option A, `Tìm người` placeholder, calendar group checkboxes).
- `src/views/`: `mod.rs` (overlap column layout, `dd/mm/yyyy`, Monday-first helpers), `time_grid.rs` (Day & Week), `month.rs`, `agenda.rs`, `year.rs`.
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
  - `tests/ui_tests.rs`: `egui_kittest` tests for view switching, theme toggle, and lunar toggle (`L` + button).
  - `tests/client_tests.rs`: `egui_kittest` + mock `TcpListener` HTTP server for dev login, HTTP 500 + `Thử lại` recovery, `exchange_feco`, and `InMemoryTokenStore`.
- **Screenshots (`apps/desktop/screenshots/`):** `week-light.png`, `week-dark.png`, `month-light.png`, `month-dark.png`, `week-live.png`.
  - Regenerate UI v2 fixtures: `cargo test -p vietcalendar-desktop --test ui_tests -- --ignored` (requires GPU/wgpu).

## 5. Local E2E Setup (Isolated Ports)

Never touch the owner stack on port `3000`. Use an isolated Compose project on `3161`/`8161`/`5561`:
```sh
APP_PORT=3161 MAILPIT_PORT=8161 POSTGRES_PORT=5561 SMTP_PORT=1161 PUBLIC_URL=http://127.0.0.1:3161 \
  docker compose -p vietcal-d1-e2e up --build --wait
VIETCALENDAR_E2E_URL=http://127.0.0.1:3161 \
  cargo test -p vietcalendar-desktop --test client_tests live_e2e_week_view_screenshot -- --ignored
docker compose -p vietcal-d1-e2e down -v
```
Demo credentials: `admin@vietcalendar.local` / `VietCalendarDemo`.

## 6. Known Gaps & D2 Pitfalls

- **Missing glyph panics (`epaint` 0.37):** Debug/test builds panic if any rendered string lacks a glyph across installed fonts (e.g. `U+25BE` `▾` panicked on Windows `Segoe UI` and macOS `Arial`). Draw UI symbols via `icons.rs` instead of Unicode glyphs.
- **Accessibility check in `egui_kittest`:** Interactive widgets without labels/hints (e.g. `TextEdit::password`, custom `allocate_exact_size` buttons) fail `egui_kittest`'s default accessibility assertion. Always set `.hint_text(...)` or `resp.widget_info(|| WidgetInfo::labeled(Role::Button, true, ...))`.
- **Keyboard shortcuts vs `TextEdit`:** Gate global shortcuts with `ctx.egui_wants_keyboard_input()`, and use `harness.step()` (not `harness.run()`) in `kittest` when `ui.spinner()` is visible.
- **Vietnamese IME (D2):** Verify `egui-winit` preedit/composition on Windows (Unikey/EVKey) and macOS (Telex/VNI) in quick-create & full editor `TextEdit` fields.
- **Drag-to-create/move/resize & popovers (D2):** Keep `ScrollArea` drag-scroll from stealing time-grid pointer drags (`Sense::click_and_drag()` on the grid rect), clamp `egui::Area` (`Order::Foreground`) popovers to `ctx.screen_rect()`, and close on outside click or `Esc`.
- **Read-only placeholders in D1:** `+ Tạo`, `Tìm người`, Search (`/`), Bell, Help (`?`), and event click popovers are placeholders for D2/D3.

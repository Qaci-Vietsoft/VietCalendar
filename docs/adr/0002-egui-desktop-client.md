# ADR 0002: Native Rust + egui Desktop Client for VietCalendar

- **Status:** Accepted
- **Date:** 2026-12-08
- **Supersedes:** [ADR 0001: F-Eco Desktop Architecture for VietCalendar](0001-f-eco-desktop-architecture.md)
- **Decision Makers:** VietCalendar Owner

---

## Context

ADR 0001 proposed wrapping the React/Vite web frontend (`apps/web`) in a Tauri 2 WebView shell (`apps/desktop`) for distribution through F-Eco (F-Store and F-Launcher). On 2026-12-08, the owner decided to replace the Tauri shell approach with a **native Rust + `egui`/`eframe` desktop client** targeting **Windows and macOS** (with Linux as a nice-to-have).

Key constraints and invariants that remain unchanged:
- **Shared server:** The existing Rust Axum + PostgreSQL API (`apps/api-rs`) remains the central multi-user backend (hosted on the owner's machine initially and migrated to F-Eco infrastructure later).
- **Web companion:** The React/Vite frontend (`apps/web`) remains for the hosted web build.
- **API contract:** The desktop client consumes the existing REST API defined in [`docs/api-contract.yaml`](../api-contract.yaml).
- **Approved UI/UX:** The desktop client must reproduce the owner-approved UI v2 visual design and interactions in [`docs/ui-v2-spec.md`](../ui-v2-spec.md) and [`docs/ui-v2/`](../ui-v2/index.html).
- **F-Eco integration:** F-Launcher distribution, F-SDK SSO (launch code + PKCE fallback), OS keychain token storage, `FECO_APP_DATA_DIR` offline storage, OS code signing, and TUF-only updates (no built-in updater).

---

## Decision

**Build `apps/desktop` as a native Rust desktop application using `egui` / `eframe` (`wgpu` renderer), sharing pure domain logic with `apps/api-rs` via a new `crates/vietcal-core` crate and talking to the hosted server via a typed `crates/vietcal-client` crate.**

### Rationale
1. **Native stack consistency:** Matches the native Rust + `egui`/`eframe` stack used across the desktop ecosystem, eliminating WebView2 / WKWebView runtime discrepancies and reducing idle memory footprint.
2. **Direct Rust integration:** Shares Vietnamese lunar ephemeris, holiday rules, RRULE/lunar recurrence expansion, timezone/DST math, and `.ics` parsing directly with `apps/api-rs` in Rust—eliminating TypeScript/Rust logic drift for offline calendar rendering.
3. **First-class OS integration:** Direct Rust integration with the Rust F-SDK (`fsdk`), native OS credential stores, local SQLite cache, and OS notifications without IPC bridge serialization overhead.

---

## Crate Layout

The repository adopts a root Cargo workspace (`Cargo.toml`) organizing shared Rust libraries and applications:

```text
Cargo.toml                 # Root Cargo workspace (resolver = "3", Rust 1.95+)
crates/
  vietcal-core/            # Pure domain logic shared by api-rs and desktop
    src/
      lib.rs               # Public facade + Error type
      (planned modules:)
      lunar.rs             # UTC+7 ephemeris (1900-2099), Can Chi, solar terms, auspicious hours
      holidays.rs          # Vietnamese solar/lunar holidays, make-up days, Ed25519 bundle verify
      rrule.rs             # RFC 5545 RRULE parser & expander
      time.rs              # chrono-tz DST-safe occurrence expansion, lunar recurrence, working hours
      ics.rs               # RFC 5545 VEVENT import/export + Windows TZID alias map
      collation.rs         # Vietnamese given-name-first sorting
  vietcal-client/          # (Milestone D1) Typed async HTTP client for docs/api-contract.yaml
    src/
      lib.rs               # reqwest + rustls client, DTOs, auth header/cookie handling, error types
apps/
  desktop/                 # Native egui/eframe desktop client (Windows, macOS, Linux)
    src/
      main.rs              # eframe entry point, viewport options, Vietnamese font setup, tokio bridge
      app.rs               # Top-level VietCalendarApp state, theme/visuals, layout, shortcuts
      (planned modules:)
      theme.rs             # UI v2 light/dark tokens + optional clean rounded styling
      views/               # week, day, month, agenda, year custom Painter grids
      widgets/             # mini-month, quick-create popover, event popover, Tìm người, tour, manual
      auth.rs              # F-SDK launch-code/PKCE flow + OS keychain token store
      cache.rs             # SQLite offline cache, mutation queue, local version history
      notify.rs            # Background alarm scheduler + native OS notifications
  api-rs/                  # Existing Axum + PostgreSQL backend server
  web/                     # Existing React + Vite web client (unchanged)
```

### Extraction Plan for `crates/vietcal-core`
During the initial scaffold, `apps/api-rs` remains excluded from the root workspace (`exclude = ["apps/api-rs"]`) so `Dockerfile`, `apps/api-rs/Cargo.lock`, and existing CI jobs stay untouched. In **Milestone D1**:
1. Extract pure, DB-free logic from `apps/api-rs/src/{lunar,rrule,time,ics}.rs` and `apps/api-rs/data/ephemeris.json` into `crates/vietcal-core`, replacing `crate::db::Error` with a lightweight `vietcal_core::Error`.
2. Add `apps/api-rs` to the root workspace members, point `apps/api-rs` at `vietcal-core` via path dependency, and update `Dockerfile` to copy the root workspace manifest/lockfile and `crates/vietcal-core`.
3. Create `crates/vietcal-client` with typed request/response models matching `docs/api-contract.yaml` (hand-written or generated from OpenAPI, verified by contract tests against the YAML schema).

---

## Mapping UI v2 Design to `egui`

The desktop client reproduces the approved UI v2 layout, visual tokens, and interactions (`docs/ui-v2-spec.md`):

### Visual System & Theming
- **Tokens:** Define a dedicated `ThemeTokens` struct mapped to `egui::Visuals` and `egui::Style`:
  - Light: `--surface #ffffff`, `--ink #1f2124`, `--muted #5f6368`, `--faint #6f747a`, `--line #e2e4e7`, `--field #f1f3f4`, `--accent #0f6e5c`, `--accent-soft #e0f0ec`, `--now #c5372c`.
  - Dark: `--surface #121314`, `--ink #e6e7e9`, `--muted #a5a9ae`, `--faint #8b9096`, `--line #2f3235`, `--field #222426`, `--accent #6cc9b0`, `--accent-soft #173b33`, `--now #ff8a7e`.
  - Event palette: Jade, Indigo, Terracotta, Plum, Ocean, Olive (choosing dark text automatically if a custom calendar colour falls below 4.5:1 contrast with white).
  - Clean rounded chrome (4px event chips, 6px inputs, 10px popovers, pill buttons, 14px Create button) and 1px hairline grid lines without outer card frames or column tints, keeping visual harmony with F-Launcher's clean aesthetic.
- **Icons:** Lightweight custom vector/SVG or path-drawn 20px outline icons (`1.7px` stroke) for header controls (`☰`, `‹`, `›`, search, bell, `?`, `⚙`), avoiding mixed system emoji glyphs.

### Views & Custom Grid Rendering
- **Header (`64px`):** Collapsible sidebar toggle, Today pill, `‹`/`›` navigation, single-line title (`Tháng 12, 2026`), view dropdown (`Ngày`, `Tuần`, `Tháng`, `Năm`, `Lịch biểu`), search trigger, notifications bell (with unread red dot), `?` help menu, `⚙` settings menu, and user avatar.
- **Sidebar (`256px`, collapsible):** Create (`+ Tạo`) button, mini-month calendar (with dotted underline on mùng 1 & rằm), **Tìm người** search field + overlaid people list (max 5), collapsible `Lịch của tôi` / `Lịch khác` (including `Ngày lễ Việt Nam` olive overlay toggle and collapsed rooms), and `Lịch hẹn` section row.
- **Week & Day views:** Custom `egui::ScrollArea` + `egui::Painter` time grid (`56px` hour gutter, `48px` hour rows, `84px` day header, all-day strip, red now-line with dot). Overlapping timed events compute column tracks and render solid-fill rounded chips with a 1px surface-colour separator.
- **Month view:** 7-column custom painted grid; all-day items render as solid bars, timed items as colour dot + time + title, with `+N mục khác` overflow popover.
- **Agenda (List) & Year views:** Scrollable grouped list for Agenda; 12 compact mini-months in a responsive 3×4 or 4×3 grid for Year.
- **Lunar display:** Default mode shows `1/11` / `15/11` in faint text on mùng 1 and rằm only, with full lunar date (`Mùng 1 tháng 11 âm lịch`, + Can Chi in Wave 1) on hover tooltips, day view header, and event popover. Setting in `⚙ → Lịch âm` switches between *Mùng 1 và rằm* / *Mọi ngày* / *Ẩn*.

### Popovers, Drag/Resize & Undo
- **Quick-create & Event popovers:** Rendered with `egui::Area` (`Order::Foreground`, 400px width, clamped to viewport bounds, dismissed on outside click or `Esc`). Quick-create auto-focuses the title `TextEdit`, saves on `Enter`, and offers "Thêm tùy chọn" to open the full event editor dialog/viewport.
- **Drag-to-create, move & resize:** Implemented directly on the time-grid `Response` (`Sense::click_and_drag()`):
  - Dragging empty grid space paints a translucent snapped preview (15-minute increments) and opens Quick-create prefilled with the selected time range (and overlaid colleagues from `Tìm người` as suggested guests).
  - Dragging an event chip moves it with live ghost preview; dragging the bottom 6px edge resizes duration.
  - Every move/resize/delete pushes a reversible command onto an in-memory undo stack (`Ctrl+Z` / `Cmd+Z`) with a subtle toast bar offering "Hoàn tác".

### Tìm người, Help/Tour & Keyboard Shortcuts
- **Tìm người:** Debounced (`200ms`) async `GET /directory/people?search=` query; keyboard `↑`/`↓`/`Enter` selection; overlays up to 5 colleagues in side-by-side day/week columns using `GET /calendars`, `GET /occurrences`, and per-person `POST /availability` (subtracting detailed events from busy blocks so nothing is double-drawn).
- **Help, Tour & Offline Manual:** `?` menu opens the offline Vietnamese manual view (embedded Markdown/structured articles searchable by heading and body), keyboard shortcuts dialog, "Có gì mới", and a 4-step first-run tour overlay stored per user in local preferences.
- **Keyboard shortcuts:** Handled in `App::update` when `!ctx.wants_keyboard_input()` — view switching, `T` (today), `←`/`→` or `J`/`K` (prev/next), `C` (create), `/` (search), `?` (shortcuts), `Ctrl/Cmd+Z` (undo), `Esc` (close popover/modal).

### Vietnamese Fonts & Threading Model
- **Fonts:** On startup (`CreationContext`), probe OS-installed Vietnamese-capable sans-serif fonts (`Segoe UI` / `Arial` on Windows, `Arial` / system sans on macOS, `Noto Sans` / `DejaVu Sans` on Linux, with optional override env var) and register as the primary `FontFamily::Proportional` font. If no system font is found (e.g., minimal Linux container), fall back to an embedded open-source Vietnamese-capable sans font (e.g., `NotoSans-Regular` / `BeVietnamPro-Regular`) so diacritics (`ă, â, đ, ê, ô, ơ, ư` and stacked tone marks) never render as tofu boxes.
- **Async runtime:** `apps/desktop` spawns a multi-threaded `tokio` runtime owned by the app struct. All HTTP requests, F-SDK auth exchanges, SQLite writes, and alarm timers execute on `tokio`, delivering typed events back to the `egui` UI loop via `mpsc` channels and calling `ctx.request_repaint()`.

---

## F-Eco SSO, Token Storage & Server Identity

- **Launch-code flow (F-Launcher):** On startup, `apps/desktop` inspects `FECO_LAUNCH_CODE`, `FECO_CLIENT_ID`, `FECO_ISSUER_URL`, `FECO_SERVER_URL`, and `FECO_APP_DATA_DIR`. Using the Rust F-SDK (`fsdk`), it exchanges the one-time launch code (60s TTL) for F-Eco access and refresh tokens.
- **Standalone PKCE fallback:** When launched outside F-Launcher (or when re-consent is required), `fsdk` performs OAuth 2.0 Authorization Code + PKCE in the system browser with a loopback callback (`127.0.0.1`). If logged out while running under F-Launcher, the client can request a fresh launch code via `FECO_LAUNCHER_URL` + `FECO_LAUNCHER_SECRET`.
- **OS Keychain storage:** Refresh tokens (and any optional user-supplied AI API keys) are stored exclusively in the OS credential store via `keyring-core` paired with platform-native backends (`windows-native-keyring-store`, `apple-native-keyring-store`, and pure-Rust `zbus-secret-service-keyring-store` on Linux). No tokens are written to plaintext files.
- **Server-side validation & identity mapping:** `apps/desktop` exchanges its F-Eco token with the VietCalendar server (`POST /api/v1/auth/feco/exchange`). The server validates the token against F-Eco OIDC JWKS/issuer, reads `/v1/me` under declared scopes (`profile`, `email`, optional `locale`), and maps the pairwise `sub` to `app_user.feco_subject` inside an isolated personal organization.
- **Webhooks & local dev mode:** `POST /api/v1/webhooks/feco` verifies `F-Eco-Signature` (HMAC-SHA256, 5-minute window) and handles `user.revoked` and `user.deleted`. Local email/password login remains gated behind `AUTH_LOCAL_ENABLED=true` for local development and CI tests only.

---

## Offline Cache, Sync & Local Version History

- **Storage location:** All local state lives under `<FECO_APP_DATA_DIR>/<subject_hash>/` (falling back to the OS app data directory via `dirs` in standalone dev mode) and is wiped for that subject on logout or revocation.
- **SQLite cache (`cache.db`):** Stores calendars, raw event series/overrides, contacts, directory entries, user preferences, and verified signed holiday bundles. Because `crates/vietcal-core` is linked directly into `apps/desktop`, recurring occurrences and lunar dates are expanded locally for any date range while offline.
- **Sync & offline writes:**
  - Online: incremental sync pulls changed calendars/events/occurrences and updates SQLite.
  - Offline: create/edit/delete/RSVP actions update SQLite immediately for instant UI feedback and append an entry to `pending_mutations` with the base `sequence`/`ETag`.
  - Reconnect: FIFO replay against `apps/api-rs`. HTTP `409 Conflict` surfaces a clear conflict dialog letting the user keep local changes, accept server state, or compare against local version history.
- **Local version history:** Each local edit records a bounded JSON snapshot (up to 20 revisions per event) in SQLite, allowing offline inspection and one-click restore.

---

## Device Notifications

- **Desktop (Windows & macOS, Linux nice-to-have):** A background `tokio` alarm scheduler reads upcoming occurrences and reminder offsets from the local SQLite cache and fires native OS notifications via a thin Rust `notify` adapter (using native OS notification APIs / `notify-rust` / platform bindings). Because alarms are scheduled from local SQLite, reminders fire on time even when offline or minimized. Clicking a notification brings the VietCalendar window to the foreground and opens the target event popover.
- **Email & F-Eco notifications:** `apps/api-rs/src/mail.rs` handles production SMTP (TLS/STARTTLS + Auth + bounded exponential backoff retries), and `apps/api-rs/src/alarms.rs` forwards eligible alerts to F-Eco's notification channel when configured.

---

## Packaging for F-Launcher, Code Signing & TUF Updates

- **Manifest:** `integrations/f-eco/f-app.toml` declares `id = "vietcalendar"`, `name = "VietCalendar"`, SemVer `version`, `license`, `category = "productivity"`, `summary`, `description`, `features`, `release_notes`, `source`, `website`, `privacy_policy`, `webhook`, minimal `[scopes]` (`profile` required, `email` required, `locale` optional with Vietnamese and English `purpose`), `[permissions]` (`network = true`), and `[[platforms]]` for `windows/x64` (`VietCalendar.exe`) and `macos/arm64` (`VietCalendar.app/Contents/MacOS/VietCalendar`), plus optional `linux/x64`.
- **Packaging:** Release CI builds the native `vietcalendar-desktop` binary, bundles `LICENSE` and generated `SOURCE.txt`, signs binaries (Windows Authenticode; macOS Developer ID + notarization), validates with `f-dev validate --manifest integrations/f-eco/f-app.toml`, packs with `f-dev pack`, and submits via `f-dev publish`.
- **No own updater:** `apps/desktop` contains **zero** self-update logic or update endpoints. F-Launcher's TUF client owns all downloads, signature/hash checks, rollouts, rollbacks, and emergency revocations.

---

## Testing Strategy & CI Matrix

- **Unit & domain tests (`crates/vietcal-core`):** Pure Rust unit tests covering 2026–2030 lunar reference dates, Can Chi, short/leap-month lunar recurrence, DST transitions, RRULE exceptions, `.ics` Google/Outlook round-trips, and Vietnamese collation.
- **API client tests (`crates/vietcal-client`):** Contract and mock-server tests validating serialization/deserialization against `docs/api-contract.yaml`.
- **Headless UI tests (`apps/desktop`):**
  - Widget, keyboard-shortcut, and interaction tests using `egui_kittest` (AccessKit-driven headless harness—no display server required).
  - Visual regression snapshots (PNG diff via `egui_kittest` `snapshot` feature) for core calendar views (Week, Month, Quick-create, Tìm người, Dark mode).
- **CI matrix (`.github/workflows/ci.yml`):**
  - Dedicated `desktop` job running `cargo fmt --check`, `cargo clippy --locked --all-targets -- -D warnings`, `cargo test --locked`, and `cargo build --locked` across `ubuntu-latest`, `windows-latest`, and `macos-latest` on Rust `1.95`.
  - Existing `rust` (`apps/api-rs`), `workspace` (`apps/web`, OpenAPI, OpenSpec), and `compose` (Playwright E2E) jobs remain green.

---

## Risks & Mitigations

| Risk | Impact | Mitigation |
| --- | --- | --- |
| **Vietnamese IME composition (Telex / VNI)** in `egui` `TextEdit` on Windows/macOS/Linux | Pre-edit underline or diacritic commit glitches when typing Vietnamese event titles/notes | Pin recent `eframe`/`winit` (0.37+) with improved IME pre-edit support; add manual QA checklist on Windows (Unikey / built-in Telex) and macOS (built-in Telex/VNI) in D1 before D2 editor work; track upstream `egui`/`winit` fixes. |
| **Rich text in event descriptions / manual** | `egui` has no built-in WYSIWYG rich-text editor | Event descriptions are plain text with clickable URL detection (meeting links, matching VietSoft scope); the offline Vietnamese manual uses a lightweight structured Markdown renderer (`egui_commonmark` or custom section/table renderer). |
| **Accessibility (screen readers & keyboard focus)** | Custom `Painter` calendar grids are opaque to screen readers unless annotated | Enable `eframe`'s `accesskit` feature; attach `Response::widget_info` labels/roles to every grid cell, event chip, and popover control; verify focus order via `egui_kittest` AccessKit queries. |
| **Dual frontend maintenance (`apps/desktop` + `apps/web`)** | UI features implemented twice (egui + React) | Keep all business rules in `apps/api-rs` + `crates/vietcal-core` and a strict `docs/api-contract.yaml`; stage desktop delivery into small, testable milestones (`D1`–`D4`). |
| **High-DPI & font fallback for Vietnamese diacritics** | Stacked marks (`ệ`, `ử`, `ỗ`) clip or render as missing glyphs on minimal systems | Test at 100%, 150%, and 200% DPI on Windows/macOS; bundle a verified open-source Vietnamese fallback font if OS font probing fails. |

---

## Consequences

- **Positive:** Single native binary per platform with low RAM usage, no WebView engine quirks, direct Rust code sharing (`vietcal-core`, `fsdk`, OS keychain, SQLite), and native visual consistency with F-Launcher.
- **Trade-offs:** Higher initial UI build effort compared to wrapping `apps/web`, requiring disciplined milestone phasing (`D1`–`D4`) and targeted QA for Vietnamese IME and accessibility.

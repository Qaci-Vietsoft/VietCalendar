# Design: Native Rust + egui Desktop Client

See [ADR 0002](../../../docs/adr/0002-egui-desktop-client.md) for the full architectural record.

## Crate & Runtime Architecture

- **Root Cargo workspace (`Cargo.toml`):**
  - `crates/vietcal-core`: pure, DB-free Vietnamese lunar ephemeris, holidays, RRULE/lunar recurrence expansion, `chrono-tz` DST math, `.ics` parsing/export, and Vietnamese collation shared by `apps/api-rs` and `apps/desktop`.
  - `crates/vietcal-client`: typed `reqwest` + `rustls` async client matching `docs/api-contract.yaml`.
  - `apps/desktop`: `eframe` (`wgpu`, `wayland`, `x11`, `accesskit`, `clipboard`) UI application owning a background multi-threaded `tokio` runtime. Network, F-SDK auth, SQLite I/O, and alarm timers run on `tokio` and deliver results to the UI thread via `mpsc` channels + `ctx.request_repaint()`.
- **UI v2 parity:**
  - Light/dark `egui::Visuals` tokens matching `docs/ui-v2-spec.md` (flat surface, Jade accent, 6 accessible event colours, 1px hairline grids).
  - Custom `egui::Painter` views for Week, Day, Month, Agenda, and Year, plus mini-month, 400px `egui::Area` Quick-create & Event popovers, 15-minute snapped drag/resize with undo stack (`Ctrl/Cmd+Z`), `Tìm người` colleague overlay (up to 5 people), first-run tour, and offline Vietnamese manual.
  - OS Vietnamese font probing (`Segoe UI`/`Arial` on Windows, system sans/`Arial` on macOS, `Noto Sans`/`DejaVu Sans` on Linux) with embedded fallback font if unavailable.

## F-SDK Auth & Keychain Storage

- On startup, `apps/desktop` reads `FECO_LAUNCH_CODE`, `FECO_CLIENT_ID`, `FECO_ISSUER_URL`, `FECO_SERVER_URL`, and `FECO_APP_DATA_DIR`, exchanging the launch code via `fsdk` (or falling back to browser PKCE loopback) and exchanging the F-Eco token with `POST /api/v1/auth/feco/exchange`.
- Refresh tokens are stored only in the OS secure credential store (`keyring-core` with Windows Credential Manager, macOS Keychain, and pure-Rust D-Bus Secret Service on Linux).

## Offline Cache, Write Queue & Local Version History

1. All local state lives under `<FECO_APP_DATA_DIR>/<subject_hash>/cache.db` (fallback to OS app data dir in standalone dev) and is cleared on logout/revocation.
2. Offline reads expand recurring occurrences and lunar dates locally via `crates/vietcal-core`.
3. Offline create/edit/delete/RSVP mutations update SQLite immediately, record a bounded local JSON revision snapshot (up to 20 per event), and enqueue into `pending_mutations` with base `sequence`.
4. On reconnect, queued mutations replay FIFO against `apps/api-rs`; `409 Conflict` opens a conflict resolution dialog (keep local, accept server, or restore from local version history).

## TUF-Only Updates & Testing

- `apps/desktop` embeds no self-updater code or update endpoints; F-Launcher TUF handles all updates and rollbacks.
- UI interactions and AccessKit semantics are tested headlessly with `egui_kittest` in CI across Linux, Windows, and macOS.

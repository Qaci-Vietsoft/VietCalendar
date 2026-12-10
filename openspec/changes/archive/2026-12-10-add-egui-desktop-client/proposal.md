# Change: Add native Rust + egui desktop client with shared core, F-SDK auth, offline cache, and local version history

## Archive scope

The delta specs describe the delivered PoC. Unchecked items under deferred work or verification in `tasks.md` remain outside the current specification.

## Why

VietSoft applications ship as native desktop apps through F-Launcher on Windows and macOS (Linux nice-to-have). Replacing the earlier Tauri WebView plan (ADR 0001) with a native Rust + `egui`/`eframe` client (ADR 0002) eliminates WebView discrepancies, shares Vietnamese lunar/recurrence/ICS logic directly with `apps/api-rs`, integrates natively with the Rust F-SDK (`fsdk`) and OS credential stores, and provides offline read/write support with local version history in `FECO_APP_DATA_DIR` while relying solely on F-Launcher's TUF updates.

## What Changes

- Introduce a root Cargo workspace with:
  - `crates/vietcal-core`: pure domain logic shared by `apps/api-rs` and `apps/desktop` (Vietnamese UTC+7 lunar ephemeris, holidays, RRULE/lunar recurrence expansion, timezone/DST math, `.ics`, Vietnamese collation).
  - `crates/vietcal-client`: typed async HTTP client generated or hand-written from `docs/api-contract.yaml`.
  - `apps/desktop`: native `eframe` (`egui` + `wgpu`) desktop client reproducing the approved UI v2 design (`docs/ui-v2-spec.md`) across light/dark themes and Vietnamese fonts.
- Integrate the Rust F-SDK (`fsdk`) in `apps/desktop` to consume `FECO_LAUNCH_CODE` (or fall back to browser PKCE loopback) and store refresh tokens exclusively in the OS secure credential store (`keyring-core` native backends).
- Store per-user offline cache (calendars, events, contacts, holidays), a pending offline write queue with optimistic concurrency conflict handling, and local event version history in SQLite inside `FECO_APP_DATA_DIR`.
- Deliver the desktop client across four milestones (`D1`–`D4`) with zero built-in self-updater so all updates, rollbacks, and revocations occur solely through F-Launcher TUF.

## Capabilities

- **Added:** `egui-desktop-client`

## Impact

- `Cargo.toml` (root workspace), `crates/vietcal-core`, `crates/vietcal-client`, `apps/desktop`: new Rust workspace members and native `eframe` binary.
- `apps/api-rs`: refactored in D1 to depend on `crates/vietcal-core` for lunar, recurrence, time, and `.ics` logic (HTTP API contract unchanged).
- `.github/workflows/ci.yml`: cross-platform `desktop` CI matrix (`ubuntu-latest`, `windows-latest`) running fmt, clippy, `egui_kittest` tests, and release/debug builds.

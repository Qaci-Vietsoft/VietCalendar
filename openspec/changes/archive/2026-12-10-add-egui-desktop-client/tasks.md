## 0. Workspace and eframe scaffold

- [x] 0.1 Add root Cargo workspace (`Cargo.toml`), `crates/vietcal-core` stub with extraction plan, and `apps/desktop` minimal `eframe` window showing "VietCalendar".
- [x] 0.2 Add cross-platform `desktop` CI job on Linux and Windows in `.github/workflows/ci.yml`.

## 1. Milestone D1 — Core extraction, login & read-only calendar

- [x] 1.1 Extract `lunar`, `rrule`, `time`, and `ics` from `apps/api-rs` into `crates/vietcal-core`, fold `apps/api-rs` into the root workspace, and update `Dockerfile`.
- [x] 1.2 Create `crates/vietcal-client` typed against `docs/api-contract.yaml` with contract/mock-server tests.
- [x] 1.3 Integrate Rust `fsdk` (`FECO_LAUNCH_CODE` exchange, browser PKCE fallback, `FECO_LAUNCHER_URL` re-launch, plus dev local-auth toggle) and OS keychain refresh-token storage (`keyring-core`).
- [x] 1.4 Implement UI v2 light/dark theme tokens, Vietnamese OS/fallback font loader, collapsible sidebar + mini-month, and read-only Week, Month, Day, Agenda, and Year views with lunar dates (mùng 1/rằm + 3-way setting).
- [x] 1.5 Add `egui_kittest` headless tests for login state, view switching, lunar display modes, and theme toggling.

## 2. Milestone D2 — Event authoring, recurrence, drag/resize & help

- [x] 2.1 Implement anchored 400px Quick-create popover (`Enter` to save) and full event editor (per-event timezone, RRULE & lunar recurrence, `this`/`following`/`all` scopes, reminders).
- [x] 2.2 Implement time-grid drag-to-create, move, and bottom-edge resize with 15-minute snap, ghost preview, and `Ctrl/Cmd+Z` undo stack.
- [x] 2.3 Implement global keyboard shortcuts, `?` help menu, 4-step first-run tour, and offline searchable Vietnamese manual.
- [x] 2.4 Add `egui_kittest` tests for creating, editing, dragging and undo.

## 3. Milestone D3 — Collaboration, Tìm người & native notifications

- [x] 3.1 Implement Event popover with RSVP footer (Yes/No/Maybe + alternative time), attendee picker, room/resource picker, and `.ics` import/export.
- [x] 3.2 Implement `Tìm người` debounced `/directory/people` search and side-by-side day/week colleague overlay (up to 5 people, detailed chips vs `"Bận"` blocks).
- [x] 3.3 Wire native OS notifications and local alarm scheduler (with click-to-focus) in `apps/desktop` per `add-device-notifications`.

## 4. Milestone D4 — Offline cache, version history & F-Launcher packaging

- [x] 4.1 Implement per-subject SQLite cache in `FECO_APP_DATA_DIR` (wiped on logout) with local `vietcal-core` recurrence expansion for offline browsing.
- [x] 4.2 Implement offline mutation queue with FIFO replay on reconnect, `409` conflict resolution dialog, and bounded local version history viewer/restore (last 20 revisions per event).
- [x] 4.3 Handle `vietcalendar://` event deep links and delegate updates to F-Launcher.

## Deferred verification

- 5.1 Verify Vietnamese Telex and VNI input on Windows and macOS.
- 5.2 Add a macOS CI runner.
- 5.3 Verify OS signing and release packages as described in the F-Eco packaging archive.

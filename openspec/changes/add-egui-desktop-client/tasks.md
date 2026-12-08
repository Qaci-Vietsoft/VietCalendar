## 0. Workspace & eframe scaffold (this PR)

- [x] 0.1 Add root Cargo workspace (`Cargo.toml`), `crates/vietcal-core` stub with extraction plan, and `apps/desktop` minimal `eframe` window showing "VietCalendar".
- [x] 0.2 Add cross-platform `desktop` CI job (`ubuntu-latest`, `windows-latest`, `macos-latest`) in `.github/workflows/ci.yml`.

## 1. Milestone D1 — Core extraction, login & read-only calendar

- [x] 1.1 Extract `lunar`, `rrule`, `time`, and `ics` from `apps/api-rs` into `crates/vietcal-core`, fold `apps/api-rs` into the root workspace, and update `Dockerfile`.
- [x] 1.2 Create `crates/vietcal-client` typed against `docs/api-contract.yaml` with contract/mock-server tests.
- [ ] 1.3 Integrate Rust `fsdk` (`FECO_LAUNCH_CODE` exchange, browser PKCE fallback, `FECO_LAUNCHER_URL` re-launch, plus dev local-auth toggle) and OS keychain refresh-token storage (`keyring-core`).
- [ ] 1.4 Implement UI v2 light/dark theme tokens, Vietnamese OS/fallback font loader, collapsible sidebar + mini-month, and read-only Week, Month, Day, Agenda, and Year views with lunar dates (mùng 1/rằm + 3-way setting).
- [ ] 1.5 Add `egui_kittest` headless tests for login state, view switching, lunar display modes, and theme toggling.

## 2. Milestone D2 — Event authoring, recurrence, drag/resize & help

- [ ] 2.1 Implement anchored 400px Quick-create popover (`Enter` to save) and full event editor (per-event timezone, RRULE & lunar recurrence, `this`/`following`/`all` scopes, reminders).
- [ ] 2.2 Implement time-grid drag-to-create, move, and bottom-edge resize with 15-minute snap, ghost preview, and `Ctrl/Cmd+Z` undo stack.
- [ ] 2.3 Implement global keyboard shortcuts, `?` help menu, 4-step first-run tour, and offline searchable Vietnamese manual.
- [ ] 2.4 Verify Vietnamese IME input (Telex/VNI) on Windows and macOS and add `egui_kittest` tests for create/edit/drag/undo.

## 3. Milestone D3 — Collaboration, Tìm người & native notifications

- [ ] 3.1 Implement Event popover with RSVP footer (Yes/No/Maybe + alternative time), attendee picker, room/resource picker, and `.ics` import/export.
- [ ] 3.2 Implement `Tìm người` debounced `/directory/people` search and side-by-side day/week colleague overlay (up to 5 people, detailed chips vs `"Bận"` blocks).
- [ ] 3.3 Wire native OS notifications and local alarm scheduler (with click-to-focus) in `apps/desktop` per `add-device-notifications`.

## 4. Milestone D4 — Offline cache, version history & F-Launcher packaging

- [ ] 4.1 Implement per-subject SQLite cache in `FECO_APP_DATA_DIR` (wiped on logout) with local `vietcal-core` recurrence expansion for offline browsing.
- [ ] 4.2 Implement offline mutation queue with FIFO replay on reconnect, `409` conflict resolution dialog, and bounded local version history viewer/restore (last 20 revisions per event).
- [ ] 4.3 Register `vietcalendar://` deep-link handling and verify signed `f-app.toml` + `f-dev pack` F-Launcher package with zero built-in self-updater.

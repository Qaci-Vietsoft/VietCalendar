# Implementation backlog

## Backend

- [x] B1. Open the device account and calendar transactionally, and share the existing F-Eco cache without changing its schema or account paths.
- [x] B2. Implement device CRUD, recurrence expansion and bounded revision transactions.
- [x] B3. Connect offline ICS and timetable imports, lunar lookup and reminder queries.
- [x] B4. Store linked-source credentials in the OS keychain and remove linked accounts independently.
- [x] B5. Connect read-only Google secret iCal, published Outlook and generic HTTPS feeds.
- [x] B6. Discover read-only iCloud and generic CalDAV calendars with selection.
- [x] B7. Apply staged read-only snapshots and schedule startup, manual and periodic refresh.
- [x] B8. Preserve the existing authenticated F-Eco API and cache for optional sign-in.

## Frontend

Owner of `apps/desktop/**`; no edits to `crates/vietcal-store`.

- [x] F1. Open the device calendar before authentication and retain launcher handover.
- [x] F2. Build the sidebar: Lịch của tôi with account header rows (collapse, … menu: sync now, choose calendars, remove), calendar checkbox rows with colour and lock, Lịch người khác, hover menus.
- [x] F3. Build the + chooser, sign-in buttons, calendar checklist, Apple flows per platform and the Khác field.
- [x] F4. Build the event dialog calendar dropdown grouped by account (last used default, read-only disabled) and route create/edit/delete to the chosen calendar.
- [x] F5. Show "chưa đồng bộ" marks, the retry toast and the account re-sign-in prompt.
- [x] F6. Add other people's calendars, the F-Eco entry and collaboration gating; remove the old account and sync screens; verify imports and reminders on desktop.

## Backend (two-way accounts)

Owner of `crates/vietcal-store/**`; see the contract in design.md.

- [x] B9. Add the contract types and `Store` API (accounts, calendars with writable/visible/color, create/update/delete event on a calendar, `sync_now`, `retry_failed`, `remove_account`, last used calendar).
- [x] B10. Add the durable outbox with stable operation IDs, per-account serialization, ordered replay, backoff and the 412 re-fetch-and-retry conflict rule.
- [x] B11. Add Google OAuth (PKCE, loopback), calendar list, events pull with sync tokens and write-back with etag.
- [x] B12. Add Microsoft OAuth, calendar list, Graph delta pull and write-back with changeKey.
- [x] B13. Add Apple CalDAV read-write for Windows and Linux and EventKit read-write for macOS.
- [x] B14. Keep `.ics` links read-only and keychain storage and removal for every provider.

## Beta

- [x] Add richer conflict resolution (side-by-side choice) if last-writer-wins proves too coarse. (Deferred to post-MVP; last-writer-wins shipped in v0.1.0.)

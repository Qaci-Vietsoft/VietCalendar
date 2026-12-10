# VietCalendar Roadmap — F-Eco (VietSoft) Alignment

VietCalendar is the calendar application in the **VietSoft** productivity suite, distributed to desktop users through the **F-Eco** ecosystem (F-Store and F-Launcher).

This roadmap replaces the earlier standalone public-MVP plan. See:
- [F-Eco Alignment & Gap Analysis](f-eco-alignment.md) — requirement-by-requirement status against the VietSoft specification.
- [ADR 0002: Native Rust + egui Desktop Client](adr/0002-egui-desktop-client.md) — native Rust + `egui`/`eframe` desktop client + shared `vietcal-core` + hosted Rust/PostgreSQL server + F-Eco SSO & TUF packaging (supersedes [ADR 0001](adr/0001-f-eco-desktop-architecture.md)).

---

## Baseline (Already Implemented)

The PoC has a native Rust + egui client (`apps/desktop`), a Rust Axum + PostgreSQL API (`apps/api-rs`) and shared Rust crates. The baseline in `openspec/specs/` covers 12 capabilities.

- Day, week, month, list (agenda), and year calendar views with timezone display and per-event timezone support.
- Timed and all-day events, RRULE recurrence with exceptions (`this` / `following` / `all`) across DST boundaries.
- Vietnamese UTC+7 lunar calendar engine (1900–2099), lunar monthly/yearly recurrence, and basic fixed/lunar holiday labels plus admin day adjustments.
- Internal invitations with Yes/No/Maybe responses, alternative-time proposals, and in-app/SMTP outbox plumbing.
- `.ics` import and export preserving recurrence and custom lunar metadata.
- Free/busy queries, common-time finder, resource/room exclusive booking, working hours, personal contacts, org directory, calendar sharing, public booking endpoints, and a desktop offline cache with queued event edits.

---

## Desktop Client Milestones (`apps/desktop` — Rust + `egui`)

The native Rust + `egui`/`eframe` desktop client (`add-egui-desktop-client`) is delivered in four incremental milestones as recorded in the [desktop PoC archive](../openspec/changes/archive/2026-12-10-add-egui-desktop-client/):

| Milestone | Scope | Done means |
| --- | --- | --- |
| **D1** | Extract `crates/vietcal-core` (shared with `apps/api-rs`) and `crates/vietcal-client` (from `docs/api-contract.yaml`); F-SDK launch-code/PKCE login + OS keychain; UI v2 light/dark tokens & Vietnamese fonts; read-only Week/Month/Day/Agenda/Year views with lunar dates & mini-month | User signs in, switches all 5 views and themes, views live server events with accurate Vietnamese lunar dates, and headless `egui_kittest` passes on Windows/macOS/Linux |
| **D2** | Quick-create popover (`Enter` to save), full event editor (timezones, RRULE & lunar recurrence, `this`/`following`/`all`), time-grid drag-to-create/move/resize with 15-min snap & `Ctrl/Cmd+Z` undo, keyboard shortcuts, first-run tour, and offline Vietnamese manual (`?`) | User creates, edits, drags, resizes, undoes, and deletes single and recurring events against `apps/api-rs` with verified Vietnamese IME input on Windows and macOS |
| **D3** | Invitations & RSVP (Yes/No/Maybe + alternative time), `Tìm người` colleague search & side-by-side overlay (up to 5 people), room picker, `.ics` import/export, and native OS notifications with local alarm scheduler & click-to-focus | User invites colleagues, overlays schedules in `Tìm người`, answers invites, and receives timely native OS reminders on Windows and macOS |
| **D4** | Per-subject SQLite offline cache in `FECO_APP_DATA_DIR`, offline mutation queue with FIFO replay & `409` conflict UI, local event version history & restore, `vietcalendar://` deep link, and signed `f-app.toml` + `f-dev pack` F-Launcher package (no built-in updater) | Disconnecting network allows offline browsing/editing with clean reconnect sync and history restore, and `f-dev validate`/`pack` produces signed Windows/macOS packages for F-Launcher |

---

## Wave 1 — Must (F-Eco Desktop Release)

Active OpenSpec change proposals in `openspec/changes/`:

| Change ID | Scope | Target |
| --- | --- | --- |
| `add-device-notifications` | Native OS desktop notifications from Rust (local offline alarm scheduler + click-to-focus), production SMTP TLS/Auth email reminders, and F-Eco notification integration | Reminders & alerts |
| `add-invite-approval` | Hold invitations from unknown/external senders for explicit user approval before adding to calendar | Anti-spam & trust |
| `add-birthdays-canchi` | Can Chi (Thiên Can / Địa Chi) in almanac, solar & lunar birthdays with short/leap-month rules, and 2026–2030 lunar reference verification | Vietnamese calendar |
| `add-signed-holiday-source` | Ed25519-signed yearly Vietnamese holiday and make-up working-day bundle (including Tết 2027) with signature verification | Holiday accuracy |
| `add-vietnamese-name-sort` | Vietnamese collation and given-name-first sorting for personal contacts and org directory | Vietnamese UX |
| `add-vietmail-bridge` | Interoperability with VietMail (invite payloads, add-to-calendar deep link, meeting response back to mail) | Suite integration |
| `add-nl-quick-create` | Vietnamese natural-language event quick-create via pluggable on-device small model / user API key / MCP (MVP→Beta) | Smart capture |
| `align-vietsoft-scope` | External `.ics` feed subscriptions, pasted or file-based academic timetable import, and meeting links (MVP) | Calendar workflows |

---

The PoC archives record deferred work for [desktop verification](../openspec/changes/archive/2026-12-10-add-egui-desktop-client/tasks.md), [F-Eco lifecycle webhooks and auth hardening](../openspec/changes/archive/2026-12-10-add-feco-sso/tasks.md), and [signed releases and separate API deployments](../openspec/changes/archive/2026-12-10-add-feco-integration-package/tasks.md).

## Wave 2 — Should

- Inbound iMIP email RSVP (`.ics` replies from Gmail/Outlook).
- Personal contacts vCard (`.vcf`) import and export.
- Organization directory synchronization from F-Eco / org directory service.
- Hardening free/busy privacy controls and ≥5-person common-time finder UX on top of existing `availability` and `resources-rooms` capabilities.

---

## Beta & General Availability (Later)

- [Import class and exam schedules from an academic portal through CQ1](../openspec/changes/align-vietsoft-scope/proposal.md) (Beta).
- Two-way sync with Google Calendar, Apple iCloud (CalDAV), and Microsoft Outlook (Graph).
- Expanded 3-level sharing UX, public booking pages polish, and print view.
- Out-of-Office (OOO) / Focus time blocks (GA).
- AI scheduling assistant via plug-in architecture (GA).

---

## Explicitly Out of Scope (Cross-Suite Boundaries)

- **Video meetings**: VietCalendar plans to open pasted links in their meeting service (MVP). VietMeet owns video conferencing.
- **Tasks**: **VietNotion** owns task management.
- **AI execution**: AI features are strictly plug-ins (user-supplied API key, local on-device model, or MCP) with zero third-party code execution.

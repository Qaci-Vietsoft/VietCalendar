# VietCalendar — F-Eco (VietSoft) Alignment & Gap Analysis

This document maps every VietSoft requirement for **VietCalendar** against the current repository baseline (`apps/api-rs`, `apps/web`, `packages/shared`, and the 12 capabilities in `openspec/specs/`).

**Status legend:**
- **done**: Implemented and covered by existing OpenSpec specifications.
- **partial**: Core capability exists, but specific VietSoft/F-Eco requirements remain open.
- **missing**: Not yet implemented.
- **not applicable**: Explicitly out of scope for VietCalendar under VietSoft suite boundaries.

**Effort legend:** `S` (1–3 days), `M` (1–2 weeks), `L` (2–4+ weeks), `—` (no work required).

---

## Wave 1 — Must (F-Eco Desktop Release)

| # | Requirement | Status | Evidence / Current Baseline | Effort | Wave-1 Proposal |
| --- | --- | --- | --- | --- | --- |
| 1 | Day, week, month, list views (year in Beta); timezone shown | **done** | `openspec/specs/calendar-events/spec.md`, `apps/web/src/views/{TimeGrid,MonthView,AgendaView,YearView}.tsx` all exist with timezone display. | — | — |
| 2 | Create/edit/delete events, per-event timezone, reminders on time | **done** | `apps/api-rs/src/events.rs`, `apps/api-rs/src/alarms.rs`, `apps/web/src/components/EventEditor.tsx`. Per-event IANA timezone and alarm worker implemented. | — | — |
| 3 | RRULE recurrence with exceptions, edit one/all, across DST | **done** | `apps/api-rs/src/rrule.rs`, `apps/api-rs/src/time.rs` (`chrono-tz` DST handling, `this` / `following` / `all` scopes, `EXDATE` / override rows). | — | — |
| 4 | Invite internal users with Yes/No/Maybe and notifications to inviter/invitee | **done** | `openspec/specs/invitations-rsvp/spec.md`, `apps/api-rs/src/invitations.rs`, `apps/web/src/components/{Reply,Responses}.tsx`. | — | — |
| 5 | Lunar calendar (UTC+7 algorithm, 100% accurate on 2026–2030 reference set) | **partial** | UTC+7 ephemeris engine (1900–2099) in `apps/api-rs/src/lunar.rs` and `packages/shared/src/lunar/index.ts`; missing formal 2026–2030 reference verification test suite. | S | `add-birthdays-canchi` |
| 6 | Can Chi (Thiên Can / Địa Chi) display in almanac | **missing** | `lunar::almanac()` returns `lunarDay/Month/Year`, `solarTerm`, `auspiciousDay/Hours`, but does not compute or return Can Chi for year, month, or day. | S | `add-birthdays-canchi` |
| 7 | Lunar recurrence with short-month and leap-month rules | **partial** | `apps/api-rs/src/time.rs` supports `monthly`/`yearly` and `leapMonth` (`regular`/`leap`/`both`), but silently skips missing days (e.g., day 30 in a 29-day month) instead of supporting explicit short-month policy (clamp to last day vs skip). | S | `add-birthdays-canchi` |
| 8 | Vietnamese holidays & make-up days updated yearly (incl. Tết 2027) from a digitally-signed source | **partial** | Fixed solar/lunar labels hardcoded in `lunar.rs` + manual org `day_adjustment` overrides; no Ed25519-signed yearly holiday/make-up bundle covering Tết 2027+. | M | `add-signed-holiday-source` |
| 9 | `.ics` import/export keeping recurrence (compatible with Google/Outlook) | **partial** | `apps/api-rs/src/ics.rs` parses/exports `VEVENT`, `TZID`/`VTIMEZONE`, `RRULE`, `EXDATE`, `RECURRENCE-ID`, and `X-VIETCALENDAR-LUNAR`; needs Windows TZID alias mapping & compatibility tests for Google/Outlook `.ics` exports. | S | `add-vietmail-bridge` |
| 10 | Backend API, DB, auth, and permissions | **partial** | Rust Axum API, PostgreSQL migrations, and RBAC (`calendar_grant`) exist; currently single-org `demo` tenancy, local cookie auth only, and lacks production security hardening (`SEED_DEMO=0`, rate limiting, `Secure` cookies). | M | `add-feco-sso` |
| 11 | F-Eco integration: SSO via F-SDK, F-Launcher package, notifications | **missing** | No F-SDK / OIDC SSO integration, native Rust + `egui` desktop client (`apps/desktop`) scaffolded only (D1–D4 pending), no `f-app.toml` manifest or `f-dev` packaging, no F-Eco webhook handler (`user.revoked`, `user.deleted`), no F-Eco notification integration. | L | `add-feco-sso`, `add-egui-desktop-client`, `add-feco-integration-package` |
| 12 | Web build hosting with staging and production environments | **missing** | Only local `docker-compose.yml` exists; no staging/production deployment config, TLS/cookie config, or environment separation. | M | `add-feco-integration-package` |
| 13 | Device notifications + email reminders | **partial** | In-app `notification` table (`NoticesPanel.tsx`) and local Mailpit SMTP outbox (`mail.rs`) exist; missing native OS desktop notifications (Rust desktop adapter + local offline alarm scheduler) and production SMTP TLS/Auth. | M | `add-device-notifications` |
| 14 | Birthdays including lunar birthdays | **missing** | No birthday field on contacts, no dedicated birthday calendar/overlay, and no automatic solar/lunar birthday recurrence. | M | `add-birthdays-canchi` |
| 15 | Personal + organization contacts with Vietnamese name sorting | **partial** | `GET /contacts` and `GET /directory/people` exist in `apps/api-rs/src/routes.rs`, but sort with raw `ORDER BY name` rather than Vietnamese given-name-first collation. | S | `add-vietnamese-name-sort` |
| 16 | Invitations from strangers held for approval (not auto-added) | **missing** | `apps/api-rs/src/invitations.rs` inserts `attendee` rows directly without sender-trust classification or a pending-approval inbox. | M | `add-invite-approval` |
| 17 | Integration with VietMail (invites into mail, add to calendar, meeting back to mail) | **missing** | Outbound SMTP sends `text/calendar` to Mailpit, but there is no VietMail contract for structured invite ingestion, add-to-calendar deep links, or returning RSVP/meeting updates to VietMail. | M | `add-vietmail-bridge` |
| 18 | Vietnamese natural-language quick-create with a small on-device model (MVP→Beta) | **missing** | `apps/web/src/components/QuickCreate.tsx` is a structured form popover, not an NL parser; no pluggable on-device model / MCP / user-key provider abstraction. | L | `add-nl-quick-create` |

---

## Wave 2 — Should

| # | Requirement | Status | Evidence / Current Baseline | Effort |
| --- | --- | --- | --- | --- |
| 19 | Invite by email `.ics` (iMIP) answerable from Gmail/Outlook | **partial** | Outbound `text/calendar` `REQUEST`/`CANCEL` exists (`apps/api-rs/src/mail.rs`); inbound iMIP `REPLY` email ingestion and parsing is missing. | M |
| 20 | Free/busy per person (privacy), find common time for ≥5 people | **partial** | `openspec/specs/availability/spec.md` and `apps/api-rs/src/availability.rs` implement free/busy unions and multi-person suggestions; needs multi-org privacy isolation (from `add-feco-sso`) and ≥5-person UX verification. | S |
| 21 | Rooms/resources management and conflict-free booking | **done** | `openspec/specs/resources-rooms/spec.md`, PostgreSQL `btree_gist` exclusion constraint on `reservation`, `RoomPicker.tsx`, `Resources.tsx`. | — |
| 22 | Personal contacts with vCard (`.vcf`) import/export | **missing** | `contact` table stores `name` and `email` only; no vCard serializer/parser or endpoints. | S |
| 23 | Org directory synced from F-Eco / org directory | **missing** | `app_user`, `department`, and `org_group` are local DB tables only; no upstream F-Eco/org directory sync adapter. | M |
| 24 | Subscribe to external `.ics` feed URL | **missing** | Manual `.ics` file import exists; no periodic read-only URL subscription table or background refresher. | M |
| 25 | Timetable / exam schedule import | **missing** | No structured CSV/XLSX/ICS academic timetable or exam schedule importer. | M |
| 26 | Working hours | **done** | `working_window` table, `apps/api-rs/src/time.rs` validation, `WorkingHours.tsx`, integrated with `availability.rs`. | — |

---

## Beta & General Availability (Later)

| # | Requirement | Status | Evidence / Current Baseline | Effort |
| --- | --- | --- | --- | --- |
| 27 | Two-way sync with Google / Apple (CalDAV) / Outlook (Graph) | **missing** | No external OAuth connectors, CalDAV client, or Graph sync engine. | L |
| 28 | 3-level calendar sharing | **done** | `openspec/specs/calendar-sharing/spec.md` implements `busy` / `details` / `edit` / `manage` ACL levels. | — |
| 29 | Public booking page | **done** | `openspec/specs/booking-pages/spec.md`, `/book/{slug}`, `BookingPage.tsx`, `ManageBookingPage.tsx`. | — |
| 30 | Print view | **missing** | No print-specific CSS layout or printable schedule export. | S |
| 31 | Out-of-Office (OOO) / Focus time (GA) | **missing** | No OOO auto-decline or Focus time event types. | M |
| 32 | AI scheduling (GA) | **missing** | Deferred to GA; must obey cross-suite AI plug-in rule. | L |

---

## Not Doing (Suite Boundaries)

| # | Requirement | Status | Rationale | Effort |
| --- | --- | --- | --- | --- |
| 33 | Built-in video meeting app (paste any meeting link instead) | **not applicable** | Events accept any meeting URL in location/description; dedicated video conferencing is out of scope. | — |
| 34 | Tasks (belong to VietNotion) | **not applicable** | PoC `tasks-notifications` (`TasksPanel.tsx`) exists in baseline; under VietSoft, tasks live in VietNotion and should be hidden/deprecated in the F-Eco build. | — |

---

## Cross-Suite Requirements

| # | Requirement | Status | Evidence / Current Baseline | Effort | Wave-1 Proposal |
| --- | --- | --- | --- | --- | --- |
| 35 | AI only as plug-in (user's own API key, local models, or MCP); no third-party code execution | **missing** | No AI provider abstraction yet; enforced as an architectural invariant in `add-nl-quick-create`. | M | `add-nl-quick-create` |
| 36 | Desktop works offline | **partial** | `openspec/specs/pwa-offline/spec.md` caches read-only IndexedDB snapshots; native desktop SQLite offline read/write queue + local storage in `FECO_APP_DATA_DIR` missing. | M | `add-egui-desktop-client` |
| 37 | Local version history | **missing** | No local revision log for event edits/rollbacks in desktop storage. | S | `add-egui-desktop-client` |

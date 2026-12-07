# OpenSpec Cross-Review

Review of PR #32 (`openspec/`, `README.md`, `.github/workflows/ci.yml`) against OpenSpec 2.3.0 conventions, source docs, Playwright E2E tests (`apps/web/e2e/`), backend regression checks (`apps/api-rs/scripts/check-review.py`), and the Rust/React implementation.

## Validation Summary

- `openspec validate --all --strict`: **12 passed, 0 failed** (all 12 capability specs, 33 requirements).
- `openspec validate --archived --strict`: **3 passed, 0 failed** (all 3 archived milestone summaries).
- `openspec doctor`: **ok** (`OpenSpec root: ok`).
- `openspec list`: no active changes; `openspec list --specs`: 12 specs (`auth-sessions`, `availability`, `booking-pages`, `calendar-events`, `calendar-sharing`, `contacts-directory`, `invitations-rsvp`, `lunar-holidays`, `pwa-offline`, `resources-rooms`, `tasks-notifications`, `web-ui`).

## Overall Assessment & Usefulness

**Verdict: Conditionally ready for future OpenSpec proposals.**

The 12-capability layout is clean, cohesive, and well-aligned with OpenSpec 2.x conventions (`openspec/config.yaml` instead of legacy `project.md`, RFC 2119 `SHALL` requirements, `#### Scenario:` blocks with `**WHEN**` / `**THEN**`, and a clear pointer to `docs/api-contract.yaml` as the `/api/v1` schema source of truth). A future feature change can already be proposed cleanly against these capability names without restructuring.

However, several critical behavioral and security invariants enforced by the Rust API and tested in `check-review.py` / Playwright are missing or slightly misstated. Addressing the **must-fix** items below will prevent future delta proposals from accidentally regressing invitation security, task reminders, recurring resource limits, or booking synchronization.

---

## Findings

### Must-Fix

1. **Missing trusted-directory auto-linking vs. mailed-link claim boundary (and series-only guest edits)**
   - **File:** `openspec/specs/invitations-rsvp/spec.md`
   - **Issue:** `Guest responses` states that guests can answer via `/events/{id}/rsvp` or `/invites/{token}/rsvp` without distinguishing who can use the authenticated `/events/{id}` routes. In `apps/api-rs/src/invitations.rs` and `apps/api-rs/migrations/007_review_fixes.sql` (verified by `apps/api-rs/scripts/check-review.py`), only `trusted_directory_member` accounts (admins or users assigned to a department or managed group in the organizer's organization) are auto-linked (`attendee.user_id`) on invite. Self-registered accounts not in `trusted_directory_member` receive `404` on `/events/{id}` and `/events/{id}/rsvp` until they claim the invitation via the mailed `/invites/{token}` link while signed in with the matching email; a different signed-in account using the bearer link can submit an RSVP/proposal without gaining in-app access. Additionally, `invitations.rs` rejects guest-list edits on single occurrences (`scope=this`) with `422`.
   - **Concrete fix:** Add requirements/scenarios in `openspec/specs/invitations-rsvp/spec.md` covering: (a) automatic in-app access for trusted directory members vs. required mailed-link claim for untrusted/self-registered accounts with the same email, (b) bearer-link submission by a different account not granting in-app access, and (c) rejecting guest-list changes on single-occurrence edits (`scope=this`).

2. **Omitted task reminders, task due dates/edits/deletes, and `/notifications` endpoints**
   - **File:** `openspec/specs/tasks-notifications/spec.md`
   - **Issue:** `Personal tasks` only describes creating and completing tasks, and `Reminder delivery` only covers **event** reminders. In reality (`apps/api-rs/src/routes.rs`, `apps/api-rs/src/alarms.rs`, `apps/web/e2e/m4.e2e.ts`), tasks also support optional `due` and `reminder` timestamps, editing, and deletion, and incomplete tasks with a due `reminder` produce an in-app notification (`Nhắc việc: <title>`). The spec also omits the `/notifications` and `/notifications/{id}/read` endpoints, the event reminder offset bounds (`0..=40320` integer minutes), and invalidation of pending queued email reminders when an event is edited or deleted (`alarms::invalidate`).
   - **Concrete fix:** Expand `Personal tasks` to cover due dates, task reminders, editing, and deletion; expand `Reminder delivery` to include both event reminders (in-app/email, `0..=40320` integer-minute validation, invalidation on edit/delete) and task reminders (in-app only, suppressed once completed), and reference `/notifications` and `/notifications/{id}/read`.

3. **Missing 366-day recurring resource reservation cap, adjacent-booking allowance, and projected resource-calendar privacy**
   - **File:** `openspec/specs/resources-rooms/spec.md`
   - **Issue:** `Exclusive reservations` omits three core rules enforced in `apps/api-rs/src/events.rs`, `apps/api-rs/migrations/005_resources_schedules.sql`, and `apps/web/e2e/m4.e2e.ts` / `booking.e2e.ts`: (a) recurring events reserving a room or equipment must end within 366 days of the first occurrence (`422 Resource series must end within 366 days`); (b) exclusion uses half-open `[)` ranges, so back-to-back reservations are permitted; and (c) viewing a resource calendar projects reservations from other calendars, but masks them as `Bận` (and excludes them from text search) whenever the viewer lacks `details` access to the source calendar.
   - **Concrete fix:** Add explicit clauses and scenarios under `Exclusive reservations` (or a new requirement for resource calendars) covering the 366-day horizon cap for recurring resource series, back-to-back allowance, and `Bận` masking for projected events without source-calendar `details` access.

4. **Missing daily-cap scenario, host-event synchronization, and lost-access cancellation rule for bookings**
   - **File:** `openspec/specs/booking-pages/spec.md`
   - **Issue:** `Publish bookable times` mentions buffers and a daily cap (`maxPerDay`), and `Reserve a slot` says "enforce capacity on write", but the only scenario tests two visitors racing for the same start time—there is no scenario for `maxPerDay` or buffer enforcement in the schedule's local timezone. The spec also omits `GET /public/{slug}` and key lifecycle behaviors verified in `apps/api-rs/src/schedules.rs` and `apps/api-rs/scripts/check-review.py`: (a) host edits/deletes on the linked event stay synchronized with `/bookings/{token}` and send update/cancel mail (with bookings restricted to single timed events edited with `scope=all`), (b) deleting the host's calendar cancels confirmed bookings and emails visitors, and (c) if the host loses `edit` access to the schedule's calendar or disables the schedule, new bookings and reschedules fail while existing visitors can still cancel via `DELETE /bookings/{token}`.
   - **Concrete fix:** Reference `GET /public/{slug}`, add a scenario for daily-cap (`maxPerDay`) and buffer enforcement, and add scenarios under `Manage a reservation` for host-side event sync/calendar deletion and visitor cancellation surviving host access loss or schedule disablement.

---

### Should-Fix

5. **Inaccurate `/adjustments` display wording, missing `off -> all` moon-toggle rule, and missing almanac date bounds**
   - **File:** `openspec/specs/lunar-holidays/spec.md`
   - **Issue:** `Holidays and adjustments` says the calendar displays holidays and workday adjustments "from `/adjustments`", whereas calendar views actually read both holidays and merged adjustment labels from `/almanac` (supported civil range `1900-01-01` through `2099-12-31`), while `/adjustments` and `/adjustments/{id}` are the admin-only CRUD endpoints (`403` for non-admins). Also, Vietnamese holidays themselves default to `dayOff` in `/suggestions` unless overridden (`apps/api-rs/src/availability.rs`). In `Lunar display modes`, clarify that lunar mode (`key` default / `all` / `off`) is stored per-device (`localStorage`) rather than in `/me/settings`, and that activating the moon button or `L` switches `off` or `key` to `all` and `all` to `key` (`apps/web/src/components/CalendarApp.tsx`). Touch-device tap on a day number also shows a full lunar tooltip (`apps/web/e2e/v2.e2e.ts`).
   - **Concrete fix:** Update `Holidays and adjustments` to distinguish `/almanac` (read, 1900–2099, holidays + merged adjustments) from `/adjustments` / `/adjustments/{id}` (admin CRUD) and note holiday default `dayOff` behavior. Update `Lunar display modes` to specify `key` as default, device-local storage, and the `off -> all -> key` toggle behavior.

6. **Missing `/me/settings` (account preferences & working hours) and `/calendars` CRUD / protected-calendar rules**
   - **Files:** `openspec/specs/auth-sessions/spec.md`, `openspec/specs/calendar-sharing/spec.md`
   - **Issue:** `/me/settings` (`GET`/`PUT` for `timezone`, `locale`, `theme`, `showSolarTerms`, `showAuspicious`, `workingHours`, `hiddenCalendarIds` in `apps/api-rs/src/routes.rs`) is not referenced by any spec despite multiple capabilities depending on it. Likewise, calendar creation/update/deletion (`POST /calendars`, `PUT /calendars/{id}`, `DELETE /calendars/{id}`) and the rule that primary calendars and resource calendars cannot be deleted (`403 Calendar protected`, verified in `check-review.py`) are missing. In `calendar-sharing/spec.md`, it is also worth noting that `PUT /calendars/{id}/acl` replaces the full grant list and that `effectiveRole` is the maximum of `orgDefault` and matching user/group grants.
   - **Concrete fix:** Add an account-settings requirement referencing `/me/settings` in `auth-sessions/spec.md` (or a dedicated capability), and add calendar CRUD + protected-calendar rules and full-replacement ACL semantics to `calendar-sharing/spec.md`.

7. **Incomplete `Tìm người` overlay rules and missing `resourceIds` support on `/availability` & `/suggestions`**
   - **File:** `openspec/specs/availability/spec.md`
   - **Issue:** `Find people overlays` omits several implemented behaviors (`apps/web/src/lib/people.ts`, `apps/web/src/components/usePeople.ts`): (a) room/resource calendars are excluded when resolving a colleague's access, (b) known detailed event intervals are subtracted from `/availability` busy blocks so nothing is drawn twice, (c) overlay blocks are read-only, persisted per account on the device, and hidden offline, and (d) colleagues with `none` access remain listed with a no-access label. Additionally, `Common openings` only mentions participants, whereas both `/availability` and `/suggestions` also accept `resourceIds` (`apps/api-rs/src/availability.rs`).
   - **Concrete fix:** Expand `Common openings` to mention optional `resourceIds` alongside `userIds`, and add room-calendar exclusion, busy-interval deduplication, read-only/offline-hidden behavior, and `none`-access display to `Find people overlays`.

8. **Missing event kinds (`focusTime`/`outOfOffice`), search busy-calendar exclusion, and ICS limits/extensions**
   - **File:** `openspec/specs/calendar-events/spec.md`
   - **Issue:** The spec omits event kinds (`event`, `focusTime`, `outOfOffice`, where `outOfOffice` is always busy regardless of `busy`), does not state that `/occurrences?search=...` omits `busy`-only calendars completely rather than returning `Bận` blocks (`apps/api-rs/src/events.rs`), and omits the ICS custom properties (`X-VIETCALENDAR-LUNAR`, `X-VIETCALENDAR-KIND`, `X-VIETCALENDAR-TZID`), `VALARM` round-trip, and import limits (5 MiB body / 500 events, `apps/api-rs/src/http.rs` and `check-review.py`).
   - **Concrete fix:** Document event kinds/busy semantics under `Timed and all-day events`, clarify busy-calendar exclusion under `Occurrence search`, and note `X-VIETCALENDAR-*` / `VALARM` support and the 5 MiB / 500-event import limits under `Calendar interchange`.

9. **Incomplete quick-create, event popover, and drag-move undo coverage**
   - **File:** `openspec/specs/web-ui/spec.md`
   - **Issue:** `Quick calendar edits` mentions range creation and delete undo, but omits quick-create type tabs (`Sự kiện`, `Việc cần làm`, `Lịch hẹn`), non-modal anchored event popovers (`Chi tiết sự kiện`), and undo (`Hoàn tác`) for drag-moved events (`apps/web/e2e/v2.e2e.ts`). `Keyboard and theme` only samples `T`/`N`/`C`, omitting view keys (`D`/`W`/`M`/`Y`/`A`, `1`–`5`), `J`/`K`/`P`/arrows, `/`, `V`, `B`, `Z`, `?`, and `Esc` (`apps/web/src/components/Shortcuts.tsx`).
   - **Concrete fix:** Add quick-create type tabs, non-modal event popover, and move-undo to `Quick calendar edits`, and broaden the shortcut requirement wording to reference the shortcut set shown in `?`.

10. **CI does not validate archived changes**
    - **File:** `.github/workflows/ci.yml`
    - **Issue:** Line 36 runs `openspec validate --all --strict`, which validates active changes and specs (`change: 0, spec: 12`) but skips `openspec/changes/archive/`.
    - **Concrete fix:** Also run `openspec validate --archived --strict` in the `Validate OpenSpec` step so archived task checklists are checked in CI.

---

### Nit

11. **Short `## Purpose` sections below the OpenSpec template's 50-character guideline**
    - **Files:** `openspec/specs/auth-sessions/spec.md`, `openspec/specs/booking-pages/spec.md`, `openspec/specs/pwa-offline/spec.md`, `openspec/specs/web-ui/spec.md` (and several other specs right around 50 chars)
    - **Issue:** OpenSpec's `spec.md` template recommends 1–2 sentences (50+ characters) explaining capability scope. Several specs use brief fragments under 50 characters.
    - **Concrete fix:** Expand each `## Purpose` to 1–2 full sentences stating what the capability owns and excludes.

12. **Mixed API-path and web-route inline notation**
    - **Files:** `openspec/specs/booking-pages/spec.md`, `openspec/specs/invitations-rsvp/spec.md`
    - **Issue:** `openspec/config.yaml` states that paths in specs are relative to `/api/v1`, but `/book/{slug}` is a web route while `/public/{slug}/slots` is an API path, and `/bookings/{token}` / `/invites/{token}` exist as both web routes and API endpoints.
    - **Concrete fix:** Label web routes explicitly (e.g., "web route `/book/{slug}`") to keep them distinct from `/api/v1`-relative API paths.

13. **No `rules:` block in `openspec/config.yaml`**
    - **File:** `openspec/config.yaml`
    - **Issue:** `context` is well-written, but adding a concise `rules:` section (for `specs` and `proposal`) would guide future `/opsx:propose` runs on Vietnamese terminology, OpenAPI schema ownership, and API-vs-web-route notation.
    - **Concrete fix:** Add a short `rules:` block under `openspec/config.yaml`.

14. **Retroactive archive summaries omit `## Capabilities` / `## Impact` and `.openspec.yaml` `created:`**
    - **Files:** `openspec/changes/archive/2026-12-04-phase-one-build/*`, `openspec/changes/archive/2026-12-05-rust-backend-port/*`, `openspec/changes/archive/2026-12-05-ui-v2-redesign/*`
    - **Issue:** All three archived changes use `skip_specs: true` and minimal `Why` / `What Changes` sections without `## Capabilities` or `## Impact` from the `spec-driven` proposal template. While valid for historical backfill summaries, adding a note that they are retroactive summaries and listing affected capabilities would improve traceability.
    - **Concrete fix:** Add a one-line backfill note and `## Capabilities` / `## Impact` sections to each archived `proposal.md`.

15. **Clarify accent-sensitive directory and contact search**
    - **File:** `openspec/specs/contacts-directory/spec.md`
    - **Issue:** Unlike `/occurrences` (which folds Vietnamese diacritics including `đ`/`Đ`), `/directory/*` and `/contacts` currently use case-insensitive substring matching (`strpos(lower(...), lower($2)) > 0` in `apps/api-rs/src/routes.rs`).
    - **Concrete fix:** Note that directory and contact filtering is currently case-insensitive substring matching so future proposals do not assume diacritic folding already exists there.

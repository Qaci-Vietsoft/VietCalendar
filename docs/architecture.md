# Local architecture

Use a pnpm TypeScript workspace. React with Vite serves a small client-side PWA with install manifest, icons, service worker, Vietnamese translation catalog and Intl formatting. Responsive calendar interactions and offline reads need client state; this local demo has no server rendering requirement. Fastify runs the JSON API and serves the built client from the same origin. PostgreSQL supports transactional reservations, range indexes and durable jobs. Mailpit captures SMTP locally.

| Planned path | Responsibility |
| --- | --- |
| apps/web | Views, form state, drag interactions, account-scoped IndexedDB snapshots |
| apps/api | HTTP, authorization, SQL migrations, seed, background email and alarm delivery |
| packages/shared | Generated OpenAPI client/types, pure time and lunar functions, fixtures |
| docs/api-contract.yaml | Authoritative wire types for mocks and server validation |

## Local startup target

From a fresh checkout with Docker Compose, run `docker compose up --build`. Compose starts postgres with a named volume, Mailpit with SMTP at mailpit:1025, and the app after database readiness. The app migrates and idempotently seeds before serving localhost:3000; inspect mail at localhost:8025. Bind published ports to loopback. Seed stable IDs for an admin, two colleagues (one in another zone), a room, projector, contacts, sample lunar series, appointment schedule and events relative to first launch. Document credentials alongside the launch command in the implementation README. Restart preserves user edits.

## Persistence and access

| Relations | Keys and invariants |
| --- | --- |
| organization, department, app_user, org_group, group_member | Organization FKs on directory rows, unique normalized email, hashed password, group/user composite key. Self-registration joins the demo org as a member. |
| session, user_settings, working_window, contact | Expiring opaque cookie backed by hashed session token; HttpOnly, SameSite, origin checks for writes. Private preferences and contacts by user. Windows use ISO weekday and local HH:mm within one day. |
| calendar, calendar_grant | Owner FK, org default, unique grant per calendar/principal. Highest applicable org/group/user grant wins. Owner alone deletes calendar; primary and resource calendars protected. |
| event, event_exception | Stable ID and ICS UID, organizer FK, calendar FK, start/end and zone or civil date span, recurrence definition, busy flag, kind, sequence. Unique exception per series and original start, storing cancellation or replacement. |
| attendee, proposal, event_resource | Unique normalized guest email per series, optional user FK, answer/note and private invitation token digest. Latest proposal per attendee. Resource join unique per event/resource. |
| resource, reservation | One calendar per resource. Per-occurrence active reservations use exclusion constraint on resource ID and overlapping tstzrange (btree_gist). |
| schedule, schedule_window, booking | Unique public slug, host/calendar, time zone, windows, buffers, daily cap. Confirmed booking links event, guest, digest of random management token and padded interval. |
| day_adjustment, task, alarm, notification, outbox | Unique org/date adjustment. Tasks and notices owned by user. Alarm/outbox unique by occurrence, revision, recipient and channel; transactional job enqueue with retry and stale-revision check. |

Details allows event reads and export. Edit adds writes/import. Manage adds ACL and calendar metadata. Busy access exposes calendar identity and merged anonymous intervals. For busy-only calendars, occurrences returns synthetic opaque block IDs and a localized busy label with normalized kind, and search omits these blocks. Event lookups recheck details. Availability for an org colleague exposes aggregate intervals if their primary calendar grants busy access; personal calendar contents contribute anonymously. Only organizer/editors see the response dashboard. Invitees can read their own invitation and respond. Only admin writes adjustments. Hosts own schedules. Public and email management routes validate tokens scoped to one guest/booking; exclude those routes from cache and logs. Invalidate account cache on logout, account switch and online ACL refresh.

## Expansion and scheduling

Use half-open ranges. Query windows up to 366 days support the year view. Instantiate RRULE in IANA event zone from local DTSTART, preserve elapsed duration for timed items and civil day count for date-only items. Support DAILY/WEEKLY/MONTHLY/YEARLY with INTERVAL, BYDAY, BYMONTH, BYMONTHDAY and COUNT or UNTIL. Reject unsupported parts with 422. Apply RFC invalid-date and nonexistent-time skipping. Instance key encodes original recurrence start and survives moves. Look back by event duration and union exceptions intersecting the query by effective time before deduplicating. For scope this/following require instanceKey; omit for all. This writes an override. Following splits before that key, allocates a new series, partitions exceptions by original start and adjusts remaining count. All replaces the master, retaining exceptions for surviving keys. Scope deletion cancels one, truncates, or removes the series.

Calculate Vietnamese lunar dates locally at UTC+7 using new moons and solar longitude, assigning month 11 around the winter solstice and the leap month by absence of a principal solar term. Maintain a tested conversion range of 1900–2099 and reject unsupported almanac windows with 422 (the client displays an unavailable marker). For lunar repeats, scan candidate Vietnamese civil dates from the anchor, match day, optional yearly month and leap policy, then construct the occurrence at anchor wall time (lunar timed events use Asia/Ho_Chi_Minh). Missing dates skip. Almanac decorates cells with fixed and lunar holiday names, demo-year published days off, optional solar terms and traditional day/hour tables. Keep the local implementation or dependency license and attribution with its source. Verify Tết, mid-autumn and the leap second month beginning 22/03/2023.

Free/busy unions busy events, accepted guest meetings and active reservations. Suggestions intersect per-user local windows converted to instants, apply holidays and day overrides (working-day overrides use standard weekday hours), subtract busy unions, and return earliest fitting slots on a 15-minute grid. Resource calendars project reserved occurrences. Resource series must end within 366 days from the first occurrence; reject unbounded/longer bookings explicitly. Expand and reserve the entire allowed series atomically on create/move/split/import. Return 409 on overlap.

Public slots intersect schedule windows with host availability and enforce padding on both sides. Daily cap counts confirmed bookings by start date in schedule zone. Lock host and relevant user scheduling rows in stable order across event and booking writes; recheck busy intervals, padded reservations and cap inside the transaction. Rescheduling excludes its own old reservation and replaces it only on commit. Email an absolute local management URL after commit through the outbox.

## Interchange and delivery

Treat ICS UID as calendar-local import identity. Parse VEVENT, TZID/VTIMEZONE, RRULE, EXDATE and RECURRENCE-ID; reject unsupported recurrence and malformed files atomically. Preserve lunar rules using a versioned X-VIETCALENDAR-LUNAR JSON property carrying the LunarRule object. External readers may show only the anchor. Invitation messages carry text/calendar REQUEST or CANCEL with stable UID, sequence and organizer/attendee addresses. [iCalendar specification](https://www.rfc-editor.org/rfc/rfc5545)

API arrays in query strings use repeated parameter names. Date-time strings include offsets, date-only values are ISO dates. Window ends, durations, buffer bounds, unique attendees, yearly lunar month and resource references are server validated. Date ranges return sorted arrays for this seeded dataset. Frontend caches only successful authorized range snapshots and assets. Offline snapshots show last retrieval time; reconnect refreshes before enabling edits.

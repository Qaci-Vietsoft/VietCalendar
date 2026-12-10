# Review: Rust API (`apps/api-rs`)

Reviewed `main` at `1625da0`. No code was changed.

**How findings were checked.** "Reproduced" means observed against a local Compose build of this commit. "Inspection" means read from the code and not executed. "Parity" means the removed TypeScript API behaved the same way, so the port did not introduce it. Paths are relative to `apps/api-rs/src/` unless they start with `apps/` or `docs/`.

**Checked with no problem found**

- Lunar data: all 73,049 days from 1900 to 2099 match the original TypeScript implementation (lunar date, leap flag, solar term, auspicious day and hours).
- Recurrence: 500 random RRULE cases (4 time zones, timed and all-day, one-year window) produced the same instance keys as the shared TypeScript expansion. Lunar *recurrence* was not fuzzed.
- SQL injection: values are bound parameters. Every `format!` into SQL inserts a constant fragment.
- Tokens: session, invite and booking tokens are 256 bits from a CSPRNG, stored as SHA-256 digests. Passwords use bcrypt cost 10 over a SHA-256 prehash.
- Ownership checks on calendar, event, contact, task, notification, schedule and adjustment routes. Exceptions are listed below.
- Room exclusion and booking daily cap: writes are serialised by one advisory lock, and exclusion constraints back up reservations and bookings. This was checked by inspection, not by a new load test.

## Blockers

### B1. One reminder offset stops alarms for every user (reproduced)

`alarms.rs:23-24`, `docs/api-contract.yaml:2175`, `ics.rs:479`

`minutesBefore` has no maximum. The alarm query casts it with `::int`, so one stored value above 2³¹−1 makes the whole query fail. Every tick then logs `Alarms unavailable`, and no in-app, email or task reminder is delivered to anyone until the row is removed by hand.

Two ways in, both reproduced:

- `POST /events` with `"minutesBefore": 3000000000`, by any registered user on their own calendar.
- ICS import with `TRIGGER:-P999999W`.

A value such as `10.0` passes JSON Schema `integer` and should fail the same cast (inspection). Large values that still fit in `int` make each tick expand centuries of instances while holding the write lock.

**Fix.** Add `maximum` (for example 40320) to the contract, enforce it and integer representation in `time::validate` so import is covered, and clamp or delete existing rows in a migration. Also run each event's alarm work in a savepoint, so one bad row is logged and skipped.

### B2. One `/suggestions` request kills the server (reproduced)

`availability.rs:151-164`, `db.rs:96-99`, `docs/api-contract.yaml:2431`

`int(durationMinutes) * MINUTE` is unchecked and wraps in release builds. A chosen value gives a large negative duration, so `while t + duration <= end` runs for billions of steps and pushes a slot each time.

- `{"userIds":[],"resourceIds":["room-sen"],"range":{one day},"durationMinutes":576460736303423488}`: the container (capped at 512 MB for the test) was OOM-killed, exit 137.
- `durationMinutes: 153722867280913`: the handler panicked in `iso()` and the connection was dropped.

Registration is open, so anyone who can reach the server can do this. `docker-compose.yml` sets no restart policy.

**Fix.** Reject `durationMinutes` outside 1..=1440 before multiplying (contract and code). Set `overflow-checks = true` for the release profile. Make `iso()` return a `Result`.

## Should-fix

### Security

**S1. bcrypt runs under the global write lock** (reproduced). `http.rs:216-219`, `routes.rs:49-66`. Login and register are POSTs, so `crypt()` runs while holding `pg_advisory_xact_lock`. Under 60 concurrent bad logins, an unrelated write took 2.6 s instead of under 10 ms and `GET /me` took 1.8 s, because waiting requests also use up the 20-connection pool. There is no rate limit.
*Fix:* do not take the write lock for `/auth/*`, hash outside the transaction, and rate-limit auth by IP and account.

**S2. Invitations can be claimed by registering the address** (inspection, parity). `routes.rs:49-62`, `events.rs:150`, `events.rs:446`. Email is never verified, and attendee access is matched on email alone. Anyone who registers an external guest's address sees that guest's invited events, with details and guest list, and can RSVP as them.
*Fix:* verify email before granting attendee access, or link attendees to accounts only through the invite token.

**S3. Public and mail-sending paths have no abuse limits** (inspection, parity). `schedules.rs:217-246`, `invitations.rs:94-139`, `routes.rs:42-70`. Unauthenticated booking accepts any email, sends mail to it and fills the host's calendar. `name` is limited only by the 1 MB body cap. Guest counts are unlimited. Passwords have no minimum length.
*Fix:* rate-limit booking and register, set `maxLength`/`maxItems` in the contract, and require at least 8 characters for passwords.

**S4. Demo accounts are seeded unless explicitly disabled** (inspection). `main.rs:30`, `Dockerfile:26`. The image creates `admin@vietcalendar.local` with a password that is public in the repository, unless `SEED_DEMO=0`.
*Fix:* default to no seed and set `SEED_DEMO=1` in the local Compose file.

**S5. HTTPS deployment is broken and the cookie is not `Secure`** (403 reproduced with an `https` Origin; parity). `http.rs:192`, `routes.rs:75`, `routes.rs:114`. The Origin check accepts only `http://{Host}`, so behind a TLS proxy every browser write returns 403.
*Fix:* compare Origin with the origin of `PUBLIC_URL`, and add `Secure` when that is `https`. While there, send `X-Content-Type-Options: nosniff`, `Referrer-Policy: no-referrer` and `frame-ancestors 'none'`.

**S6. Bookings continue after the host loses calendar access** (reproduced). `schedules.rs:217-235`. Edit access is checked only when the schedule is saved. After the grant was removed, a public booking still wrote an event into that calendar.
*Fix:* check the owner's `edit` access in `load(.., public=true)` and on reschedule.

### Data correctness

**S7. Bookings and their events drift apart** (host delete reproduced; the rest inspection). `schedules.rs:294-301`, `events.rs:287-294`.
- Deleting the booking's event leaves the booking `confirmed`. It still blocks the slot, and the visitor gets no cancellation.
- Moving that event does not move the booking.
- A visitor reschedule patches `event.body` directly without `reserve()` or alarm invalidation, so a room the host added stays reserved at the old time, and host-added guests are not told.

*Fix:* route booking-linked event changes through one function that updates both and sends mail, and route booking reschedules through `events::route`'s reserve and invalidate steps.

**S8. Editing a truncated series can hide the whole event** (reproduced). `events.rs:287-294`. Delete "this and following", then edit "all" with a start after the cut: the PUT returns 200 and the event no longer appears anywhere, because `stop_key` is unchanged.
*Fix:* on `scope=all`, shift `stop_key` with the series or reject a start at or after it. Apply the same check to the inherited `stop_key` on a second split (`events.rs:245`).

**S9. A modified occurrence cannot be cancelled after the guest list changes** (reproduced, parity). `invitations.rs:91`, `events.rs:183-198`. Move one occurrence, add a guest to the series, then delete the moved occurrence: 422 "Change guests for the whole series". The stored exception keeps the old guest list.
*Fix:* rewrite `guests` in exceptions on `scope=all`, and skip the equality check for cancellations.

**S10. Export of a series cut at its first occurrence cannot be re-imported** (reproduced). `events.rs:218`, `ics.rs:132-146`. It writes `RRULE:...;COUNT=0`, which the importer rejects, so the whole file fails.
*Fix:* delete the old event when the split is at the first occurrence, and skip zero-count series in export.

**S11. Deleting a resource calendar returns 500** (reproduced, parity). `routes.rs:203-208`. The foreign key from `resource` fails. `docs/architecture.md` says resource calendars are protected.
*Fix:* return 403 "Calendar protected" when a `resource` row points at the calendar.

**S12. Deleting a calendar sends no cancellations** (inspection, parity). `routes.rs:207`. The cascade removes events, schedules and bookings. Guests and visitors keep them as confirmed.
*Fix:* enqueue CANCEL mail for each event and booking before the delete.

**S13. Invitation mail describes recurring events wrongly** (inspection, parity). `mail.rs:36-68`. `DTSTART` is in UTC next to an `RRULE`, so occurrences shift by an hour across DST in the recipient's calendar and `BYDAY` can land on the wrong day. Lunar series are sent as a single event. Existing exceptions are not included for newly added guests.
*Fix:* reuse the `TZID` formatting and exception output in `ics.rs`. For lunar rules, send expanded `RDATE`s or say in the mail that the event repeats.

### Availability and robustness

**S14. Slow work holds the single write lock** (inspection). `alarms.rs:21-57` expands every event with reminders every 15 s under the lock. `ics.rs:607-688` imports up to 5 MB, one query per row, under the lock. `mail.rs:121-143` keeps an outbox row locked during SMTP (10 s timeout), and a write that deletes that row (`alarms::invalidate`, `notify`) waits for it while holding the global lock, which stalls all writes. Mail also sends at most one message per 500 ms tick.
*Fix:* claim outbox rows (set `next_attempt` ahead and commit) before sending, drain several per tick, cap events per import, and lock per calendar or resource instead of globally.

**S15. Expansion cost is unbounded and runs on async workers** (inspection). `events.rs:324-346`, `availability.rs:36-60`, `ics.rs:583-603`. Each read expands every series from its first start to the query end, including public `/public/{slug}/slots`. A series dated far in the past, an availability range far in the future, or an `EXDATE` far ahead means hundreds of thousands to millions of synchronous iterations.
*Fix:* restrict event and query years (for example 1900–2099), skip ahead to the query start for rules without `COUNT`, and cap instances per request.

### Maintainability

**S16. Untyped `Value` plumbing and thin tests** (inspection). `db.rs:62-95`, `db.rs:105-170`. `int`, `text` and `flag` turn wrong types into `0`, `""` or `false`, and `query` binds a mismatched value as `NULL`. B1 and B2 both come through this. Rust tests cover only calendar fixtures (`fixtures.rs`). The handoff says the old integration scenarios ran through a temporary adapter that is not in the repository, so ACL, scoped edits and concurrency have no committed server-level tests beyond the contract and Playwright runs.
*Fix:* deserialize request bodies into typed structs, and commit integration tests for ACLs, split/exception cases, booking concurrency and the findings above.

## Nits

- `events.rs:446`, `routes.rs:23-31`: `occurrences` calls `access`, which reloads all calendars, once per requested ID, and loads exceptions once per event. Load each once.
- `routes.rs:23`: `calendars()` does not filter by organization. This is harmless with one organization.
- `routes.rs`, `db.rs`: expired sessions are never deleted.
- `routes.rs:63`: login skips bcrypt for unknown emails, so timing reveals accounts. Register's 409 reveals them too.
- `db.rs:47-55`: foreign-key violations and invalid text such as `\u0000` return 500 instead of 409 or 422.
- `http.rs:257-264`: errors on token routes miss `Cache-Control: no-store`.
- `ics.rs:286-300`: a UTF-8 BOM makes import fail with "Not an iCalendar file". Folding inside a multibyte character, which RFC 5545 allows, is rejected as invalid encoding.
- `ics.rs:593-602`: one `EXDATE` that matches no instance rejects the whole file. Consider ignoring it.
- `mail.rs:32`, `ics.rs`: `UID` is written unescaped in mail but escaped in export and not unescaped on import, so a UID containing `,` or `;` is duplicated on round trip.
- `mail.rs:17-22`: `Url::join` with an absolute path drops any path prefix in `PUBLIC_URL`.
- `mail.rs:151`: SMTP has no TLS or auth options. This is fine for Mailpit only. Permanently failing messages are retried forever.
- `main.rs:37-47`: a panic in the mail or alarm task stops it silently until shutdown. Log and restart it.
- `http.rs:46`: `/healthz` does not check the database.

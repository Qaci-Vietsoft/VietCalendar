# Desktop local-first calendars

## Startup and ownership

Open the shared SQLite store under the existing app-data resolver, which respects
`FECO_APP_DATA_DIR`. Create the singleton device account and personal calendar in one
transaction. Render the device calendar before attempting F-Eco exchange or feed refresh.
Preserve the existing F-SDK launcher handover, browser sign-in, session permissions, and
per-user F-Eco cache. The desktop uses the existing authenticated HTTP client for F-Eco.
Signing out returns focus to the device calendar. Device events and linked feed data never
upload through the F-Eco session. This change introduces no HTTP routes or anonymous
server principal.

The account registry and calendar data live in `local-accounts.db`. Calendar ownership,
external identifiers, and cache replacement are scoped by account and calendar. The legacy
cache is available from `vietcal-store::legacy` with its existing schema and account paths.

## Device calendar

Write event and bounded history entries in the same transaction. Use `vietcal-core` for
recurrence expansion, iCalendar parsing, timetable parsing, and lunar dates. An import
writes its accepted entries in one transaction. Return dated occurrences and due in-app
reminders to the desktop, which handles notification permission and delivery.

## External sources

- Google uses the secret iCal address. Outlook uses a published calendar URL.
- iCloud uses HTTPS CalDAV with an Apple Account and app-specific password, or an
  HTTPS public iCalendar feed. Generic CalDAV discovers its principal, calendar home, and
  event collections. Users can select which discovered collections to show and refresh.
- All external calendars are read-only. A refresh stages and validates all data before
  committing. A full snapshot replaces the cache; supported CalDAV sync reports apply changes
  and deletions atomically with their cursor. A failed pull keeps the previous data and last
  successful refresh time.
- Feed URLs, CalDAV server entry URLs and passwords are stored in the OS keychain.
  The registry stores opaque account IDs and source fingerprints. Provider errors omit
  request URLs and credentials.

Start one refresh scheduler on the desktop worker runtime. It runs at startup, at the
15-minute interval, and when the UI requests a refresh or detects connectivity returning.
Serialize concurrent refreshes for each source. Transient failures retry with backoff and
honor Retry-After. Removing a linked account removes its credentials and cached calendars.
Keychain failures affect only the linked source.

## Interface

Mockups live in `docs/mockups/accounts/` (index, empty, add, google, person, menu, feco).

- The header shows the storage badge (Lưu trên thiết bị). There is no File-menu account page and no settings or sync dashboard.
- Sidebar, top to bottom: **Tạo sự kiện**; **Lịch của tôi** with a + button; **Lịch người khác** with a + button; the F-Eco entry pinned to the bottom. Each calendar row is a colour dot checkbox and a name. A … button appears on hover and opens a menu with colour, rename, refresh (one-way sync) and remove.
- A checkbox shows or hides that calendar on the grid; clicking a group title toggles the whole group. Events keep their calendar colour.
- The + of Lịch của tôi opens a chooser (Google, Apple iCloud, Outlook, Khác) followed by one connect step: a secret iCal address, Apple ID with app-specific password, a published .ics address, or an .ics/CalDAV address. A failed connect keeps the dialog open with a plain error. Sync state is not shown unless a calendar needs attention, which appears as a small warning on its row.
- Lịch người khác lists organization members and people who shared a calendar. Its + opens a search box. Searching the organization needs F-Eco; people who already shared appear without it, and the section is hidden when the user has none and is not signed in.
- F-Eco sign-in is the bottom sidebar entry that opens one small dialog. Signed in, it shows the user's initials and name. Mời họp, rooms and booking pages appear only when signed in.
- Linked calendars stay read-only and refresh every 15 minutes and on Refresh.

## Rust contract

- `Store::open(root)`, `DEVICE_ACCOUNT` and `DEVICE_CALENDAR` open the device workspace.
- `accounts()`, `calendars(account)`, `occurrences(calendar, range)` and
  `event(calendar, id, instance_key)` read cached state.
  `CalendarView.writable` and `CalendarView.selected` drive editing and visibility.
- `mutate(calendar, EventMutation)`, `history(calendar, id)` and
  `restore(calendar, id, from, expected_revision)` manage device events.
- `import_ics`, `import_timetable`, `almanac` and `reminders` provide device planning tools.
- `connect(ConnectRequest)` accepts `GoogleFeed`, `OutlookFeed`, `Feed`, `ICloud`
  or `CalDav` and returns the account ID. Wrap secret fields in `Secret::new`.
- `select_calendars(account, ids)` sets the selection for a CalDAV account.
  `refresh(account)`, `start_sync()`, `reconnect()`, and `remove(account)` manage links.
  Subscribe to `StoreChange` and requery after notifications or a lagged receiver.
- F-Eco uses the existing desktop `auth` and `data` modules. F-Eco server permissions still
  gate collaboration.

## Beta

Google browser OAuth with PKCE, external calendar writes, durable external outbox
replay, and external conflict recovery are deferred to Beta. Provider permissions must
be enforced before enabling any external writes.

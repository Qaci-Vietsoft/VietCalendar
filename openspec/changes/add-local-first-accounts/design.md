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

Mockups live in `docs/mockups/accounts/` (index, empty, add, google, google-pick, outlook, apple, apple-mac, other, person, menu, feco).

- The header shows the storage badge (Lưu trên thiết bị). There is no File-menu account page and no settings or sync dashboard.
- Sidebar, top to bottom: **Tạo sự kiện**; **Lịch của tôi** with a + button; **Lịch người khác** with a + button; the F-Eco entry pinned to the bottom. Each calendar row is a colour dot checkbox and a name. A … button appears on hover and opens a menu with colour, rename, refresh (one-way sync) and remove.
- A checkbox shows or hides that calendar on the grid; clicking a group title toggles the whole group. Events keep their calendar colour.
- The + of Lịch của tôi opens a chooser (Google, Microsoft, Apple iCloud, Khác); each goes to one short step and nothing is pasted except where noted:
  - Google and Microsoft: one button (Đăng nhập bằng Google / Microsoft) opens the system browser; back in the app the user sees a list of that account's calendars, all checked, and taps Xong.
  - Apple, macOS: read the system calendars through EventKit after one operating-system permission prompt; the user checks which to show. No password.
  - Apple, Windows and Linux: Apple offers no calendar OAuth, so one screen has a button that opens Apple's page for an app-specific password, an Apple Account field and a password field, then CalDAV discovery and the same checkbox list. This is the fewest steps Apple allows.
  - Khác: one field, "Dán liên kết lịch (.ics)".
  A failed connect keeps the dialog open with a plain error. Sync state is not shown unless a calendar needs attention, which appears as a small warning on its row.
- Lịch người khác lists organization members and people who shared a calendar. Its + opens a search box. Searching the organization needs F-Eco; people who already shared appear without it, and the section is hidden when the user has none and is not signed in.
- F-Eco sign-in is the bottom sidebar entry that opens one small dialog. Signed in, it shows the user's initials and name. Mời họp, rooms and booking pages appear only when signed in.
- Linked calendars stay read-only and refresh every 15 minutes and on Refresh.

## OAuth sign-in for Google and Microsoft

Both use the system browser with the authorization-code flow, PKCE (S256), a random state and an ephemeral loopback redirect on `127.0.0.1` (random port). Cancellation, timeout or a state mismatch adds nothing. Scopes are read-only: Google `https://www.googleapis.com/auth/calendar.readonly` (plus `openid email` to label the account); Microsoft `Calendars.Read offline_access openid email`. The app never requests write scopes.

Refresh tokens are stored only in the OS keychain, keyed by account ID; access tokens stay in memory. A revoked or expired refresh token marks the account "cần đăng nhập lại" and keeps cached events. Sync is one-way: the app lists the account's calendars, pulls events (Google Calendar API v3 events with sync tokens; Microsoft Graph calendarView delta) and never writes back. Removing the account deletes the token and cache.

**App registrations (owner action; this change creates none).** Google and Microsoft both require the product owner to register VietCalendar:

- Google: a Google Cloud project with the Calendar API enabled, an OAuth consent screen (calendar.readonly is a sensitive scope and needs Google verification for public use) and an OAuth client of type Desktop app. The app needs the client ID; a client secret is issued but treated as non-confidential and may be embedded.
- Microsoft: a Microsoft Entra app registration (multi-tenant and personal accounts) with a public client redirect `http://localhost` and delegated permission `Calendars.Read`. The app needs the Application (client) ID and the authority (`common`).

Values are read from build-time configuration (for example `VIETCAL_GOOGLE_CLIENT_ID`, `VIETCAL_MS_CLIENT_ID`), never from user input and never committed with secrets. Until a client ID is configured, that provider's sign-in button is hidden and Khác remains available.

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

External calendar writes, durable external outbox
replay, and external conflict recovery are deferred to Beta. Provider permissions must
be enforced before enabling any external writes.

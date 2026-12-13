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

## External sources and two-way sync

- Google and Microsoft connect by OAuth (below). Apple uses CalDAV with an Apple Account and app-specific password on Windows and Linux, and EventKit on macOS. "Khác" is a pasted `.ics` link.
- Google, Microsoft and Apple calendars are two-way where the provider grants write access to that calendar: events created, edited or deleted in VietCalendar are written back. Shared or subscribed calendars without write access (holidays, shared-with-me) and every `.ics` link are read-only and marked with a lock.
- A local write commits to SQLite first and appears at once, together with a durable outbox record, then a worker sends it. Reads also come from SQLite.
- Conflicts are last-writer-wins on the provider's version tag: Google `etag` (`If-Match`), Microsoft `changeKey` / Graph `If-Match`, CalDAV `ETag` (`If-Match`). On 412 or a stale tag the worker re-fetches the remote event, reapplies the user's pending edit on top and retries once. If the remote event was deleted, a pending edit recreates it. The user's edit is never dropped silently: while an event is not confirmed it shows a small "chưa đồng bộ" mark, and a failed send keeps it and offers "Thử lại".
- Offline writes queue durably in the outbox and replay in order when the source is reachable, using a stable operation ID; an unknown outcome for a create is reconciled by a client-generated ID (Google `id`, Graph `transactionId`, CalDAV resource name) before retrying.
- Pulls use sync tokens or deltas (Google `syncToken`, Graph delta, CalDAV sync-collection / ETag listing), are applied atomically with the cursor, and an expired cursor causes a full rescan that preserves unsent edits. A failed pull keeps previous data and the last successful time.
- Refresh runs at startup, every 15 minutes, on "Đồng bộ lại" and when connectivity returns; work is serialized per account and honors Retry-After with capped backoff.
- Secrets (refresh tokens, app passwords, `.ics` URLs) live only in the OS keychain; the registry stores opaque IDs. Provider errors omit URLs and credentials. Removing an account deletes its credentials, cache and outbox (confirm if unsent edits exist).

## Interface

Mockups live in `docs/mockups/accounts/`: index, accounts-collapsed, account-menu, event, unsynced, pick, add, google, google-pick, outlook, apple, apple-mac, other, person, menu, feco, empty.

- The header shows the storage badge (Lưu trên thiết bị). There is no account page or sync dashboard.
- Sidebar: **Tạo sự kiện**; **Lịch của tôi** with a + button; **Lịch người khác** with a + button; the F-Eco entry at the bottom.
- In Lịch của tôi, **Cá nhân** (device) comes first, then one **header row per account** (provider icon, email, collapse arrow, … menu) with that account's calendars indented below as colour-checkbox rows. A "Lịch .ics" group holds pasted links. Read-only calendars show a small lock. The … menu of an account has **Đồng bộ lại**, **Chọn lịch…** (reopens the calendar checklist, `pick`) and **Gỡ tài khoản**. A calendar row has its own hover … menu (colour, rename, refresh, remove from view).
- A checkbox shows or hides a calendar on the grid and an account header's checkbox-less title toggles collapse; events keep their calendar colour.
- A row whose events are waiting shows "chưa đồng bộ"; a toast offers "Thử lại ngay". Nothing else about sync is shown.
- The event dialog has a **Lịch** dropdown grouped by account, defaulting to the last used writable calendar; read-only calendars are listed dimmed with a lock and cannot be selected.
- + chooser: Google, Microsoft, Apple iCloud, Khác. Google/Microsoft: one sign-in button, then the calendar checklist. Apple macOS: EventKit permission prompt then checklist. Apple Windows/Linux: a button that opens Apple's app-password page, Apple Account and password fields, then the checklist. Khác: one field.
- Lịch người khác and F-Eco entry are as before: people who shared appear without F-Eco, organization search and collaboration need F-Eco sign-in.

## OAuth sign-in for Google and Microsoft

System browser, authorization-code flow, PKCE (S256), random state and an ephemeral loopback redirect on `127.0.0.1`. Cancellation, timeout or a state mismatch adds nothing. Scopes: Google `https://www.googleapis.com/auth/calendar` (read and write events; `calendar.events` plus `calendar.readonly` is an acceptable narrower pair) with `openid email`; Microsoft `Calendars.ReadWrite offline_access openid email`. Refresh tokens only in the OS keychain keyed by account ID; access tokens in memory. A rejected refresh token marks the account "cần đăng nhập lại", keeps cached events and keeps the outbox for after re-sign-in.

**App registrations (owner action).** See `docs/oauth-setup.md`. Google needs a Cloud project with Calendar API, a consent screen and a Desktop-app OAuth client; Microsoft needs an Entra app registration with public client redirect `http://localhost` and delegated `Calendars.ReadWrite`, no secret. Values come from build-time configuration `VIETCAL_GOOGLE_CLIENT_ID` and `VIETCAL_MS_CLIENT_ID` (Google's client secret, if issued, is non-confidential). Without a client ID that provider's button is hidden.

## Backend and frontend contract

Ownership, so both sides can work in parallel without touching the same files:

- **Backend** owns `crates/vietcal-store/**` (store, providers `google`, `microsoft`, `caldav`, `eventkit`, `feed`, outbox and sync) and `crates/vietcal-core/**`. It exposes only the API below from `vietcal_store`.
- **Frontend** owns `apps/desktop/**`, including the adapter `apps/desktop/src/local.rs`, and must not edit `crates/vietcal-store`.
- Anything that must change in the contract is edited here first, then both sides adapt. F-Eco code (`auth.rs`, `data.rs`) stays with Frontend.

```rust
// ids are opaque newtypes
pub struct AccountId(Uuid); pub struct CalendarId(Uuid); pub struct AttemptId(Uuid);
pub enum Provider { Device, Google, Microsoft, Apple, Ics }
pub enum SyncState { Local, Idle, Syncing, Offline, ReauthRequired, KeychainLocked, Error }

pub struct AccountView { id, provider: Provider, label: String /* email or link name */,
                         sync: SyncState, last_success: Option<DateTime<Utc>>, unsynced: u32 }
pub struct CalendarView { id, account: AccountId, name: String, color: String /* #rrggbb */,
                          writable: bool, visible: bool /* shown on grid */, synced: bool /* chosen for sync */ }
pub enum EventSync { Synced, Pending, Failed } // per event, returned with occurrences

impl Store {
  async fn open(root) -> Result<Store>;
  fn subscribe(&self) -> broadcast::Receiver<StoreChange>; // Account | Calendar | Sync(account); requery on lag
  // reading
  async fn accounts(&self) -> Result<Vec<AccountView>>;
  async fn calendars(&self, a: AccountId) -> Result<Vec<CalendarView>>;
  async fn occurrences(&self, c: CalendarId, r: Range) -> Result<Vec<(Occurrence, EventSync)>>;
  async fn event(&self, c: CalendarId, id: &str) -> Result<(Event, Revision, EventSync)>;
  // connect (Google, Microsoft: OAuth; Apple: CalDAV or EventKit; Ics: link)
  async fn begin_connect(&self, r: ConnectRequest) -> Result<ConnectStep>;   // BrowserOpened(AttemptId) | NeedsCalendarChoice(AccountId) | Connected(AccountId)
  fn cancel_connect(&self, a: AttemptId);                                      // completion arrives as StoreChange
  async fn discover(&self, a: AccountId) -> Result<Vec<CalendarView>>;        // what the checklist shows
  async fn select_calendars(&self, a: AccountId, ids: &[CalendarId]) -> Result<()>; // which to sync
  // calendar presentation
  async fn set_visible(&self, c: CalendarId, v: bool); async fn set_color(&self, c: CalendarId, hex: &str);
  async fn rename(&self, c: CalendarId, name: &str);
  // events on any writable calendar (device or linked); read-only returns StoreError::ReadOnly
  async fn create_event(&self, c: CalendarId, e: EventInput) -> Result<Revision>;
  async fn update_event(&self, c: CalendarId, id: &str, e: EventInput, scope: Scope, instance: Option<&str>) -> Result<Revision>;
  async fn delete_event(&self, c: CalendarId, id: &str, scope: Scope, instance: Option<&str>) -> Result<()>;
  // sync and accounts
  async fn sync_now(&self, a: AccountId) -> Result<()>;      // push outbox, then pull
  async fn retry_failed(&self, a: AccountId) -> Result<()>;
  async fn remove_account(&self, a: AccountId, discard_unsynced: bool) -> Result<()>; // PendingChanges if unsent and !discard
  fn start_sync(&self) -> JoinHandle<()>;                      // 15-minute scheduler and reconnect
  fn last_used_writable(&self) -> Option<CalendarId>; async fn set_last_used(&self, c: CalendarId);
}
pub enum ConnectRequest { Google, Microsoft, AppleSystem /* macOS */, AppleCalDav { apple_id: String, app_password: Secret }, Ics { url: Secret } }
```

`create_event`/`update_event`/`delete_event` return once locally committed; the outbox sends later. Existing device calls (`mutate`, `history`, `restore`, `import_ics`, `import_timetable`, `reminders`, `almanac`) stay. `StoreError` adds `ReadOnly`, `PendingChanges`, `NotConfigured` (no client ID), `Cancelled`. Frontend shows `unsynced` counts, the "chưa đồng bộ" marks, and calls `sync_now`/`retry_failed`; it never talks to providers.

F-Eco uses the existing desktop `auth` and `data` modules; F-Eco permissions still gate collaboration.

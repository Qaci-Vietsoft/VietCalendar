# Desktop data and account boundary

## Startup and ownership
Open the device store synchronously under the existing app-data resolver (respect FECO_APP_DATA_DIR). In a transaction create the singleton device account and its personal calendar if absent. Render the calendar before attempting network IO. An incoming launcher handover goes to the existing F-SDK exchange asynchronously; manual F-Eco sign-in uses the existing system-browser flow. Signing out returns focus to the device group.

Move the reusable SQLite repository from apps/desktop/src/cache.rs into a shared crate (proposed vietcal-store). Keep vietcal-core domain operations and vietcal-client HTTP DTOs. Desktop owns egui presentation, import file picking, notification permission and delivery. Apply local imports as a transaction and schedule reminders from committed occurrences. Refresh feeds directly from the device. api-rs continues to authorize each existing collaboration request using the selected server account. No new HTTP routes or anonymous server principal.

## Persistence
Use a small account registry and one source-scoped cache per account under the same root. Account UUID identifies provider, display name, credential reference and verified remote identity (issuer + subject for F-Eco). Each calendar belongs to one account, has a stable local ID, remote locator, access flags and sync cursor. Events have local UUID, remote ID/href, recurrence ID, remote version, tombstone and local revision. Scope lookups, reminders, queue entries and external identifiers by account and calendar. Never match by email alone.

On upgrade, reopen the old per-subject database only after verifying its server identity. Migrate schema transactionally, preserving queue order, revision history and mappings. Keep ambiguous legacy stores unmounted until identity is established. Signing in never uploads device events. Removing a linked account clears only that account's credentials and cache; block removal while changes are pending unless the user explicitly confirms discarding them.

## Provider adapters
* Google: configurable desktop OAuth client ID, system browser, S256 PKCE, random state, ephemeral loopback listener on 127.0.0.1. Reject state mismatch, cancellation and expired attempts. Request Calendar list read and event edit scopes, discover calendars and honor accessRole. Without a client ID, prompt for the secret iCal address and subscribe read-only.
* iCloud: Apple Account address and app-specific password over TLS. Discover principal, calendar-home-set and calendar collections via CalDAV. Other CalDAV uses the supplied HTTPS server and credentials, then the same discovery and permission checks.
* Outlook: published ICS URL only. Generic ICS subscriptions replace a staged snapshot after a complete successful fetch/parse; local file import copies into a writable calendar. Preserve UIDs, recurrence exceptions, timezone and all-day dates.
* F-Eco: authenticated vietcal-client adapter. Gate invites, sharing, people, rooms and booking pages on this account and its server permissions. Offline server actions show connection status.

## Synchronization and recovery
Read from SQLite. Commit event, bounded revision and durable outbox record atomically for a writable remote calendar; device writes omit the outbox. Serialize work per source on startup, reconnect, manual refresh and every 15 minutes while running. Coalesce overlapping triggers. Replay in order with a stable operation ID. For uncertain creates reconcile via client-generated Google ID, CalDAV resource href, or server lookup before retry; unresolved outcomes need user review. Use conditional writes (Google/CalDAV ETag, server version). Pull all delta pages before advancing the committed cursor. Expired cursors trigger a staged full rescan preserving dirty rows. Honor Retry-After and use capped exponential backoff. Retain last good data and last successful timestamp after failure.

On conditional failure or remote deletion retain both the local draft and remote snapshot, pause that event, offer use-server or save-local-as-new. Resolve in a transaction. Reauthentication resumes the same identity's queue; different identity creates a separate account. A locked OS keychain pauses the adapter. Store OAuth refresh tokens, persistent session credentials, app passwords and private feed URLs only in the OS keychain. Keep access tokens in memory; redact URLs, authorization headers and callback parameters in logs. Do not persist secrets in UI preferences or error strings.

## Rust contract (proposed)
The shared crate provides a concrete Store handle. UI calls async methods on a worker runtime and receives account-scoped change notifications to request repaint. IDs below are opaque newtypes; Range is start-inclusive/end-exclusive. EventInput, Scope and Occurrence reuse vietcal-client types.

```rust
impl Store {
    async fn open(root: PathBuf) -> Result<Store, StoreError>;
    async fn accounts(&self) -> Result<Vec<AccountView>, StoreError>;
    async fn calendars(&self, account: AccountId) -> Result<Vec<CalendarView>, StoreError>;
    async fn occurrences(&self, calendar: CalendarId, range: Range) -> Result<Vec<Occurrence>, StoreError>;
    async fn mutate(&self, calendar: CalendarId, op: EventMutation) -> Result<Revision, StoreError>;
    async fn connect(&self, request: ConnectRequest) -> Result<ConnectStep, StoreError>;
    async fn refresh(&self, account: AccountId) -> Result<(), StoreError>;
    async fn resolve(&self, conflict: ConflictId, choice: Resolution) -> Result<(), StoreError>;
    async fn remove(&self, account: AccountId, discard_pending: bool) -> Result<(), StoreError>;
    fn subscribe(&self) -> Receiver<StoreChange>;
}
```

AccountView exposes ID, label, provider, sync state, pending count, last success and collaboration capabilities. CalendarView includes owner ID and read/write access. EventMutation carries Create(EventInput), Update or Delete with event ID, expected local revision, recurrence scope and optional instance key. ConnectRequest selects Launcher, FEco, Google, ICloud, Feed or CalDav; credentials are transient secret wrappers. ConnectStep returns BrowserPending, NeedSecretFeed or Connected. Completion/cancel/timeout is signaled through StoreChange with attempt ID. StoreChange also signals changed account/calendar/range, sync state or conflict. Mutation completion means locally committed; refresh completion means its sync run finished. StoreError distinguishes ReadOnly, StaleRevision, PendingChanges, Offline, ReauthRequired, KeychainLocked, InvalidSource and Storage. UI must requery after missed notifications.

## Owner decisions
Supply Google desktop client registration and consent-screen ownership; until configured, ship the read-only fallback. Confirm the proposed 15-minute refresh default and conflict-copy wording. Outlook MVP requires a published calendar URL.

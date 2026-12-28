//! Local calendar data, account credentials, and provider synchronization.

mod accounts;
mod contacts;
mod events;
pub mod legacy;
mod org;
mod providers;
mod sync;
#[cfg(test)]
mod tests;

pub use accounts::ConnectStep;
pub use events::{EventMutation, MeetingDetails, ReminderDue, Revision, UndoPoint, almanac};
pub use org::*;
pub use providers::{ConnectRequest, Secret};
use rusqlite::{Connection, OptionalExtension, TransactionBehavior, params};
use std::{
    collections::HashMap,
    path::PathBuf,
    sync::{Arc, Mutex, MutexGuard},
    time::Duration,
};
use tokio::sync::{Mutex as AsyncMutex, broadcast};
use uuid::Uuid;
pub use vietcal_client::{Event, EventInput, Occurrence, Range, Scope};

macro_rules! id {
    ($name:ident) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
        pub struct $name(Uuid);
        impl std::fmt::Display for $name {
            fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                self.0.fmt(f)
            }
        }
        impl std::str::FromStr for $name {
            type Err = uuid::Error;
            fn from_str(value: &str) -> Result<Self, Self::Err> {
                Ok(Self(Uuid::parse_str(value)?))
            }
        }
    };
}
id!(AccountId);
id!(CalendarId);
id!(AttemptId);

pub const DEVICE_ACCOUNT: AccountId = AccountId(Uuid::from_u128(1));
pub const DEVICE_CALENDAR: CalendarId = CalendarId(Uuid::from_u128(2));
pub const DEFAULT_REFRESH_INTERVAL: Duration = Duration::from_secs(45);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Provider {
    Device,
    Google,
    Microsoft,
    Apple,
    Ics,
}

impl Provider {
    pub fn supports_guests(self) -> bool {
        matches!(self, Self::Google | Self::Microsoft)
    }

    fn key(self) -> &'static str {
        match self {
            Self::Device => "device",
            Self::Google => "google",
            Self::Microsoft => "microsoft",
            Self::Apple => "icloud",
            Self::Ics => "feed",
        }
    }

    fn parse(key: &str) -> Result<Self, StoreError> {
        match key {
            "device" => Ok(Self::Device),
            "google" => Ok(Self::Google),
            "microsoft" => Ok(Self::Microsoft),
            "icloud" | "caldav" | "eventkit" => Ok(Self::Apple),
            "feed" | "google-feed" | "outlook-feed" => Ok(Self::Ics),
            _ => Err(StoreError::Storage),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SyncState {
    Local,
    Idle,
    Syncing,
    Offline,
    ReauthRequired,
    KeychainLocked,
    Error,
}

#[derive(Clone, Debug)]
pub struct AccountView {
    pub id: AccountId,
    pub label: String,
    pub provider: Provider,
    pub sync: SyncState,
    pub last_success: Option<chrono::DateTime<chrono::Utc>>,
    pub unsynced: u32,
}

/// A change its provider refused. It stays queued until the user retries or discards it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RejectedChange {
    pub calendar: CalendarId,
    pub event_id: String,
    pub title: String,
    pub account: String,
}

#[derive(Clone, Debug)]
pub struct CalendarView {
    pub id: CalendarId,
    pub account: AccountId,
    pub name: String,
    pub color: String,
    pub writable: bool,
    pub visible: bool,
    pub synced: bool,
}

#[derive(Clone, Debug)]
pub enum StoreChange {
    Account(AccountId),
    Calendar(CalendarId),
    Sync(AccountId),
    Connect(AttemptId, Result<ConnectStep, StoreError>),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EventSync {
    Synced,
    Pending,
    Failed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum StoreError {
    #[error("Calendar is read-only")]
    ReadOnly,
    #[error("Tài khoản có thay đổi chưa đồng bộ")]
    PendingChanges,
    #[error("Nhà cung cấp chưa cấu hình")]
    NotConfigured,
    #[error("Đã hủy kết nối")]
    Cancelled,
    #[error("The event has changed locally")]
    StaleRevision,
    #[error("The source is offline")]
    Offline,
    #[error("Reconnect this account")]
    ReauthRequired,
    #[error("The OS keychain is inaccessible")]
    KeychainLocked,
    #[error("Unsupported or invalid calendar data or source")]
    InvalidSource,
    #[error("Guests require a Google or Outlook calendar")]
    GuestCalendarRequired,
    #[error("The provider cannot save this recurring meeting change")]
    ProviderRecurrenceUnsupported,
    #[error("The calendar store is inaccessible")]
    Storage,
    #[error("Invalid contact email address")]
    InvalidContactEmail,
    #[error("A contact already has this email address")]
    DuplicateContact,
    #[error("The source requested a retry delay")]
    RetryAfter(Duration),
}

impl From<rusqlite::Error> for StoreError {
    fn from(_: rusqlite::Error) -> Self {
        Self::Storage
    }
}
impl From<serde_json::Error> for StoreError {
    fn from(_: serde_json::Error) -> Self {
        Self::InvalidSource
    }
}
impl From<vietcal_core::Error> for StoreError {
    fn from(_: vietcal_core::Error) -> Self {
        Self::InvalidSource
    }
}
impl From<uuid::Error> for StoreError {
    fn from(_: uuid::Error) -> Self {
        Self::Storage
    }
}

#[derive(Clone)]
pub struct StoreConfig {
    pub refresh_interval: Duration,
}

impl Default for StoreConfig {
    fn default() -> Self {
        Self {
            refresh_interval: DEFAULT_REFRESH_INTERVAL,
        }
    }
}

#[derive(Clone)]
pub struct Store(Arc<Inner>);

struct Inner {
    db: Mutex<Connection>,
    http: reqwest::Client,
    config: StoreConfig,
    changes: broadcast::Sender<StoreChange>,
    linking: AsyncMutex<()>,
    attempts: Mutex<HashMap<AttemptId, tokio::sync::oneshot::Sender<()>>>,
    access: Mutex<HashMap<AccountId, providers::oauth::Access>>,
    sync: Mutex<HashMap<AccountId, Arc<AsyncMutex<sync::Refresh>>>>,
    visible_range: Mutex<Option<Range>>,
    org_session: Mutex<Option<(OrgSource, vietcal_client::Client)>>,
    oauth_refresh: Mutex<HashMap<AccountId, Arc<AsyncMutex<()>>>>,
}

impl Store {
    pub async fn open(root: PathBuf) -> Result<Self, StoreError> {
        Self::open_with_config(root, StoreConfig::default()).await
    }

    pub async fn open_with_config(root: PathBuf, config: StoreConfig) -> Result<Self, StoreError> {
        std::fs::create_dir_all(&root).map_err(|_| StoreError::Storage)?;
        let mut db = Connection::open(root.join("local-accounts.db"))?;
        db.execute_batch("PRAGMA foreign_keys=ON; PRAGMA journal_mode=WAL;")?;
        // Reserve the write lock before reading the schema because another store may still write.
        let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
        tx.execute_batch(include_str!("schema.sql"))?;
        accounts::migrate(&tx)?;
        // Previously synced meetings did not cache attendees. Replay the provider reads once.
        if tx.execute(
            "INSERT OR IGNORE INTO setting(key,value) VALUES ('provider_attendees_v1','1')",
            [],
        )? != 0
        {
            tx.execute(
                "UPDATE calendar SET cursor=NULL WHERE account IN
                 (SELECT id FROM account WHERE provider IN ('google','microsoft'))",
                [],
            )?;
            // Edits queued by v0.1.3 carry no previous state. Take it from the edit history,
            // where each queued edit made one revision.
            tx.execute_batch(
                "UPDATE outbox SET snapshot=json_set(snapshot,'$.legacy',json('true'));
                 UPDATE outbox SET snapshot=json_set(outbox.snapshot,'$.previous',json(r.snapshot))
                 FROM revision r JOIN event e ON (e.calendar,e.id)=(r.calendar,r.event)
                 WHERE (r.calendar,r.event,r.deleted)=(outbox.calendar,outbox.event,0)
                 AND r.number=e.revision-(SELECT COUNT(*) FROM outbox later
                   WHERE (later.calendar,later.event)=(outbox.calendar,outbox.event)
                   AND later.sequence>=outbox.sequence);",
            )?;
        }
        tx.execute("INSERT OR IGNORE INTO account(id,provider,label,identity) VALUES (?1,'device','Thiết bị','device')", [DEVICE_ACCOUNT.to_string()])?;
        tx.execute("INSERT OR IGNORE INTO calendar(id,account,label,locator,writable) VALUES (?1,?2,'Lịch cá nhân','device',1)", params![DEVICE_CALENDAR.to_string(),DEVICE_ACCOUNT.to_string()])?;
        tx.commit()?;
        let http = reqwest::Client::builder()
            .redirect(reqwest::redirect::Policy::none())
            .timeout(Duration::from_secs(30))
            .build()
            .map_err(|_| StoreError::Offline)?;
        Ok(Self(Arc::new(Inner {
            db: Mutex::new(db),
            http,
            config,
            changes: broadcast::channel(64).0,
            sync: Mutex::default(),
            visible_range: Mutex::default(),
            linking: AsyncMutex::new(()),
            attempts: Mutex::default(),
            access: Mutex::default(),
            org_session: Mutex::default(),
            oauth_refresh: Mutex::default(),
        })))
    }

    fn oauth_lock(&self, account: AccountId) -> Result<Arc<AsyncMutex<()>>, StoreError> {
        let mut refresh = self
            .0
            .oauth_refresh
            .lock()
            .map_err(|_| StoreError::Storage)?;
        Ok(refresh.entry(account).or_default().clone())
    }

    pub fn subscribe(&self) -> broadcast::Receiver<StoreChange> {
        self.0.changes.subscribe()
    }
    fn notify(&self, change: StoreChange) {
        let _ = self.0.changes.send(change);
    }
    fn db(&self) -> Result<MutexGuard<'_, Connection>, StoreError> {
        self.0.db.lock().map_err(|_| StoreError::Storage)
    }

    pub async fn accounts(&self) -> Result<Vec<AccountView>, StoreError> {
        let accounts = {
            let db = self.db()?;
            let mut stmt = db.prepare("SELECT a.id,a.label,a.provider,a.last_success,(SELECT COUNT(DISTINCT o.calendar || '/' || o.event) FROM outbox o JOIN calendar c ON c.id=o.calendar WHERE c.account=a.id) FROM account a ORDER BY provider!='device',rowid")?;
            stmt.query_map([], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get(1)?,
                    row.get::<_, String>(2)?,
                    row.get::<_, Option<String>>(3)?,
                    row.get(4)?,
                ))
            })?
            .collect::<Result<Vec<_>, _>>()?
        };
        accounts
            .into_iter()
            .map(|(id, label, provider, last_success, unsynced)| {
                let id = id.parse()?;
                Ok(AccountView {
                    id,
                    label,
                    provider: Provider::parse(&provider)?,
                    last_success: last_success.and_then(|timestamp| timestamp.parse().ok()),
                    sync: self.sync_state(id)?,
                    unsynced,
                })
            })
            .collect()
    }

    pub async fn calendars(&self, account: AccountId) -> Result<Vec<CalendarView>, StoreError> {
        let db = self.db()?;
        let mut stmt = db.prepare("SELECT c.id,COALESCE(c.custom_name,c.label),c.writable,c.selected,c.color,c.visible AND c.selected AND a.ready FROM calendar c JOIN account a ON c.account=a.id WHERE c.account=?1 AND c.active=1 ORDER BY c.label,c.id")?;
        stmt.query_map([account.to_string()], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get(1)?,
                row.get(2)?,
                row.get(3)?,
                row.get(4)?,
                row.get(5)?,
            ))
        })?
        .map(|row| {
            let (id, name, writable, synced, color, visible) = row?;
            Ok(CalendarView {
                id: id.parse()?,
                account,
                name,
                color,
                writable,
                visible,
                synced,
            })
        })
        .collect()
    }

    /// Choose which discovered CalDAV calendars are included in periodic refresh.
    pub async fn select_calendars(
        &self,
        account: AccountId,
        selected: &[CalendarId],
    ) -> Result<(), StoreError> {
        if matches!(self.provider(account)?, Provider::Device | Provider::Ics) {
            return Err(StoreError::InvalidSource);
        }
        let lock = self.sync_lock(account)?;
        let mut progress = lock.lock().await;
        let mut db = self.db()?;
        let tx = db.transaction()?;
        tx.execute(
            "UPDATE calendar SET selected=0 WHERE account=?1",
            [account.to_string()],
        )?;
        for calendar in selected {
            if tx.execute(
                "UPDATE calendar SET selected=1 WHERE account=?1 AND id=?2 AND active=1",
                params![account.to_string(), calendar.to_string()],
            )? != 1
            {
                return Err(StoreError::InvalidSource);
            }
        }
        tx.execute(
            "UPDATE account SET ready=1 WHERE id=?1",
            [account.to_string()],
        )?;
        tx.commit()?;
        progress.after = None;
        drop(db);
        drop(progress);
        self.notify(StoreChange::Account(account));
        self.schedule_refresh(account, false);
        Ok(())
    }

    fn local_events_changed(&self, calendar: CalendarId) {
        self.notify(StoreChange::Calendar(calendar));
        if calendar != DEVICE_CALENDAR
            && let Ok(account) = self.db().and_then(|db| {
                let id: String = db.query_row(
                    "SELECT account FROM calendar WHERE id=?1",
                    [calendar.to_string()],
                    |row| row.get(0),
                )?;
                id.parse().map_err(StoreError::from)
            })
        {
            self.notify(StoreChange::Sync(account));
            self.schedule_refresh(account, true);
        }
    }

    fn provider(&self, account: AccountId) -> Result<Provider, StoreError> {
        let db = self.db()?;
        let key: String = db
            .query_row(
                "SELECT provider FROM account WHERE id=?1",
                [account.to_string()],
                |row| row.get(0),
            )
            .optional()?
            .ok_or(StoreError::InvalidSource)?;
        Provider::parse(&key)
    }
}

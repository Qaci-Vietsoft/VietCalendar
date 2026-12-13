//! Local calendar data, account credentials, and provider synchronization.

mod accounts;
mod events;
pub mod legacy;
mod providers;
mod sync;
#[cfg(test)]
mod tests;

pub use accounts::ConnectStep;
pub use events::{EventMutation, ReminderDue, Revision, almanac};
pub use providers::{ConnectRequest, Secret};
use rusqlite::{Connection, OptionalExtension, params};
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
pub const DEFAULT_REFRESH_INTERVAL: Duration = Duration::from_secs(15 * 60);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Provider {
    Device,
    Google,
    Microsoft,
    Apple,
    Ics,
}

impl Provider {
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
            "icloud" | "caldav" => Ok(Self::Apple),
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
    #[error("The calendar store is inaccessible")]
    Storage,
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
    sync: Mutex<HashMap<AccountId, Arc<AsyncMutex<sync::Refresh>>>>,
}

impl Store {
    pub async fn open(root: PathBuf) -> Result<Self, StoreError> {
        Self::open_with_config(root, StoreConfig::default()).await
    }

    pub async fn open_with_config(root: PathBuf, config: StoreConfig) -> Result<Self, StoreError> {
        std::fs::create_dir_all(&root).map_err(|_| StoreError::Storage)?;
        let mut db = Connection::open(root.join("local-accounts.db"))?;
        db.execute_batch("PRAGMA foreign_keys=ON; PRAGMA journal_mode=WAL;")?;
        let tx = db.transaction()?;
        tx.execute_batch(include_str!("schema.sql"))?;
        accounts::migrate(&tx)?;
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
        })))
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
            let mut stmt = db.prepare("SELECT id,label,provider,last_success FROM account ORDER BY provider!='device',rowid")?;
            stmt.query_map([], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get(1)?,
                    row.get::<_, String>(2)?,
                    row.get::<_, Option<String>>(3)?,
                ))
            })?
            .collect::<Result<Vec<_>, _>>()?
        };
        accounts
            .into_iter()
            .map(|(id, label, provider, last_success)| {
                let id = id.parse()?;
                Ok(AccountView {
                    id,
                    label,
                    provider: Provider::parse(&provider)?,
                    last_success: last_success.and_then(|timestamp| timestamp.parse().ok()),
                    sync: self.sync_state(id)?,
                    unsynced: 0,
                })
            })
            .collect()
    }

    pub async fn calendars(&self, account: AccountId) -> Result<Vec<CalendarView>, StoreError> {
        let db = self.db()?;
        let mut stmt = db.prepare("SELECT id,COALESCE(custom_name,label),writable,selected,color,visible AND selected FROM calendar WHERE account=?1 AND active=1 ORDER BY label,id")?;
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
        tx.commit()?;
        progress.after = None;
        self.notify(StoreChange::Account(account));
        Ok(())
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

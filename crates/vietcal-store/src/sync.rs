pub(crate) mod outbox;

use super::*;

use providers::{RemoteCalendar, Subscription};
use std::{collections::HashSet, time::Instant};

#[derive(Default)]
pub(super) struct Refresh {
    pub(super) result: Option<Result<(), StoreError>>,
    pub(super) after: Option<Instant>,
    failures: u32,
}

impl Store {
    /// Sets the desktop's date window for Graph calendarView delta requests.
    pub fn set_visible_range(&self, range: Range) {
        if let Ok(mut visible) = self.0.visible_range.lock() {
            *visible = Some(range);
        }
    }

    pub(super) fn schedule_refresh(&self, account: AccountId, push_only: bool) {
        let store = self.clone();
        tokio::spawn(async move {
            let _ = store.run_sync(account, false, push_only).await;
        });
    }

    pub(super) fn sync_lock(&self, id: AccountId) -> Result<Arc<AsyncMutex<Refresh>>, StoreError> {
        Ok(self
            .0
            .sync
            .lock()
            .map_err(|_| StoreError::Storage)?
            .entry(id)
            .or_default()
            .clone())
    }

    pub(super) fn sync_state(&self, id: AccountId) -> Result<SyncState, StoreError> {
        if id == DEVICE_ACCOUNT {
            return Ok(SyncState::Local);
        }
        let lock = self.sync_lock(id)?;
        let Ok(state) = lock.try_lock() else {
            return Ok(SyncState::Syncing);
        };
        Ok(match state.result {
            Some(Ok(())) => SyncState::Idle,
            Some(Err(StoreError::Offline | StoreError::RetryAfter(_))) | None => SyncState::Offline,
            Some(Err(StoreError::KeychainLocked)) => SyncState::KeychainLocked,
            Some(Err(StoreError::ReauthRequired)) => SyncState::ReauthRequired,
            Some(Err(_)) => SyncState::Error,
        })
    }

    /// Starts initial and periodic refresh. Abort the returned task when closing the workspace.
    pub fn start_sync(&self) -> tokio::task::JoinHandle<()> {
        let weak = Arc::downgrade(&self.0);
        tokio::spawn(async move {
            let mut tick = tokio::time::interval(Duration::from_secs(5));
            tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
            loop {
                tick.tick().await;
                let Some(inner) = weak.upgrade() else {
                    break;
                };
                let store = Store(inner);
                if let Ok(accounts) = store.accounts().await {
                    for account in accounts
                        .into_iter()
                        .filter(|item| item.id != DEVICE_ACCOUNT)
                    {
                        if store.account_ready(account.id).unwrap_or(false)
                            && store
                                .sync_lock(account.id)
                                .ok()
                                .and_then(|lock| lock.try_lock_owned().ok())
                                .is_some_and(|state| {
                                    state.after.is_none_or(|after| Instant::now() >= after)
                                        || state.result == Some(Ok(()))
                                            && store.has_pending(account.id)
                                })
                        {
                            store.schedule_refresh(account.id, false);
                        }
                    }
                }
            }
        })
    }

    /// Request a refresh for all linked accounts, such as when the app regains focus.
    pub async fn reconnect(&self) -> Result<(), StoreError> {
        for account in self
            .accounts()
            .await?
            .into_iter()
            .filter(|account| account.id != DEVICE_ACCOUNT)
        {
            if self.account_ready(account.id)? {
                self.schedule_refresh(account.id, false);
            }
        }
        Ok(())
    }

    fn account_ready(&self, account: AccountId) -> Result<bool, StoreError> {
        Ok(self
            .db()?
            .query_row(
                "SELECT ready FROM account WHERE id=?1",
                [account.to_string()],
                |row| row.get(0),
            )
            .optional()?
            .unwrap_or(false))
    }

    pub(crate) fn has_pending(&self, account: AccountId) -> bool {
        self.db().and_then(|db| Ok(db.query_row(
            &format!("SELECT EXISTS(SELECT 1 FROM outbox o JOIN calendar c ON c.id=o.calendar WHERE c.account=?1 AND NOT {})", outbox::BLOCKED),
            [account.to_string()], |row| row.get(0),
        )?)).unwrap_or(false)
    }

    pub async fn refresh(&self, account: AccountId) -> Result<(), StoreError> {
        self.refresh_retry(account, false).await
    }

    pub(super) async fn refresh_retry(
        &self,
        account: AccountId,
        retry_failed: bool,
    ) -> Result<(), StoreError> {
        self.run_sync(account, retry_failed, false).await
    }

    async fn run_sync(
        &self,
        account: AccountId,
        retry_failed: bool,
        push_only: bool,
    ) -> Result<(), StoreError> {
        if account == DEVICE_ACCOUNT {
            return Ok(());
        }
        let lock = self.sync_lock(account)?;
        let mut progress = lock.lock().await;
        if push_only && (!self.account_ready(account)? || !self.has_pending(account)) {
            return Ok(());
        }
        if let Some(Err(error @ StoreError::RetryAfter(_))) = progress.result
            && progress.after.is_some_and(|after| after > Instant::now())
        {
            return Err(error);
        }
        if retry_failed {
            self.reset_failed(account)?;
        }
        self.notify(StoreChange::Sync(account));
        let mut result = self.sync_account(account, push_only).await;
        if result == Err(StoreError::ReauthRequired) {
            let had_token = self
                .0
                .access
                .lock()
                .map_err(|_| StoreError::Storage)?
                .remove(&account)
                .is_some();
            if had_token {
                result = self.sync_account(account, push_only).await;
                if result == Err(StoreError::ReauthRequired) {
                    self.0
                        .access
                        .lock()
                        .map_err(|_| StoreError::Storage)?
                        .remove(&account);
                }
            }
        }
        if push_only && result.is_ok() {
            drop(progress);
            self.notify(StoreChange::Sync(account));
            return result;
        }
        progress.result = Some(result);
        progress.failures = if result.is_ok() {
            0
        } else {
            progress.failures.saturating_add(1)
        };
        let delay = match result {
            Ok(()) | Err(StoreError::ReauthRequired | StoreError::KeychainLocked) => {
                self.0.config.refresh_interval
            }
            Err(StoreError::RetryAfter(delay)) => delay,
            Err(_) => Duration::from_secs((5 * 2u64.pow(progress.failures.min(8))).min(15 * 60)),
        };
        progress.after = Instant::now().checked_add(delay);
        drop(progress);
        self.notify(StoreChange::Sync(account));
        result
    }

    pub(crate) fn reset_failed(&self, account: AccountId) -> Result<(), StoreError> {
        self.db()?.execute(
            "UPDATE outbox SET failed=0 WHERE calendar IN (SELECT id FROM calendar WHERE account=?1)",
            [account.to_string()],
        )?;
        Ok(())
    }

    async fn sync_account(&self, account: AccountId, push_only: bool) -> Result<(), StoreError> {
        self.provider(account)?;
        if !self.account_ready(account)? {
            return Ok(());
        }
        let adapter = self.adapter(account).await?;
        let pushed = self.push_outbox(account, &adapter).await;
        if push_only {
            return pushed;
        }
        if let Err(
            error @ (StoreError::Offline
            | StoreError::RetryAfter(_)
            | StoreError::ReauthRequired
            | StoreError::KeychainLocked),
        ) = pushed
        {
            return Err(error);
        }
        let calendars = {
            let db = self.db()?;
            let mut stmt = db.prepare("SELECT id,locator,cursor FROM calendar WHERE account=?1 AND active=1 AND selected=1")?;
            stmt.query_map([account.to_string()], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, Option<String>>(2)?,
                ))
            })?
            .collect::<Result<Vec<_>, _>>()?
        };
        let mut snapshots = Vec::with_capacity(calendars.len());
        let range = self
            .0
            .visible_range
            .lock()
            .map_err(|_| StoreError::Storage)?
            .clone();
        for (id, locator, cursor) in calendars {
            snapshots.push((
                id.parse()?,
                adapter
                    .pull(&self.0.http, &locator, cursor.as_deref(), range.as_ref())
                    .await?,
            ));
        }
        let changed: Vec<_> = snapshots
            .iter()
            .filter(|(_, response)| response.full || !response.changes.is_empty())
            .map(|(id, _)| *id)
            .collect();
        {
            let mut db = self.db()?;
            let tx = db.transaction()?;
            for (id, response) in &mut snapshots {
                apply_pull(&tx, *id, response)?;
            }
            mark_success(&tx, account)?;
            tx.commit()?;
        }
        for id in changed {
            self.notify(StoreChange::Calendar(id));
        }
        pushed
    }
}

pub(super) fn install_calendars(
    db: &Connection,
    account: AccountId,
    calendars: Vec<RemoteCalendar>,
) -> Result<(), StoreError> {
    db.execute(
        "UPDATE calendar SET active=0 WHERE account=?1",
        [account.to_string()],
    )?;
    for calendar in calendars {
        upsert_calendar(db, account, calendar)?;
    }
    Ok(())
}

pub(super) fn install_snapshot(
    db: &Connection,
    account: AccountId,
    calendar: RemoteCalendar,
    mut snapshot: Subscription,
) -> Result<(), StoreError> {
    let id = upsert_calendar(db, account, calendar)?;
    apply_pull(db, id, &mut snapshot)
}

pub(super) fn mark_success(db: &Connection, account: AccountId) -> Result<(), StoreError> {
    db.execute(
        "UPDATE account SET last_success=?2 WHERE id=?1",
        params![account.to_string(), chrono::Utc::now().to_rfc3339()],
    )?;
    Ok(())
}

fn upsert_calendar(
    db: &Connection,
    account: AccountId,
    calendar: RemoteCalendar,
) -> Result<CalendarId, StoreError> {
    let id: String = db.query_row(
        "INSERT INTO calendar(id,account,label,locator,writable,color) VALUES (?1,?2,?3,?4,?5,?6)
        ON CONFLICT(account,locator) DO UPDATE SET active=1,label=excluded.label,writable=excluded.writable RETURNING id",
        params![
            Uuid::new_v4().to_string(),
            account.to_string(),
            calendar.label,
            calendar.locator,
            calendar.writable,
            calendar.color.filter(|color| color.len() == 7 && color.starts_with('#')
                && color.as_bytes()[1..].iter().all(u8::is_ascii_hexdigit)).unwrap_or_else(|| "#4285f4".into()),
        ],
        |row| row.get(0),
    )?;
    Ok(id.parse()?)
}

pub(crate) fn apply_pull(
    db: &Connection,
    calendar: CalendarId,
    response: &mut Subscription,
) -> Result<(), StoreError> {
    let cid = calendar.to_string();
    let needs_local_email_reminders: bool = db.query_row(
        "SELECT EXISTS(SELECT 1 FROM calendar c JOIN account a ON c.account=a.id
         WHERE c.id=?1 AND a.provider IN ('microsoft','eventkit'))",
        [&cid],
        |row| row.get(0),
    )?;
    let mut known = HashSet::new();
    for change in response.changes.drain(..) {
        known.insert(change.remote_id.clone());
        if let Some(mut snapshot) = change.snapshot {
            snapshot.retarget(calendar);
            // Outlook and EventKit have no email alarm field. Keep older locally saved email reminders.
            if needs_local_email_reminders
                && let Some(previous) = db
                    .query_row(
                        "SELECT snapshot FROM event WHERE calendar=?1 AND remote_id=?2",
                        params![cid, change.remote_id],
                        |row| row.get::<_, String>(0),
                    )
                    .optional()?
            {
                let previous: events::Snapshot = serde_json::from_str(&previous)?;
                snapshot.body.reminders.extend(
                    previous.body.reminders.into_iter().filter(|reminder| {
                        reminder.channel == vietcal_client::ReminderChannel::Email
                    }),
                );
            }
            db.execute(
                "INSERT INTO event(calendar,id,remote_id,revision,snapshot,version) VALUES (?1,?2,?3,1,?4,?5)
                ON CONFLICT(calendar,remote_id) DO UPDATE SET snapshot=excluded.snapshot,version=excluded.version,
                revision=revision+(snapshot!=excluded.snapshot),deleted=0
                WHERE NOT EXISTS(SELECT 1 FROM outbox WHERE calendar=event.calendar AND event=event.id)",
                params![
                    cid,
                    Uuid::new_v4().to_string(),
                    change.remote_id,
                    serde_json::to_string(&snapshot)?,
                    change.version
                ],
            )?;
        } else {
            db.execute(
                "DELETE FROM event WHERE calendar=?1 AND remote_id=?2 AND NOT EXISTS(SELECT 1 FROM outbox WHERE calendar=event.calendar AND event=event.id)",
                params![cid, change.remote_id],
            )?;
        }
    }
    if response.full {
        let mut stmt =
            db.prepare("SELECT remote_id FROM event WHERE calendar=?1 AND remote_id IS NOT NULL")?;
        let stale = stmt
            .query_map([&cid], |row| row.get::<_, String>(0))?
            .collect::<Result<Vec<_>, _>>()?;
        for remote_id in stale.into_iter().filter(|id| !known.contains(id)) {
            db.execute(
                "DELETE FROM event WHERE calendar=?1 AND remote_id=?2 AND NOT EXISTS(SELECT 1 FROM outbox WHERE calendar=event.calendar AND event=event.id)",
                params![cid, remote_id],
            )?;
        }
    }
    db.execute(
        "UPDATE calendar SET cursor=?2 WHERE id=?1",
        params![cid, response.cursor],
    )?;
    Ok(())
}

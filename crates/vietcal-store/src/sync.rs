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
            return Ok(SyncState::Refreshing);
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
                        if store
                            .sync_lock(account.id)
                            .ok()
                            .and_then(|lock| lock.try_lock_owned().ok())
                            .is_some_and(|state| {
                                state.after.is_none_or(|after| Instant::now() >= after)
                            })
                        {
                            let store = store.clone();
                            tokio::spawn(async move {
                                let _ = store.refresh(account.id).await;
                            });
                        }
                    }
                }
            }
        })
    }

    /// Call when connectivity returns. The store checks all linked sources independently.
    pub async fn reconnect(&self) -> Result<(), StoreError> {
        for account in self
            .accounts()
            .await?
            .into_iter()
            .filter(|account| account.id != DEVICE_ACCOUNT)
        {
            let store = self.clone();
            tokio::spawn(async move {
                let _ = store.refresh(account.id).await;
            });
        }
        Ok(())
    }

    pub async fn refresh(&self, account: AccountId) -> Result<(), StoreError> {
        if account == DEVICE_ACCOUNT {
            return Ok(());
        }
        let lock = self.sync_lock(account)?;
        let mut progress = lock.lock().await;
        if let Some(Err(error @ StoreError::RetryAfter(_))) = progress.result
            && progress.after.is_some_and(|after| after > Instant::now())
        {
            return Err(error);
        }
        self.notify(StoreChange::Account(account));
        let result = self.sync_account(account).await;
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
        self.notify(StoreChange::Account(account));
        result
    }

    async fn sync_account(&self, account: AccountId) -> Result<(), StoreError> {
        let adapter = self.adapter(account)?;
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
        for (id, locator, cursor) in calendars {
            snapshots.push((
                id.parse()?,
                adapter
                    .pull(&self.0.http, &locator, cursor.as_deref())
                    .await?,
            ));
        }
        {
            let mut db = self.db()?;
            let tx = db.transaction()?;
            for (id, response) in &mut snapshots {
                apply_pull(&tx, *id, response)?;
            }
            mark_success(&tx, account)?;
            tx.commit()?;
        }
        for (id, _) in snapshots {
            self.notify(StoreChange::Calendar(id));
        }
        Ok(())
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
        "INSERT INTO calendar(id,account,label,locator,writable) VALUES (?1,?2,?3,?4,0)
        ON CONFLICT(account,locator) DO UPDATE SET active=1,label=excluded.label RETURNING id",
        params![
            Uuid::new_v4().to_string(),
            account.to_string(),
            calendar.label,
            calendar.locator
        ],
        |row| row.get(0),
    )?;
    Ok(id.parse()?)
}

fn apply_pull(
    db: &Connection,
    calendar: CalendarId,
    response: &mut Subscription,
) -> Result<(), StoreError> {
    let cid = calendar.to_string();
    let mut known = HashSet::new();
    for change in response.changes.drain(..) {
        known.insert(change.remote_id.clone());
        if let Some(mut snapshot) = change.snapshot {
            snapshot.retarget(calendar);
            db.execute(
                "INSERT INTO event(calendar,id,remote_id,revision,snapshot) VALUES (?1,?2,?3,1,?4)
                ON CONFLICT(calendar,remote_id) DO UPDATE SET snapshot=excluded.snapshot",
                params![
                    cid,
                    Uuid::new_v4().to_string(),
                    change.remote_id,
                    serde_json::to_string(&snapshot)?
                ],
            )?;
        } else {
            db.execute(
                "DELETE FROM event WHERE calendar=?1 AND remote_id=?2",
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
                "DELETE FROM event WHERE calendar=?1 AND remote_id=?2",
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

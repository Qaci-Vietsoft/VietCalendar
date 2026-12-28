use super::*;
use providers::Adapter;

pub(crate) struct Edit {
    pub operation: String,
    pub event_id: String,
    pub locator: String,
    pub remote_id: Option<String>,
    pub version: Option<String>,
    pub previous: Option<events::Snapshot>,
    pub snapshot: Option<events::Snapshot>,
}

pub(crate) struct Written {
    pub remote_id: String,
    pub version: Option<String>,
}

pub(crate) enum WriteResult {
    Applied(Option<Written>),
    Conflict,
    Missing,
}

impl Store {
    pub(crate) async fn push_outbox(
        &self,
        account: AccountId,
        adapter: &Adapter,
    ) -> Result<(), StoreError> {
        // Process only work present at the start of this sync so pulls cannot starve.
        let max: i64 =
            self.db()?
                .query_row("SELECT COALESCE(MAX(sequence),0) FROM outbox", [], |row| {
                    row.get(0)
                })?;
        loop {
            let next = self.db()?.query_row(
                "SELECT o.sequence,o.operation,o.calendar,o.event,o.snapshot,o.deleted,o.failed,c.locator,e.remote_id,e.version
                 FROM outbox o JOIN calendar c ON o.calendar=c.id JOIN event e ON (e.calendar,e.id)=(o.calendar,o.event)
                 WHERE c.account=?1 AND o.sequence<=?2 ORDER BY o.sequence LIMIT 1",
                params![account.to_string(),max],
                |row| Ok((row.get::<_, i64>(0)?,row.get(1)?,row.get::<_, String>(2)?,row.get::<_, String>(3)?,
                    row.get::<_, String>(4)?,row.get::<_, bool>(5)?,row.get::<_, bool>(6)?,row.get(7)?,row.get(8)?,row.get(9)?)),
            ).optional()?;
            let Some((
                sequence,
                operation,
                calendar,
                event,
                snapshot,
                deleted,
                failed,
                locator,
                remote_id,
                version,
            )) = next
            else {
                return Ok(());
            };
            if failed {
                return Err(StoreError::StaleRevision);
            }
            let mut snapshot: serde_json::Value = serde_json::from_str(&snapshot)?;
            let previous = snapshot
                .as_object_mut()
                .and_then(|body| body.remove("previous"))
                .map(serde_json::from_value)
                .transpose()?;
            let mut edit = Edit {
                operation,
                event_id: event.clone(),
                locator,
                remote_id,
                version,
                previous,
                snapshot: if deleted {
                    None
                } else {
                    Some(serde_json::from_value(snapshot)?)
                },
            };
            let result = transmit(adapter, &self.0.http, &mut edit).await;
            let mut db = self.db()?;
            let tx = db.transaction()?;
            match &result {
                Ok(written) => {
                    let (remote_id, version) = written
                        .as_ref()
                        .map(|written| (Some(&written.remote_id), written.version.as_ref()))
                        .unwrap_or_default();
                    tx.execute(
                        "UPDATE event SET remote_id=?3,version=?4 WHERE calendar=?1 AND id=?2",
                        params![calendar, event, remote_id, version],
                    )?;
                    tx.execute("DELETE FROM outbox WHERE sequence=?1", [sequence])?;
                }
                Err(
                    StoreError::Offline
                    | StoreError::RetryAfter(_)
                    | StoreError::ReauthRequired
                    | StoreError::KeychainLocked,
                ) => return result.map(|_| ()),
                Err(_) => {
                    // Keep the operation and its local snapshot for manual retry.
                    tx.execute("UPDATE outbox SET failed=1 WHERE sequence=?1", [sequence])?;
                }
            }
            tx.commit()?;
            drop(db);
            self.notify(StoreChange::Calendar(calendar.parse()?));
            result?;
        }
    }
}

async fn transmit(
    adapter: &Adapter,
    http: &reqwest::Client,
    edit: &mut Edit,
) -> Result<Option<Written>, StoreError> {
    let first = adapter.write(http, edit).await?;
    match first {
        WriteResult::Applied(value) => return Ok(value),
        WriteResult::Conflict | WriteResult::Missing => {
            let latest = adapter.fetch_version(http, edit).await?;
            match latest {
                Some(written) => {
                    edit.remote_id = Some(written.remote_id);
                    edit.version = written.version;
                }
                None => {
                    if edit.snapshot.is_none() {
                        return Ok(None);
                    }
                    edit.remote_id = None;
                    edit.version = None;
                }
            }
        }
    }
    match adapter.write(http, edit).await? {
        WriteResult::Applied(value) => Ok(value),
        WriteResult::Missing if edit.snapshot.is_none() => Ok(None),
        WriteResult::Conflict | WriteResult::Missing => Err(StoreError::StaleRevision),
    }
}

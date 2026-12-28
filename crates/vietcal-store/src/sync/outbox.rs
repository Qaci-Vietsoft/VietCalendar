use super::*;
use providers::Adapter;
use std::sync::atomic::{AtomicBool, Ordering};

/// A refused edit `o` waits for the user, and so do the edits that build on it: later ones of
/// the same event and the series split off by it. Other edits go on.
pub(crate) const BLOCKED: &str = "(o.failed!=0 OR EXISTS(SELECT 1 FROM outbox f WHERE
    (f.calendar,f.event)=(o.calendar,o.event) AND f.sequence<o.sequence
    OR f.operation=json_extract(o.snapshot,'$.after')
    OR f.failed!=0 AND f.sequence=o.sequence-1 AND f.calendar=o.calendar
       AND json_extract(o.snapshot,'$.legacy') AND json_extract(o.snapshot,'$.previous') IS NULL
       AND json_extract(f.snapshot,'$.stop') IS NOT NULL))";

pub(crate) struct Edit {
    pub operation: String,
    pub event_id: String,
    pub locator: String,
    pub remote_id: Option<String>,
    pub version: Option<String>,
    /// The event before the edit. Only what changed since then is sent.
    pub previous: Option<events::Snapshot>,
    /// Undoes a delete that may have reached the provider.
    pub restoring: bool,
    /// Undoes an edit that may have reached the provider.
    pub undoing: bool,
    /// Whether a write may have reached the provider.
    pub sent: AtomicBool,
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
        let mut refused = Ok(());
        loop {
            let next = self.db()?.query_row(
                &format!("SELECT o.sequence,o.operation,o.calendar,o.event,o.snapshot,o.deleted,c.locator,e.remote_id,e.version,
                 a.provider IN ('google','microsoft') AND c.cursor IS NULL
                 FROM outbox o JOIN calendar c ON o.calendar=c.id JOIN event e ON (e.calendar,e.id)=(o.calendar,o.event)
                 JOIN account a ON a.id=c.account
                 WHERE c.account=?1 AND o.sequence<=?2 AND NOT {BLOCKED} ORDER BY o.sequence LIMIT 1"),
                params![account.to_string(),max],
                |row| Ok((row.get::<_, i64>(0)?,row.get(1)?,row.get::<_, String>(2)?,row.get::<_, String>(3)?,
                    row.get::<_, String>(4)?,row.get::<_, bool>(5)?,row.get(6)?,row.get(7)?,row.get(8)?,row.get::<_, bool>(9)?)),
            ).optional()?;
            let Some((
                sequence,
                operation,
                calendar,
                event,
                snapshot,
                deleted,
                locator,
                remote_id,
                version,
                unread,
            )) = next
            else {
                return refused;
            };
            let mut snapshot: serde_json::Value = serde_json::from_str(&snapshot)?;
            let previous = snapshot
                .as_object_mut()
                .and_then(|body| body.remove("previous"))
                .map(serde_json::from_value)
                .transpose()?;
            let restoring = snapshot["restoring"] == true;
            let undoing = snapshot["undoing"] == true;
            let attempted = snapshot["attempted"] == true;
            // Without a version the provider's copy is read first. The local one may have no
            // guests yet, or be gone already.
            let version = if restoring || unread || snapshot["legacy"] == true {
                None
            } else {
                version
            };
            let mut edit = Edit {
                operation,
                event_id: event.clone(),
                locator,
                remote_id,
                version,
                previous,
                restoring,
                undoing,
                sent: AtomicBool::new(attempted),
                snapshot: if deleted {
                    None
                } else {
                    Some(serde_json::from_value(snapshot)?)
                },
            };
            // Noted before sending, so an undo meanwhile does not take it for unsent.
            self.db()?.execute(
                "UPDATE outbox SET snapshot=json_set(snapshot,'$.attempted',json('true')) WHERE sequence=?1",
                [sequence],
            )?;
            let result = transmit(adapter, &self.0.http, &mut edit).await;
            if !edit.sent.load(Ordering::Relaxed) {
                self.db()?.execute(
                    "UPDATE outbox SET snapshot=json_remove(snapshot,'$.attempted') WHERE sequence=?1",
                    [sequence],
                )?;
            }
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
            refused = refused.and(result.map(|_| ()));
        }
    }

    /// The oldest change a provider refused, for the user to retry or discard.
    pub fn rejected_change(&self) -> Result<Option<RejectedChange>, StoreError> {
        self.db()?
            .query_row(
                "SELECT o.calendar,o.event,json_extract(o.snapshot,'$.body.title'),a.label
                 FROM outbox o JOIN calendar c ON c.id=o.calendar JOIN account a ON a.id=c.account
                 WHERE o.failed!=0 ORDER BY o.sequence LIMIT 1",
                [],
                |row| {
                    Ok((
                        row.get::<_, String>(0)?,
                        row.get(1)?,
                        row.get(2)?,
                        row.get(3)?,
                    ))
                },
            )
            .optional()?
            .map(|(calendar, event_id, title, account)| {
                Ok(RejectedChange {
                    calendar: calendar.parse()?,
                    event_id,
                    title,
                    account,
                })
            })
            .transpose()
    }

    /// Drop the queued changes of an event a provider refused and show the provider's copy again.
    pub async fn discard_change(
        &self,
        calendar: CalendarId,
        event_id: &str,
    ) -> Result<(), StoreError> {
        let cid = calendar.to_string();
        {
            let mut db = self.db()?;
            let tx = db.transaction()?;
            let mut dropped = vec![event_id.to_owned()];
            let mut next = 0;
            while let Some(id) = dropped.get(next).cloned() {
                next += 1;
                let blocked: Vec<String> = tx
                .prepare(&format!(
                    "SELECT DISTINCT o.event FROM outbox o JOIN event e ON (e.calendar,e.id)=(o.calendar,o.event)
                     WHERE o.calendar=?1 AND o.event!=?2 AND e.remote_id IS NULL AND {BLOCKED}
                     AND (SELECT f.event FROM outbox f WHERE f.operation=json_extract(o.snapshot,'$.after')
                          OR json_extract(o.snapshot,'$.legacy') AND json_extract(o.snapshot,'$.previous') IS NULL AND f.sequence=o.sequence-1)=?2"
                ))?
                .query_map(params![cid, id], |row| row.get(0))?
                .collect::<Result<_, _>>()?;
                for id in blocked {
                    if !dropped.contains(&id) {
                        dropped.push(id);
                    }
                }
            }
            for id in dropped.into_iter().skip(1) {
                tx.execute(
                    "DELETE FROM event WHERE calendar=?1 AND id=?2",
                    params![cid, id],
                )?;
            }
            tx.execute(
                "UPDATE event SET deleted=0,revision=revision+1,snapshot=COALESCE(
                   (SELECT json_extract(snapshot,'$.previous') FROM outbox
                    WHERE calendar=?1 AND event=?2 ORDER BY sequence LIMIT 1),snapshot)
                 WHERE calendar=?1 AND id=?2",
                params![cid, event_id],
            )?;
            tx.execute(
                "DELETE FROM event WHERE calendar=?1 AND id=?2 AND remote_id IS NULL",
                params![cid, event_id],
            )?;
            tx.execute(
                "DELETE FROM outbox WHERE calendar=?1 AND event=?2",
                params![cid, event_id],
            )?;
            // The pulls skipped this event while its change was queued, so read everything again.
            tx.execute("UPDATE calendar SET cursor=NULL WHERE id=?1", [&cid])?;
            tx.commit()?;
        }
        self.notify(StoreChange::Calendar(calendar));
        let account: String =
            self.db()?
                .query_row("SELECT account FROM calendar WHERE id=?1", [&cid], |row| {
                    row.get(0)
                })?;
        self.schedule_refresh(account.parse()?, false);
        Ok(())
    }
}

async fn transmit(
    adapter: &Adapter,
    http: &reqwest::Client,
    edit: &mut Edit,
) -> Result<Option<Written>, StoreError> {
    let mut attempts = 0;
    loop {
        match adapter.write(http, edit).await? {
            WriteResult::Applied(value) => return Ok(value),
            WriteResult::Missing if attempts > 0 && edit.snapshot.is_none() => return Ok(None),
            WriteResult::Conflict | WriteResult::Missing => {}
        }
        // A meeting is read again before each write, so another guest answering is no reason to stop.
        if attempts == 2 || attempts == 1 && edit.version.is_some() {
            return Err(StoreError::StaleRevision);
        }
        attempts += 1;
        match adapter.fetch_version(http, edit).await? {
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

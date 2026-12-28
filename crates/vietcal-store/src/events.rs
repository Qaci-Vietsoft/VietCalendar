use super::*;
use chrono::{DateTime, Utc};
use serde_json::Value;
use std::collections::BTreeMap;
use vietcal_client::{Answer, Attendee, Invitation, Response};
use vietcal_core::{edit, ics, time, timetable};

pub use vietcal_core::lunar::almanac;

pub enum EventMutation {
    Create(EventInput),
    Update {
        event_id: String,
        expected_revision: i64,
        input: EventInput,
        scope: Scope,
        instance_key: Option<String>,
    },
    Delete {
        event_id: String,
        expected_revision: i64,
        scope: Scope,
        instance_key: Option<String>,
    },
}

#[derive(Clone, Debug)]
pub struct Revision {
    pub number: i64,
    pub event: Event,
    pub deleted: bool,
    pub saved_at: String,
}

/// Enough to take back one saved edit or delete.
#[derive(Clone, Debug)]
pub struct UndoPoint {
    pub calendar: CalendarId,
    pub event_id: String,
    before: i64,
    after: i64,
    /// The series split off by "this and following".
    split: Option<String>,
}

#[derive(Clone, Debug)]
pub struct ReminderDue {
    pub occurrence: Occurrence,
    pub due_at: DateTime<Utc>,
}

#[derive(Clone, serde::Serialize, serde::Deserialize)]
pub(crate) struct Meeting {
    pub(crate) attendees: Vec<Attendee>,
    pub(crate) organizer: String,
    pub(crate) own_email: Option<String>,
    pub(crate) answer: Option<Answer>,
    pub(crate) editable: bool,
}

pub struct MeetingDetails {
    pub guests: Vec<vietcal_client::Guest>,
    pub attendees: Vec<Attendee>,
    pub invitation: Option<Invitation>,
    pub editable: bool,
}

#[derive(Clone, serde::Serialize, serde::Deserialize)]
pub(super) struct Snapshot {
    pub(super) body: EventInput,
    pub(super) exceptions: BTreeMap<String, Option<EventInput>>,
    pub(super) stop: Option<String>,
    #[serde(default)]
    pub(super) remote_uid: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) meeting: Option<Meeting>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub(super) exception_meetings: BTreeMap<String, Meeting>,
}

impl Snapshot {
    pub(super) fn new(body: EventInput) -> Self {
        Self {
            body,
            exceptions: BTreeMap::new(),
            stop: None,
            remote_uid: None,
            meeting: None,
            exception_meetings: BTreeMap::new(),
        }
    }

    /// Whether the user is a guest of this meeting, not its organizer.
    pub(super) fn is_invitation(&self) -> bool {
        self.meeting.as_ref().is_some_and(|m| m.answer.is_some())
    }

    /// Whether this is a meeting the user neither organizes nor was invited to, such as one on
    /// a shared calendar.
    pub(super) fn is_someone_elses(&self) -> bool {
        self.meeting
            .as_ref()
            .is_some_and(|m| !m.editable && m.answer.is_none())
    }

    /// Whether the series itself shows `body` at `key`.
    pub(super) fn generates(&self, key: &str, body: &EventInput) -> Result<bool, StoreError> {
        let slot = edit::slot_when(&serde_json::to_value(&self.body.when)?, key)?;
        let same_time = time::bounds(&slot)? == time::bounds(&serde_json::to_value(&body.when)?)?;
        let series = EventInput {
            repeat: None,
            when: body.when.clone(),
            ..self.body.clone()
        };
        Ok(same_time && same_for_guests(&series, body) && series.reminders == body.reminders)
    }

    /// The series without the changed occurrences `other` has too. The provider keeps those
    /// apart from the series, so an edit of the series does not touch them.
    pub(super) fn without_shared_changes(&self, other: &Self) -> Self {
        let mut series = self.clone();
        series
            .exceptions
            .retain(|key, body| body.is_none() || other.exceptions.get(key) != Some(body));
        series
    }

    fn has_guests(&self) -> bool {
        !self.body.guests.is_empty()
            || self
                .exceptions
                .values()
                .flatten()
                .any(|body| !body.guests.is_empty())
    }

    fn imported((uid, body, exceptions): ics::ImportEvent) -> Result<(String, Self), StoreError> {
        let exceptions = exceptions
            .into_iter()
            .map(|(key, value)| Ok((key, serde_json::from_value(value)?)))
            .collect::<Result<_, StoreError>>()?;
        Ok((
            uid.clone(),
            Self {
                body: serde_json::from_value(body)?,
                exceptions,
                stop: None,
                remote_uid: Some(uid.clone()),
                meeting: None,
                exception_meetings: BTreeMap::new(),
            },
        ))
    }

    pub(crate) fn retarget(&mut self, calendar: CalendarId) {
        self.body.calendar_id = calendar.to_string();
        for input in self.exceptions.values_mut().flatten() {
            input.calendar_id = calendar.to_string();
        }
    }

    pub(crate) fn event(&self, id: &str) -> Result<Event, StoreError> {
        let mut value = serde_json::to_value(&self.body)?;
        value["id"] = Value::String(id.to_owned());
        Ok(serde_json::from_value(value)?)
    }

    fn export(&self, id: &str) -> Result<ics::ExportEvent, StoreError> {
        Ok(ics::ExportEvent {
            uid: self.remote_uid.clone().unwrap_or_else(|| id.to_owned()),
            sequence: 0,
            body: serde_json::to_value(&self.body)?,
            stop: self.stop.clone(),
            exceptions: self
                .exceptions
                .iter()
                .map(|(key, body)| serde_json::json!({"instance_key": key, "replacement": body}))
                .collect(),
        })
    }

    pub(super) fn to_ics(&self, id: &str) -> Result<String, StoreError> {
        Ok(ics::serialize(
            &[self.export(id)?],
            Utc::now().timestamp_millis(),
        )?)
    }

    /// The generated occurrences at these positions, as (key, when).
    fn slots(
        &self,
        ordinals: &std::collections::BTreeSet<usize>,
    ) -> Result<BTreeMap<usize, (String, Value)>, StoreError> {
        let mut out = BTreeMap::new();
        let Some(&last) = ordinals.last() else {
            return Ok(out);
        };
        let mut failed = None;
        time::instances(
            &serde_json::to_value(&self.body)?,
            time::FAR_END,
            |when, ordinal| {
                if ordinals.contains(&ordinal) {
                    match time::key(&when) {
                        Ok(key) => {
                            out.insert(ordinal, (key, when));
                        }
                        Err(error) => failed = Some(error),
                    }
                }
                ordinal < last
            },
        )?;
        match failed {
            Some(error) => Err(error.into()),
            None => Ok(out),
        }
    }

    /// What the form shows for the occurrence at `key`.
    fn shown_at(&self, key: &str) -> Result<EventInput, StoreError> {
        let mut shown = match self.exceptions.get(key) {
            Some(Some(body)) => body.clone(),
            _ => EventInput {
                when: serde_json::from_value(edit::slot_when(
                    &serde_json::to_value(&self.body.when)?,
                    key,
                )?)?,
                ..self.body.clone()
            },
        };
        shown.repeat.clone_from(&self.body.repeat);
        Ok(shown)
    }

    /// The body "all" or "following" saves, given what was changed on the occurrence at `key`.
    fn series_input(
        &self,
        key: &str,
        following: bool,
        input: &EventInput,
    ) -> Result<EventInput, StoreError> {
        let series = serde_json::to_value(&self.body)?;
        let shown = serde_json::to_value(self.shown_at(key)?)?;
        Ok(serde_json::from_value(edit::series_edit(
            &series,
            &shown,
            &serde_json::to_value(input)?,
            key,
            following,
        )?)?)
    }

    /// Keep a series ended where "this and following" ended it, after its pattern changed.
    fn keep_end(&mut self, stop: Option<String>) -> Result<(), StoreError> {
        if self.body.repeat.is_some()
            && let Some(stop) = stop
            && let Some((first, _)) = self.slots(&[0].into())?.remove(&0)
            && first < stop
        {
            self.stop = Some(stop);
        }
        Ok(())
    }

    /// Make the first occurrence show `shown`, as an exception if the series differs.
    fn show_first(&mut self, shown: EventInput) -> Result<(), StoreError> {
        if self.body.repeat.is_none() {
            self.body = shown;
            return Ok(());
        }
        let Some((key, when)) = self.slots(&[0].into())?.remove(&0) else {
            return Ok(());
        };
        let mut generated = self.body.clone();
        generated.repeat = None;
        generated.when = serde_json::from_value(when)?;
        let bounds = |input: &EventInput| -> Result<_, StoreError> {
            Ok(time::bounds(&serde_json::to_value(&input.when)?)?)
        };
        let same_time = bounds(&generated)? == bounds(&shown)?;
        generated.when = shown.when.clone();
        if !same_time || generated != shown {
            self.exceptions.insert(key, Some(shown));
        }
        Ok(())
    }

    fn carry(
        &mut self,
        old: &Snapshot,
        first: usize,
        exceptions: BTreeMap<String, Option<EventInput>>,
    ) -> Result<(), StoreError> {
        let mut positions = BTreeMap::new();
        for (key, body) in exceptions {
            let meeting = old.exception_meetings.get(&key).cloned();
            positions.insert(old.instance_ordinal(&key)? - first, (key, body, meeting));
        }
        let mut slots = self.slots(&positions.keys().copied().collect())?;
        let series_when = serde_json::to_value(&old.body.when)?;
        for (position, (key, mut body, meeting)) in positions {
            let Some((new_key, when)) = slots.remove(&position) else {
                continue;
            };
            // An exception that never left its slot moves with the series.
            if let Some(body) = &mut body
                && time::bounds(&serde_json::to_value(&body.when)?)?
                    == time::bounds(&edit::slot_when(&series_when, &key)?)?
            {
                body.when = serde_json::from_value(when)?;
            }
            if let Some(meeting) = meeting {
                self.exception_meetings.insert(new_key.clone(), meeting);
            }
            self.exceptions.insert(new_key, body);
        }
        Ok(())
    }

    fn meeting_at(&self, key: Option<&str>) -> Option<&Meeting> {
        key.and_then(|key| self.exception_meetings.get(key))
            .or(self.meeting.as_ref())
    }

    pub(super) fn occurrence(&self, id: &str, key: String, body: &EventInput) -> Occurrence {
        Occurrence {
            answer: self
                .meeting_at(Some(&key))
                .and_then(|meeting| meeting.answer),
            event_id: id.to_owned(),
            instance_key: key,
            calendar_id: body.calendar_id.clone(),
            title: body.title.clone(),
            when: body.when.clone(),
            kind: body.kind,
            busy: body.busy,
            reminders: body.reminders.clone(),
        }
    }

    fn expand(
        &self,
        id: &str,
        window: std::ops::Range<i64>,
        budget: &mut time::ExpansionBudget,
    ) -> Result<Vec<(i64, Occurrence)>, StoreError> {
        let value = serde_json::to_value(&self.body)?;
        let mut ordinals = Vec::new();
        time::instances_in(&value, window.clone(), budget, |when, _| {
            ordinals.push(when);
            true
        })?;
        let mut out = Vec::new();
        for when in ordinals {
            let key = time::key(&when)?;
            if self.stop.as_ref().is_some_and(|stop| key >= *stop)
                || self.exceptions.contains_key(&key)
            {
                continue;
            }
            let (start, end) = time::bounds(&when)?;
            if start < window.end && end > window.start {
                let mut body = self.body.clone();
                body.when = serde_json::from_value(when)?;
                out.push((start, self.occurrence(id, key, &body)));
            }
        }
        for (key, body) in &self.exceptions {
            if let Some(body) = body
                && self.stop.as_ref().is_none_or(|stop| key < stop)
            {
                let (start, end) = time::bounds(&serde_json::to_value(&body.when)?)?;
                if start < window.end && end > window.start {
                    budget.instance()?;
                    out.push((start, self.occurrence(id, key.clone(), body)));
                }
            }
        }
        Ok(out)
    }

    fn instance_start(&self, key: &str) -> Result<i64, StoreError> {
        if self.stop.as_deref().is_some_and(|stop| key >= stop) {
            return Err(StoreError::InvalidSource);
        }
        if key.contains('T') {
            Ok(time::instant(key)?)
        } else {
            let when = serde_json::to_value(&self.body.when)?;
            Ok(time::midnight(
                time::date(key)?,
                time::zone(when["timezone"].as_str().ok_or(StoreError::InvalidSource)?)?,
            ))
        }
    }

    fn instance_ordinal(&self, key: &str) -> Result<usize, StoreError> {
        if self.body.repeat.is_none() {
            return Err(StoreError::InvalidSource);
        }
        let start = self.instance_start(key)?;
        let mut found = None;
        time::instances_in(
            &serde_json::to_value(&self.body)?,
            i64::MIN..start + 1,
            &mut time::ExpansionBudget::default(),
            |when, ordinal| {
                if time::key(&when).is_ok_and(|candidate| candidate == key) {
                    found = Some(ordinal);
                }
                found.is_none()
            },
        )?;
        found.ok_or(StoreError::InvalidSource)
    }
}

/// Whether guests would see no difference: the time is left to the caller, and what only this
/// app or this user knows (type, meeting link, reminders) and outer spaces do not count.
fn same_for_guests(a: &EventInput, b: &EventInput) -> bool {
    let shared = |input: &EventInput| {
        let text = |value: &Option<String>| value.as_deref().unwrap_or_default().trim().to_owned();
        let mut guests: Vec<_> = input
            .guests
            .iter()
            .map(|g| g.email.to_lowercase())
            .collect();
        guests.sort();
        (
            input.title.trim().to_owned(),
            text(&input.location),
            text(&input.description),
            input.busy,
            guests,
        )
    };
    shared(a) == shared(b) && a.repeat == b.repeat
}

/// Whether every queued change of this event is still only on this device.
fn never_sent(db: &Connection, calendar: CalendarId, id: &str) -> Result<bool, StoreError> {
    Ok(db.query_row(
        "SELECT COUNT(*)>0 AND COUNT(json_extract(snapshot,'$.attempted'))=0
         AND COUNT(json_extract(snapshot,'$.legacy'))=0
         FROM outbox WHERE calendar=?1 AND event=?2",
        params![calendar.to_string(), id],
        |row| row.get(0),
    )?)
}

/// Store the event and its history entry, without queueing anything.
fn record(
    db: &Connection,
    calendar: CalendarId,
    id: &str,
    snapshot: &Snapshot,
    deleted: bool,
) -> Result<Revision, StoreError> {
    let encoded = serde_json::to_string(snapshot)?;
    let saved_at = Utc::now().to_rfc3339();
    let calendar = calendar.to_string();
    let number = db.query_row("INSERT INTO event(calendar,id,revision,snapshot,deleted) VALUES (?1,?2,1,?3,?4)
        ON CONFLICT(calendar,id) DO UPDATE SET revision=revision+1,snapshot=excluded.snapshot,deleted=excluded.deleted
        RETURNING revision", params![calendar,id,encoded,deleted], |row| row.get(0))?;
    db.execute(
        "INSERT INTO revision VALUES (?1,?2,?3,?4,?5,?6)",
        params![calendar, id, number, encoded, deleted, saved_at],
    )?;
    db.execute(
        "DELETE FROM revision WHERE calendar=?1 AND event=?2 AND number <= ?3",
        params![calendar, id, number - legacy::MAX_HISTORY_PER_EVENT as i64],
    )?;
    Ok(Revision {
        number,
        event: snapshot.event(id)?,
        deleted,
        saved_at,
    })
}

fn save_revision(
    db: &Connection,
    calendar: CalendarId,
    id: &str,
    snapshot: &Snapshot,
    deleted: bool,
) -> Result<Revision, StoreError> {
    let encoded = serde_json::to_string(snapshot)?;
    let provider = calendar_provider(db, calendar)?;
    let current = if provider.supports_guests() {
        db.query_row(
            "SELECT snapshot,deleted,remote_id IS NOT NULL FROM event WHERE calendar=?1 AND id=?2",
            params![calendar.to_string(), id],
            |row| Ok((row.get::<_, String>(0)?, row.get(1)?, row.get(2)?)),
        )
        .optional()?
    } else {
        None
    };
    // An event that left its provider is created again, so it has nothing to compare with.
    let unsent_create = matches!(&current, Some((_, false, false)));
    let (previous, restoring) = match current {
        Some((_, true, false)) | None => (None, false),
        Some((previous, was_deleted, _)) => (
            Some(serde_json::from_str::<Snapshot>(&previous)?),
            was_deleted && !deleted,
        ),
    };
    if !deleted && provider.supports_guests() {
        if (snapshot.is_invitation() || snapshot.is_someone_elses()) && previous.is_none() {
            return Err(StoreError::ReadOnly);
        }
        if snapshot.has_guests()
            && (snapshot.body.repeat.is_some() || !snapshot.exceptions.is_empty())
        {
            let series = match &previous {
                Some(previous) => &snapshot.without_shared_changes(previous),
                None => snapshot,
            };
            providers::cloud::encode(provider, series, None)
                .map_err(|_| StoreError::ProviderRecurrenceUnsupported)?;
        }
    }
    let revision = record(db, calendar, id, snapshot, deleted)?;
    if provider.supports_guests() && deleted && unsent_create && never_sent(db, calendar, id)? {
        // The provider never heard of this event.
        db.execute(
            "DELETE FROM outbox WHERE calendar=?1 AND event=?2",
            params![calendar.to_string(), id],
        )?;
        return Ok(revision);
    }
    let calendar = calendar.to_string();
    if calendar != DEVICE_CALENDAR.to_string() {
        let queued = match previous {
            Some(previous) => {
                let mut queued = serde_json::to_value(snapshot)?;
                queued["previous"] = serde_json::to_value(previous)?;
                if restoring {
                    queued["restoring"] = Value::Bool(true);
                }
                serde_json::to_string(&queued)?
            }
            None => encoded,
        };
        db.execute(
            "INSERT INTO outbox(operation,calendar,event,snapshot,deleted) VALUES (?1,?2,?3,?4,?5)",
            params![Uuid::new_v4().to_string(), calendar, id, queued, deleted],
        )?;
    }
    Ok(revision)
}

fn validate(input: &mut EventInput, calendar: CalendarId) -> Result<(), StoreError> {
    input.calendar_id = calendar.to_string();
    if input.title.trim().is_empty() || !input.resource_ids.is_empty() {
        return Err(StoreError::InvalidSource);
    }
    time::validate(&serde_json::to_value(input)?)?;
    Ok(())
}

fn event_sync(value: Option<i64>) -> EventSync {
    match value {
        Some(2) => EventSync::Failed,
        Some(_) => EventSync::Pending,
        None => EventSync::Synced,
    }
}

fn calendar_provider(db: &Connection, calendar: CalendarId) -> Result<Provider, StoreError> {
    let provider: String = db.query_row(
        "SELECT a.provider FROM calendar c JOIN account a ON c.account=a.id WHERE c.id=?1",
        [calendar.to_string()],
        |row| row.get(0),
    )?;
    Provider::parse(&provider)
}

fn validate_guests(provider: Provider, input: &EventInput) -> Result<(), StoreError> {
    if !provider.supports_guests() && !input.guests.is_empty() {
        return Err(StoreError::GuestCalendarRequired);
    }
    Ok(())
}

fn ensure_writable(db: &Connection, calendar: CalendarId) -> Result<(), StoreError> {
    let writable: bool = db
        .query_row(
            "SELECT c.writable AND c.selected AND c.active AND a.ready FROM calendar c JOIN account a ON c.account=a.id WHERE c.id=?1",
            [calendar.to_string()],
            |row| row.get(0),
        )
        .optional()?
        .ok_or(StoreError::InvalidSource)?;
    if writable {
        Ok(())
    } else {
        Err(StoreError::ReadOnly)
    }
}

impl Store {
    pub fn meeting_details(
        &self,
        calendar: CalendarId,
        id: &str,
        key: Option<&str>,
    ) -> Result<Option<MeetingDetails>, StoreError> {
        let encoded: Option<String> = self
            .db()?
            .query_row(
                "SELECT e.snapshot FROM event e JOIN calendar c ON e.calendar=c.id
             JOIN account a ON c.account=a.id WHERE e.calendar=?1 AND e.id=?2 AND e.deleted=0
             AND a.provider IN ('google','microsoft')",
                params![calendar.to_string(), id],
                |row| row.get(0),
            )
            .optional()?;
        let Some(encoded) = encoded else {
            return Ok(None);
        };
        let snapshot: Snapshot = serde_json::from_str(&encoded)?;
        let meeting = snapshot.meeting_at(key);
        let body = key
            .and_then(|key| snapshot.exceptions.get(key).and_then(Option::as_ref))
            .unwrap_or(&snapshot.body);
        let attendees = body
            .guests
            .iter()
            .map(|guest| {
                meeting
                    .and_then(|meeting| {
                        meeting
                            .attendees
                            .iter()
                            .find(|a| a.email.eq_ignore_ascii_case(&guest.email))
                    })
                    .cloned()
                    .unwrap_or_else(|| Attendee {
                        email: guest.email.clone(),
                        answer: Answer::Pending,
                        note: String::new(),
                        proposal: None,
                    })
            })
            .collect();
        let invitation = meeting.and_then(|meeting| {
            Some(Invitation {
                organizer: meeting.organizer.clone(),
                location: body.location.clone(),
                title: body.title.clone(),
                when: body.when.clone(),
                answer: meeting.answer?,
                note: meeting
                    .own_email
                    .as_ref()
                    .and_then(|email| {
                        meeting
                            .attendees
                            .iter()
                            .find(|a| a.email.eq_ignore_ascii_case(email))
                    })
                    .map(|a| a.note.clone())
                    .unwrap_or_default(),
                proposal: None,
            })
        });
        Ok(Some(MeetingDetails {
            guests: body.guests.clone(),
            attendees,
            invitation,
            editable: meeting.is_none_or(|meeting| meeting.editable),
        }))
    }

    pub async fn reply_to_meeting(
        &self,
        calendar: CalendarId,
        id: &str,
        key: Option<&str>,
        reply: Response,
    ) -> Result<(), StoreError> {
        let (account, locator, remote_id, encoded) = self.db()?.query_row(
            "SELECT c.account,c.locator,e.remote_id,e.snapshot FROM event e JOIN calendar c ON e.calendar=c.id
             WHERE e.calendar=?1 AND e.id=?2 AND e.deleted=0 AND c.active=1",
            params![calendar.to_string(), id],
            |row| Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?, row.get::<_, String>(2)?, row.get::<_, String>(3)?)),
        )?;
        let account = account.parse()?;
        {
            let lock = self.sync_lock(account)?;
            let _sync = lock.lock().await;
            let providers::Adapter::Cloud(session) = self.adapter(account).await? else {
                return Err(StoreError::ReadOnly);
            };
            let snapshot: Snapshot = serde_json::from_str(&encoded)?;
            let instance = if let Some(key) = key.filter(|_| snapshot.body.repeat.is_some()) {
                let when = serde_json::to_value(&snapshot.body.when)?;
                let seconds = if key.contains('T') {
                    time::instant(key)?
                } else {
                    time::midnight(
                        time::date(key)?,
                        time::zone(when["timezone"].as_str().ok_or(StoreError::InvalidSource)?)?,
                    )
                };
                let original =
                    DateTime::from_timestamp_millis(seconds).ok_or(StoreError::InvalidSource)?;
                Some(
                    session
                        .reply_instance(&self.0.http, &locator, &remote_id, original)
                        .await?,
                )
            } else {
                None
            };
            session
                .reply(
                    &self.0.http,
                    &locator,
                    instance.as_deref().unwrap_or(&remote_id),
                    reply,
                )
                .await?;
        }
        self.schedule_refresh(account, false);
        Ok(())
    }

    pub async fn event(
        &self,
        calendar: CalendarId,
        id: &str,
    ) -> Result<(Event, Revision, EventSync), StoreError> {
        let (snapshot, number, saved_at, sync) = self.db()?.query_row(
            "SELECT e.snapshot,e.revision,COALESCE(r.saved_at,''), (SELECT MAX(1+failed) FROM outbox WHERE calendar=e.calendar AND event=e.id) FROM event e LEFT JOIN revision r
            ON (r.calendar,r.event,r.number)=(e.calendar,e.id,e.revision)
            WHERE e.calendar=?1 AND e.id=?2 AND e.deleted=0",
            params![calendar.to_string(), id],
            |row| Ok((row.get::<_, String>(0)?,row.get(1)?,row.get(2)?,row.get::<_, Option<i64>>(3)?)),
        ).optional()?.ok_or(StoreError::InvalidSource)?;
        let event = serde_json::from_str::<Snapshot>(&snapshot)?.event(id)?;
        Ok((
            event.clone(),
            Revision {
                number,
                event,
                deleted: false,
                saved_at,
            },
            event_sync(sync),
        ))
    }

    pub async fn create_event(
        &self,
        calendar: CalendarId,
        input: EventInput,
    ) -> Result<Revision, StoreError> {
        self.mutate(calendar, EventMutation::Create(input)).await
    }

    pub async fn update_event(
        &self,
        calendar: CalendarId,
        id: &str,
        input: EventInput,
        scope: Scope,
        instance: Option<&str>,
    ) -> Result<Revision, StoreError> {
        ensure_writable(&*self.db()?, calendar)?;
        let (_, revision, _) = self.event(calendar, id).await?;
        self.mutate(
            calendar,
            EventMutation::Update {
                event_id: id.into(),
                expected_revision: revision.number,
                input,
                scope,
                instance_key: instance.map(str::to_owned),
            },
        )
        .await
    }

    pub async fn delete_event(
        &self,
        calendar: CalendarId,
        id: &str,
        scope: Scope,
        instance: Option<&str>,
    ) -> Result<(), StoreError> {
        ensure_writable(&*self.db()?, calendar)?;
        let (_, revision, _) = self.event(calendar, id).await?;
        self.mutate(
            calendar,
            EventMutation::Delete {
                event_id: id.into(),
                expected_revision: revision.number,
                scope,
                instance_key: instance.map(str::to_owned),
            },
        )
        .await?;
        Ok(())
    }

    /// Read the event definition, or its effective fields at a selected recurrence key.
    pub async fn event_at(
        &self,
        calendar: CalendarId,
        id: &str,
        instance_key: Option<&str>,
    ) -> Result<Event, StoreError> {
        let encoded: String = self
            .db()?
            .query_row(
                "SELECT snapshot FROM event WHERE calendar=?1 AND id=?2 AND deleted=0",
                params![calendar.to_string(), id],
                |row| row.get(0),
            )
            .optional()?
            .ok_or(StoreError::InvalidSource)?;
        let snapshot: Snapshot = serde_json::from_str(&encoded)?;
        let Some(key) = instance_key else {
            return snapshot.event(id);
        };
        let start = snapshot.instance_start(key)?;
        if let Some(override_body) = snapshot.exceptions.get(key) {
            let body = override_body.as_ref().ok_or(StoreError::InvalidSource)?;
            return Snapshot::new(body.clone()).event(id);
        }
        let mut event = snapshot.event(id)?;
        let matches = snapshot.expand(
            id,
            start..start.saturating_add(1),
            &mut time::ExpansionBudget::default(),
        )?;
        let occurrence = matches
            .into_iter()
            .find(|(_, item)| item.instance_key == key)
            .ok_or(StoreError::InvalidSource)?
            .1;
        event.when = occurrence.when;
        Ok(event)
    }

    /// The definition of a series and the same event as its occurrence at `key` shows it,
    /// both carrying the series repeat rule.
    pub async fn event_for_form(
        &self,
        calendar: CalendarId,
        id: &str,
        key: Option<&str>,
    ) -> Result<Event, StoreError> {
        let (series, _, _) = self.event(calendar, id).await?;
        match key {
            Some(key) if series.repeat.is_some() => {
                let mut shown = self.event_at(calendar, id, Some(key)).await?;
                shown.repeat = series.repeat;
                Ok(shown)
            }
            _ => Ok(series),
        }
    }

    /// An `.ics` document of every event in the calendar.
    pub async fn export_ics(&self, calendar: CalendarId) -> Result<String, StoreError> {
        let rows = {
            let db = self.db()?;
            let mut stmt = db.prepare(
                "SELECT id,snapshot FROM event WHERE calendar=?1 AND deleted=0 ORDER BY id",
            )?;
            stmt.query_map([calendar.to_string()], |row| {
                Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
            })?
            .collect::<Result<Vec<_>, _>>()?
        };
        let events = rows
            .into_iter()
            .map(|(id, value)| serde_json::from_str::<Snapshot>(&value)?.export(&id))
            .collect::<Result<Vec<_>, StoreError>>()?;
        Ok(ics::serialize(&events, Utc::now().timestamp_millis())?)
    }

    /// Put an event back as it was before an edit or delete, unless it changed since.
    pub async fn undo(&self, point: &UndoPoint) -> Result<(), StoreError> {
        let UndoPoint {
            calendar,
            event_id,
            before,
            after,
            split,
        } = point;
        {
            let mut db = self.db()?;
            let tx = db.transaction()?;
            ensure_writable(&tx, *calendar)?;
            ensure_revision(&tx, *calendar, event_id, *after)?;
            let snapshot: String = tx
                .query_row(
                    "SELECT snapshot FROM revision WHERE calendar=?1 AND event=?2 AND number=?3",
                    params![calendar.to_string(), event_id, before],
                    |row| row.get(0),
                )
                .optional()?
                .ok_or(StoreError::InvalidSource)?;
            // An operation that was not sent yet is replaced, so guests get no mail about it.
            // If it did reach the provider, the restored event is compared and sent instead.
            let queued: Option<(i64, bool, bool)> =
                if calendar_provider(&tx, *calendar)?.supports_guests() {
                    tx.query_row(
                        "SELECT sequence,deleted,json_extract(snapshot,'$.attempted') IS NULL
                         AND json_extract(snapshot,'$.legacy') IS NULL
                         FROM outbox WHERE calendar=?1 AND event=?2 ORDER BY sequence DESC LIMIT 1",
                        params![calendar.to_string(), event_id],
                        |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
                    )
                    .optional()?
                } else {
                    None
                };
            let unsent = queued.is_some();
            if let Some((sequence, _, _)) = queued {
                tx.execute("DELETE FROM outbox WHERE sequence=?1", [sequence])?;
            }
            let restored: Snapshot = serde_json::from_str(&snapshot)?;
            if let Some((_, _, true)) = queued {
                // It never left this device, so there is nothing to take back. Pulls skipped
                // the event while it was queued, so read the calendar again.
                record(&tx, *calendar, event_id, &restored, false)?;
                tx.execute(
                    "UPDATE calendar SET cursor=NULL WHERE id=?1",
                    [calendar.to_string()],
                )?;
            } else {
                save_revision(&tx, *calendar, event_id, &restored, false)?;
                if let Some((_, false, _)) = queued {
                    tx.execute(
                        "UPDATE outbox SET snapshot=json_set(snapshot,'$.undoing',json('true'))
                         WHERE sequence=(SELECT MAX(sequence) FROM outbox WHERE calendar=?1 AND event=?2)",
                        params![calendar.to_string(), event_id],
                    )?;
                }
            }
            if unsent && let Some(split) = split {
                // The new series was waiting for that operation.
                tx.execute(
                    "DELETE FROM event WHERE calendar=?1 AND id=?2",
                    params![calendar.to_string(), split],
                )?;
            } else if let Some(split) = split {
                let snapshot: String = tx.query_row(
                    "SELECT snapshot FROM event WHERE calendar=?1 AND id=?2",
                    params![calendar.to_string(), split],
                    |row| row.get(0),
                )?;
                save_revision(
                    &tx,
                    *calendar,
                    split,
                    &serde_json::from_str(&snapshot)?,
                    true,
                )?;
            }
            tx.commit()?;
        }
        self.local_events_changed(*calendar);
        Ok(())
    }

    pub async fn occurrences(
        &self,
        calendar: CalendarId,
        range: Range,
    ) -> Result<Vec<(Occurrence, EventSync)>, StoreError> {
        let start = time::instant(&range.start)?;
        let end = time::instant(&range.end)?;
        if start >= end {
            return Err(StoreError::InvalidSource);
        }
        let snapshots = {
            let db = self.db()?;
            let mut stmt =
                db.prepare("SELECT e.id,e.snapshot,(SELECT MAX(1+failed) FROM outbox WHERE calendar=e.calendar AND event=e.id) FROM event e WHERE calendar=?1 AND deleted=0")?;
            stmt.query_map([calendar.to_string()], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, Option<i64>>(2)?,
                ))
            })?
            .collect::<Result<Vec<_>, _>>()?
        };
        let mut occurrences = Vec::new();
        let mut budget = time::ExpansionBudget::default();
        for (id, value, status) in snapshots {
            occurrences.extend(
                serde_json::from_str::<Snapshot>(&value)?
                    .expand(&id, start..end, &mut budget)?
                    .into_iter()
                    .map(|(start, item)| (start, item, event_sync(status))),
            );
        }
        occurrences.sort_by(|(a, x, _), (b, y, _)| {
            (a, &x.event_id, &x.instance_key).cmp(&(b, &y.event_id, &y.instance_key))
        });
        Ok(occurrences
            .into_iter()
            .map(|(_, item, status)| (item, status))
            .collect())
    }

    pub async fn history(
        &self,
        calendar: CalendarId,
        event_id: &str,
    ) -> Result<Vec<Revision>, StoreError> {
        let db = self.db()?;
        let mut stmt = db.prepare("SELECT number,snapshot,deleted,saved_at FROM revision WHERE calendar=?1 AND event=?2 ORDER BY number DESC")?;
        stmt.query_map(params![calendar.to_string(), event_id], |row| {
            Ok((
                row.get(0)?,
                row.get::<_, String>(1)?,
                row.get(2)?,
                row.get(3)?,
            ))
        })?
        .map(|row| {
            let (number, snapshot, deleted, saved_at) = row?;
            Ok(Revision {
                number,
                event: serde_json::from_str::<Snapshot>(&snapshot)?.event(event_id)?,
                deleted,
                saved_at,
            })
        })
        .collect()
    }

    pub async fn restore(
        &self,
        calendar: CalendarId,
        event_id: &str,
        from: i64,
        expected_revision: i64,
    ) -> Result<Revision, StoreError> {
        let result = {
            let mut db = self.db()?;
            let tx = db.transaction()?;
            ensure_writable(&tx, calendar)?;
            ensure_revision(&tx, calendar, event_id, expected_revision)?;
            let (snapshot, deleted): (String, bool) = tx.query_row("SELECT snapshot,deleted FROM revision WHERE calendar=?1 AND event=?2 AND number=?3",
                params![calendar.to_string(), event_id, from], |row| Ok((row.get(0)?,row.get(1)?))).optional()?.ok_or(StoreError::InvalidSource)?;
            let result = save_revision(
                &tx,
                calendar,
                event_id,
                &serde_json::from_str(&snapshot)?,
                deleted,
            )?;
            tx.commit()?;
            result
        };
        self.local_events_changed(calendar);
        Ok(result)
    }

    pub async fn mutate(
        &self,
        calendar: CalendarId,
        op: EventMutation,
    ) -> Result<Revision, StoreError> {
        Ok(self.mutate_undoable(calendar, op).await?.0)
    }

    /// [`Store::mutate`], also returning how to undo an update or delete.
    pub async fn mutate_undoable(
        &self,
        calendar: CalendarId,
        op: EventMutation,
    ) -> Result<(Revision, Option<UndoPoint>), StoreError> {
        let result = {
            let mut db = self.db()?;
            let tx = db.transaction()?;
            ensure_writable(&tx, calendar)?;
            let undo = |event_id: &str, before: i64, after: &Revision, split: Option<String>| {
                Some(UndoPoint {
                    calendar,
                    event_id: event_id.to_owned(),
                    before,
                    after: after.number,
                    split,
                })
            };
            let provider = calendar_provider(&tx, calendar)?;
            let result = match op {
                EventMutation::Create(mut input) => {
                    validate(&mut input, calendar)?;
                    validate_guests(provider, &input)?;
                    let revision = save_revision(
                        &tx,
                        calendar,
                        &Uuid::new_v4().to_string(),
                        &Snapshot::new(input),
                        false,
                    )?;
                    (revision, None)
                }
                EventMutation::Update {
                    event_id,
                    expected_revision,
                    mut input,
                    scope,
                    instance_key,
                } => {
                    validate(&mut input, calendar)?;
                    validate_guests(provider, &input)?;
                    let (revision, split) = modify(
                        &tx,
                        calendar,
                        &event_id,
                        expected_revision,
                        Some(input),
                        scope,
                        instance_key,
                    )?;
                    let point = undo(&event_id, expected_revision, &revision, split);
                    (revision, point)
                }
                EventMutation::Delete {
                    event_id,
                    expected_revision,
                    scope,
                    instance_key,
                } => {
                    let (revision, split) = modify(
                        &tx,
                        calendar,
                        &event_id,
                        expected_revision,
                        None,
                        scope,
                        instance_key,
                    )?;
                    // Only the organizer can put a guest back on a meeting.
                    let point = undo(&event_id, expected_revision, &revision, split)
                        .filter(|_| !revision_is_invitation(&tx, calendar, &event_id));
                    (revision, point)
                }
            };
            tx.commit()?;
            result
        };
        self.local_events_changed(calendar);
        Ok(result)
    }

    pub async fn import_ics(
        &self,
        calendar: CalendarId,
        source: &str,
        timezone: &str,
    ) -> Result<usize, StoreError> {
        let events = parse_ics(source, &calendar.to_string(), timezone)?;
        self.import(
            calendar,
            events.into_iter().map(|(_, event)| event).collect(),
        )
    }

    pub async fn import_timetable(
        &self,
        calendar: CalendarId,
        input: vietcal_client::TimetableImportInput,
    ) -> Result<timetable::TimetablePreview, StoreError> {
        let term = |raw: Option<String>| {
            raw.as_deref()
                .map(|s| timetable::parse_date_flex(s).ok_or(StoreError::InvalidSource))
                .transpose()
        };
        let preview = timetable::parse_timetable(
            &input.content,
            term(input.default_term_start)?,
            term(input.default_term_end)?,
        );
        if input.dry_run != Some(true) {
            let timezone = input.timezone.as_deref().unwrap_or("Asia/Ho_Chi_Minh");
            let events = preview
                .entries
                .iter()
                .filter(|entry| entry.valid)
                .map(|entry| {
                    Ok(Snapshot::new(serde_json::from_value(
                        timetable::entry_to_event_input(entry, &calendar.to_string(), timezone)?,
                    )?))
                })
                .collect::<Result<Vec<_>, StoreError>>()?;
            self.import(calendar, events)?;
        }
        Ok(preview)
    }

    fn import(&self, calendar: CalendarId, events: Vec<Snapshot>) -> Result<usize, StoreError> {
        let count = events.len();
        {
            let mut db = self.db()?;
            let tx = db.transaction()?;
            ensure_writable(&tx, calendar)?;
            for mut snapshot in events {
                validate(&mut snapshot.body, calendar)?;
                validate_guests(calendar_provider(&tx, calendar)?, &snapshot.body)?;
                save_revision(&tx, calendar, &Uuid::new_v4().to_string(), &snapshot, false)?;
            }
            tx.commit()?;
        }
        self.local_events_changed(calendar);
        Ok(count)
    }

    pub async fn reminders(
        &self,
        calendar: CalendarId,
        start: DateTime<Utc>,
        end: DateTime<Utc>,
    ) -> Result<Vec<ReminderDue>, StoreError> {
        if start >= end {
            return Err(StoreError::InvalidSource);
        }
        let horizon = end
            .checked_add_signed(chrono::Duration::minutes(time::MAX_REMINDER_MINUTES))
            .ok_or(StoreError::InvalidSource)?;
        let mut due = Vec::new();
        for (item, _) in self
            .occurrences(
                calendar,
                Range {
                    start: start.to_rfc3339(),
                    end: horizon.to_rfc3339(),
                },
            )
            .await?
        {
            let (begin, _) = time::bounds(&serde_json::to_value(&item.when)?)?;
            for reminder in &item.reminders {
                if reminder.channel == vietcal_client::ReminderChannel::InApp
                    && let Some(due_at) = DateTime::from_timestamp_millis(
                        begin - reminder.minutes_before * time::MINUTE,
                    )
                    && start <= due_at
                    && due_at < end
                {
                    due.push(ReminderDue {
                        occurrence: item.clone(),
                        due_at,
                    });
                }
            }
        }
        due.sort_by_key(|item| item.due_at);
        Ok(due)
    }
}

pub(crate) fn parse_ics(
    source: &str,
    calendar: &str,
    timezone: &str,
) -> Result<Vec<(String, Snapshot)>, StoreError> {
    ics::parse_import(complete_ics(source)?, calendar, timezone, || {
        Uuid::new_v4().to_string()
    })?
    .into_iter()
    .map(Snapshot::imported)
    .collect()
}

pub(crate) fn parse_feed(source: &str) -> Result<Vec<(String, Snapshot)>, StoreError> {
    ics::parse_subscription(complete_ics(source)?, "", "Asia/Ho_Chi_Minh")?
        .into_iter()
        .map(Snapshot::imported)
        .collect()
}

fn complete_ics(source: &str) -> Result<&str, StoreError> {
    if !source
        .trim_end()
        .lines()
        .last()
        .is_some_and(|line| line.trim().eq_ignore_ascii_case("END:VCALENDAR"))
    {
        return Err(StoreError::InvalidSource);
    }
    Ok(source.trim_start_matches('\u{feff}'))
}

fn revision_is_invitation(db: &Connection, calendar: CalendarId, id: &str) -> bool {
    db.query_row(
        "SELECT deleted AND json_extract(snapshot,'$.meeting.answer') IS NOT NULL
         FROM event WHERE calendar=?1 AND id=?2",
        params![calendar.to_string(), id],
        |row| row.get(0),
    )
    .unwrap_or(false)
}

fn ensure_revision(
    db: &Connection,
    calendar: CalendarId,
    id: &str,
    expected: i64,
) -> Result<(), StoreError> {
    let revision: i64 = db
        .query_row(
            "SELECT revision FROM event WHERE calendar=?1 AND id=?2",
            params![calendar.to_string(), id],
            |row| row.get(0),
        )
        .optional()?
        .ok_or(StoreError::InvalidSource)?;
    if revision != expected {
        return Err(StoreError::StaleRevision);
    }
    Ok(())
}

fn modify(
    db: &Connection,
    calendar: CalendarId,
    id: &str,
    expected: i64,
    replacement: Option<EventInput>,
    scope: Scope,
    key: Option<String>,
) -> Result<(Revision, Option<String>), StoreError> {
    ensure_revision(db, calendar, id, expected)?;
    let encoded: String = db
        .query_row(
            "SELECT snapshot FROM event WHERE calendar=?1 AND id=?2 AND deleted=0",
            params![calendar.to_string(), id],
            |row| row.get(0),
        )
        .optional()?
        .ok_or(StoreError::InvalidSource)?;
    // A pulled event has no stored revision yet; undo needs the state being replaced.
    db.execute(
        "INSERT OR IGNORE INTO revision SELECT calendar,id,revision,snapshot,deleted,?3
        FROM event WHERE calendar=?1 AND id=?2",
        params![calendar.to_string(), id, Utc::now().to_rfc3339()],
    )?;
    let mut snapshot: Snapshot = serde_json::from_str(&encoded)?;
    let others: Vec<_> = [
        snapshot.meeting_at(key.as_deref()),
        snapshot.meeting.as_ref(),
    ]
    .into_iter()
    .flatten()
    .filter(|meeting| !meeting.editable)
    .collect();
    if others.iter().any(|meeting| meeting.answer.is_none()) {
        return Err(StoreError::ReadOnly);
    }
    if !others.is_empty() {
        // A guest may remove the meeting from their own calendar or change its reminders.
        if snapshot.body.repeat.is_some() && scope != Scope::All {
            return Err(StoreError::ProviderRecurrenceUnsupported);
        }
        if let Some(input) = replacement {
            let shown = match &key {
                Some(key) if snapshot.body.repeat.is_some() => snapshot.shown_at(key)?,
                _ => snapshot.body.clone(),
            };
            let bounds = |input: &EventInput| -> Result<_, StoreError> {
                Ok(time::bounds(&serde_json::to_value(&input.when)?)?)
            };
            let same_time = bounds(&input)? == bounds(&shown)?;
            let reminders = input.reminders.clone();
            let rest = EventInput {
                reminders: shown.reminders.clone(),
                when: shown.when.clone(),
                ..input
            };
            if !same_time || rest != shown {
                return Err(StoreError::ReadOnly);
            }
            snapshot.body.reminders = reminders;
            return Ok((save_revision(db, calendar, id, &snapshot, false)?, None));
        }
        return Ok((save_revision(db, calendar, id, &snapshot, true)?, None));
    }
    // From the first occurrence on is the whole series: do not cancel it and invite again.
    let scope = if scope == Scope::Following
        && replacement.is_some()
        && snapshot.has_guests()
        && key
            .as_deref()
            .map(|key| {
                // Dates cancelled before this one do not count.
                let before = snapshot
                    .exceptions
                    .range::<str, _>((std::ops::Bound::Unbounded, std::ops::Bound::Excluded(key)));
                let cancelled = before.filter(|(_, body)| body.is_none()).count();
                Ok::<_, StoreError>(snapshot.instance_ordinal(key)? == cancelled)
            })
            .transpose()?
            == Some(true)
    {
        Scope::All
    } else {
        scope
    };
    if scope == Scope::Following
        && snapshot.has_guests()
        && let (Some(input), Some(key)) = (&replacement, &key)
    {
        // A split sends guests a cancellation and a new invitation. Do not when nothing they
        // can see was changed.
        let shown = snapshot.shown_at(key)?;
        if time::bounds(&serde_json::to_value(&input.when)?)?
            == time::bounds(&serde_json::to_value(&shown.when)?)?
            && same_for_guests(input, &shown)
        {
            return Err(StoreError::ProviderRecurrenceUnsupported);
        }
    }
    let mut deleted = false;
    if scope == Scope::All || snapshot.body.repeat.is_none() {
        if let Some(mut body) = replacement {
            // With an occurrence key the input is what was saved on that occurrence.
            if snapshot.body.repeat.is_some()
                && let Some(key) = &key
            {
                snapshot.instance_ordinal(key)?;
                body = snapshot.series_input(key, false, &body)?;
                validate(&mut body, calendar)?;
            }
            if snapshot.body.repeat != body.repeat || snapshot.body.when != body.when {
                let old = snapshot.clone();
                let exceptions = std::mem::take(&mut snapshot.exceptions);
                snapshot.exception_meetings.clear();
                let stop = snapshot.stop.take();
                snapshot.body = body;
                if same_pattern(&old.body.repeat, &snapshot.body.repeat) {
                    if let Some(stop) = stop {
                        let mut uncut = old.clone();
                        uncut.stop = None;
                        let cut = uncut.instance_ordinal(&stop)?;
                        snapshot.stop = snapshot
                            .slots(&[cut].into())?
                            .remove(&cut)
                            .map(|(key, _)| key);
                    }
                    snapshot.carry(&old, 0, exceptions)?;
                } else {
                    snapshot.keep_end(stop)?;
                }
            } else {
                snapshot.body = body;
            }
        } else {
            deleted = true;
        }
    } else {
        let key = key.ok_or(StoreError::InvalidSource)?;
        let ordinal = snapshot.instance_ordinal(&key)?;
        if scope == Scope::This {
            snapshot.exceptions.insert(
                key.clone(),
                replacement.map(|mut input| {
                    input.repeat = None;
                    input
                }),
            );
        } else {
            let original = snapshot.clone();
            let replacement = match replacement {
                Some(input) => {
                    let mut body = snapshot.series_input(&key, true, &input)?;
                    validate(&mut body, calendar)?;
                    Some((body, input))
                }
                None => None,
            };
            let old_stop = snapshot.stop.replace(key.clone());
            if let Some((body, mut edited)) = replacement {
                let mut tail = snapshot.exceptions.split_off(&key);
                snapshot.exception_meetings.split_off(&key);
                // The clicked occurrence shows what was saved, not its old exception.
                let own = tail.remove(&key).flatten().is_some();
                let mut source = original;
                source.stop = old_stop.clone();
                let same = same_pattern(&source.body.repeat, &body.repeat);
                let mut next = Snapshot::new(body);
                if !same {
                    next.keep_end(old_stop)?;
                } else {
                    if let Some(stop) = &old_stop {
                        let cut = {
                            let mut uncut = source.clone();
                            uncut.stop = None;
                            uncut.instance_ordinal(stop)? - ordinal
                        };
                        next.stop = next.slots(&[cut].into())?.remove(&cut).map(|(key, _)| key);
                    }
                    next.carry(&source, ordinal, tail)?;
                }
                if own {
                    edited.repeat = None;
                    validate(&mut edited, calendar)?;
                    next.show_first(edited)?;
                }
                let split = Uuid::new_v4().to_string();
                let revision = save_revision(db, calendar, id, &snapshot, ordinal == 0)?;
                save_revision(db, calendar, &split, &next, false)?;
                // The new series waits until the old one was cut, or both would show.
                db.execute(
                    "UPDATE outbox SET snapshot=json_set(snapshot,'$.after',
                       (SELECT operation FROM outbox WHERE calendar=?1 AND event=?2 ORDER BY sequence DESC LIMIT 1))
                     WHERE calendar=?1 AND event=?3",
                    params![calendar.to_string(), id, split],
                )?;
                return Ok((revision, Some(split)));
            }
            snapshot.exceptions.retain(|exception, _| *exception < key);
            snapshot
                .exception_meetings
                .retain(|exception, _| *exception < key);
            deleted = ordinal == 0;
        }
    }
    Ok((save_revision(db, calendar, id, &snapshot, deleted)?, None))
}

/// Whether occurrence positions of one rule still mean the same in the other.
fn same_pattern(
    old: &Option<vietcal_client::Repeat>,
    new: &Option<vietcal_client::Repeat>,
) -> bool {
    use vietcal_client::Repeat;
    match (old, new) {
        (Some(Repeat::SolarRule(old)), Some(Repeat::SolarRule(new))) => {
            let shape = |rule: &str| {
                rule.split(';')
                    .filter(|p| p.starts_with("FREQ=") || p.starts_with("INTERVAL="))
                    .map(str::to_owned)
                    .collect::<Vec<_>>()
            };
            shape(&old.rrule) == shape(&new.rrule)
        }
        (Some(Repeat::LunarRule(old)), Some(Repeat::LunarRule(new))) => {
            old.frequency == new.frequency
        }
        _ => false,
    }
}

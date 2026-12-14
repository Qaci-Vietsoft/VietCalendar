//! Source-qualified organization calendars and availability.
use super::*;
use chrono::{DateTime, Utc};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum OrgSource {
    VietCalendar { server: String, user_id: String },
    Google(AccountId),
    Microsoft(AccountId),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Person {
    pub opaque_id: String,
    pub name: String,
    pub email: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GroupStatus {
    Ready,
    ConsentRequired,
    PersonalUnsupported,
    AdminRestricted,
    Offline,
    Failed,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PeopleGroup {
    pub source: OrgSource,
    pub label: String,
    pub status: GroupStatus,
    pub people: Vec<Person>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FollowMode {
    Details,
    BusyOnly,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Follow {
    pub id: CalendarId,
    pub source: OrgSource,
    pub person: Person,
    pub mode: FollowMode,
    pub visible: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct UtcRange {
    pub start: DateTime<Utc>,
    pub end: DateTime<Utc>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Subject {
    Person { source: OrgSource, person: Person },
    Follow(CalendarId),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Availability {
    Known(Vec<UtcRange>),
    Denied,
    Unavailable,
}

#[derive(Clone, Debug)]
pub enum FollowOverlay {
    Details(Vec<Occurrence>),
    BusyOnly(Vec<UtcRange>),
    Denied,
}

use providers::{
    Adapter,
    cloud::{Session, org::email_candidate},
};
use vietcal_client::{AvailabilityInput, Client, Error, Permission};

impl OrgSource {
    fn account(&self) -> Option<(AccountId, Provider)> {
        match self {
            Self::Google(id) => Some((*id, Provider::Google)),
            Self::Microsoft(id) => Some((*id, Provider::Microsoft)),
            Self::VietCalendar { .. } => None,
        }
    }

    fn key(&self) -> (&'static str, String) {
        match self {
            Self::VietCalendar { server, user_id } => {
                ("server", serde_json::json!([server, user_id]).to_string())
            }
            Self::Google(id) => ("google", id.to_string()),
            Self::Microsoft(id) => ("microsoft", id.to_string()),
        }
    }
}

impl From<UtcRange> for Range {
    fn from(range: UtcRange) -> Self {
        Self {
            start: range.start.to_rfc3339(),
            end: range.end.to_rfc3339(),
        }
    }
}

impl TryFrom<Range> for UtcRange {
    type Error = StoreError;

    fn try_from(range: Range) -> Result<Self, StoreError> {
        Ok(Self {
            start: range.start.parse().map_err(|_| StoreError::InvalidSource)?,
            end: range.end.parse().map_err(|_| StoreError::InvalidSource)?,
        })
    }
}

impl GroupStatus {
    pub fn explanation(self, source: &OrgSource) -> Option<&'static str> {
        match self {
            Self::PersonalUnsupported => match source {
                OrgSource::Google(_) => Some(
                    "Danh bạ tổ chức không hỗ trợ Gmail cá nhân. Hãy liên kết tài khoản Google Workspace.",
                ),
                OrgSource::Microsoft(_) => Some(
                    "Danh bạ tổ chức không hỗ trợ Outlook.com cá nhân. Hãy liên kết tài khoản Microsoft 365 cơ quan hoặc trường học.",
                ),
                OrgSource::VietCalendar { .. } => None,
            },
            Self::ConsentRequired => Some("Cần cấp quyền để tìm đồng nghiệp."),
            Self::AdminRestricted => {
                Some("Tổ chức chưa cho phép truy cập danh bạ. Liên hệ quản trị viên để cấp quyền.")
            }
            Self::Offline => Some("Chưa kết nối được với nguồn danh bạ. Hãy thử lại."),
            Self::Failed => Some("Chưa tải được danh bạ. Hãy thử lại."),
            Self::Ready => None,
        }
    }
}

impl Store {
    pub fn set_org_session(&self, session: Option<(OrgSource, Client)>) {
        if let Ok(mut current) = self.0.org_session.lock() {
            *current =
                session.filter(|(source, _)| matches!(source, OrgSource::VietCalendar { .. }));
        }
    }

    pub(crate) fn org_capability(&self, id: AccountId) -> Result<Option<(bool, bool)>, StoreError> {
        Ok(self
            .db()?
            .query_row(
                "SELECT work,granted FROM org_capability WHERE account=?1",
                [id.to_string()],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .optional()?)
    }

    fn org_restricted(&self, id: AccountId) -> Result<bool, StoreError> {
        Ok(self.db()?.query_row(
            "SELECT EXISTS(SELECT 1 FROM org_restriction WHERE account=?1)",
            [id.to_string()],
            |row| row.get(0),
        )?)
    }

    pub(crate) fn set_org_restricted(
        &self,
        id: AccountId,
        restricted: bool,
    ) -> Result<(), StoreError> {
        let statement = if restricted {
            "INSERT OR IGNORE INTO org_restriction(account) VALUES (?1)"
        } else {
            "DELETE FROM org_restriction WHERE account=?1"
        };
        self.db()?.execute(statement, [id.to_string()])?;
        self.notify(StoreChange::Account(id));
        Ok(())
    }

    pub(crate) fn record_org_capability(
        &self,
        id: AccountId,
        work: bool,
        granted: bool,
    ) -> Result<(), StoreError> {
        self.db()?.execute(
            "INSERT INTO org_capability(account,work,granted) VALUES (?1,?2,?3)
            ON CONFLICT(account) DO UPDATE SET work=excluded.work, granted=excluded.granted",
            params![id.to_string(), work, work && granted],
        )?;
        Ok(())
    }

    fn server(&self, source: &OrgSource) -> Result<Client, StoreError> {
        self.0
            .org_session
            .lock()
            .map_err(|_| StoreError::Storage)?
            .as_ref()
            .filter(|(active, _)| active == source)
            .map(|(_, client)| client.clone())
            .ok_or(StoreError::ReadOnly)
    }

    async fn org_cloud(&self, source: &OrgSource) -> Result<Session, StoreError> {
        let (id, provider) = source.account().ok_or(StoreError::InvalidSource)?;
        if self.provider(id)? != provider {
            return Err(StoreError::InvalidSource);
        }
        match self.org_capability(id)? {
            Some((false, _)) => return Err(StoreError::ReadOnly),
            Some((true, false)) => return Err(StoreError::ReauthRequired),
            _ => {}
        }
        let Adapter::Cloud(session) = self.adapter(id).await? else {
            return Err(StoreError::InvalidSource);
        };
        match self.org_capability(id)? {
            Some((true, true)) => Ok(session),
            Some((false, _)) => Err(StoreError::ReadOnly),
            Some((true, false)) => Err(StoreError::ReauthRequired),
            None => Err(StoreError::InvalidSource),
        }
    }

    pub async fn begin_org_consent(&self, source: &OrgSource) -> Result<ConnectStep, StoreError> {
        let (id, provider) = source.account().ok_or(StoreError::InvalidSource)?;
        if self.provider(id)? != provider {
            return Err(StoreError::InvalidSource);
        }
        if self.org_capability(id)?.is_none() {
            self.adapter(id).await?;
        }
        if !self.org_capability(id)?.is_some_and(|(work, _)| work) {
            return Err(StoreError::ReadOnly);
        }
        self.begin_oauth_for(provider, Some(id)).await
    }

    pub async fn search_people(&self, query: &str) -> Vec<PeopleGroup> {
        let mut groups = Vec::new();
        if let Ok(session) = self.0.org_session.lock()
            && let Some((source, _)) = session.as_ref()
        {
            groups.push((source.clone(), "Tổ chức VietCalendar".into()));
        }
        for account in self.accounts().await.unwrap_or_default() {
            let (source, provider) = match account.provider {
                Provider::Google => (OrgSource::Google(account.id), "Google Workspace"),
                Provider::Microsoft => (OrgSource::Microsoft(account.id), "Microsoft 365"),
                _ => continue,
            };
            groups.push((source, format!("{provider} · {}", account.label)));
        }
        let mut requests = tokio::task::JoinSet::new();
        for (index, (source, label)) in groups.into_iter().enumerate() {
            let store = self.clone();
            let query = query.trim().to_owned();
            requests.spawn(async move {
                let result = store.search_source(&source, &query).await;
                let (status, people) = match result {
                    Ok(people) => (GroupStatus::Ready, people),
                    Err(error) => {
                        let personal = source.account().is_some_and(|(id, _)| {
                            store
                                .org_capability(id)
                                .ok()
                                .flatten()
                                .is_some_and(|(work, _)| !work)
                        });
                        let restricted = source
                            .account()
                            .is_some_and(|(id, _)| store.org_restricted(id).unwrap_or(false));
                        let status = if personal {
                            GroupStatus::PersonalUnsupported
                        } else if restricted && error == StoreError::ReauthRequired {
                            GroupStatus::AdminRestricted
                        } else {
                            match error {
                                StoreError::ReadOnly => GroupStatus::AdminRestricted,
                                StoreError::ReauthRequired => GroupStatus::ConsentRequired,
                                StoreError::Offline | StoreError::RetryAfter(_) => {
                                    GroupStatus::Offline
                                }
                                _ => GroupStatus::Failed,
                            }
                        };
                        (status, Vec::new())
                    }
                };
                (
                    index,
                    PeopleGroup {
                        source,
                        label,
                        status,
                        people,
                    },
                )
            });
        }
        let mut results = requests.join_all().await;
        results.sort_by_key(|(index, _)| *index);
        results.into_iter().map(|(_, group)| group).collect()
    }

    async fn search_source(
        &self,
        source: &OrgSource,
        query: &str,
    ) -> Result<Vec<Person>, StoreError> {
        if matches!(source, OrgSource::VietCalendar { .. }) {
            if query.is_empty() {
                return Ok(Vec::new());
            }
            let users = self
                .server(source)?
                .people(Some(query))
                .await
                .map_err(server_error)?;
            return Ok(users
                .into_iter()
                .map(|user| Person {
                    opaque_id: user.id,
                    name: user.name,
                    email: user.email,
                })
                .collect());
        }
        if query.is_empty()
            && let Some((id, _)) = source.account()
            && let Some((work, granted)) = self.org_capability(id)?
        {
            return match (work, granted) {
                (true, true) => Ok(Vec::new()),
                (true, false) => Err(StoreError::ReauthRequired),
                (false, _) => Err(StoreError::ReadOnly),
            };
        }
        let cloud = self.org_cloud(source).await?;
        if query.is_empty() {
            Ok(Vec::new())
        } else {
            cloud.directory(&self.0.http, query).await
        }
    }

    pub async fn add_person_calendar(
        &self,
        source: &OrgSource,
        person: &Person,
    ) -> Result<Follow, StoreError> {
        self.add_follow(source, person, true).await
    }

    /// Restore preferences only when the caller knows the original server and user.
    /// Existing Store visibility takes precedence over the legacy preference.
    pub async fn import_legacy_person_calendar(
        &self,
        original_source: &OrgSource,
        person: &Person,
        visible: bool,
    ) -> Result<Follow, StoreError> {
        if !matches!(original_source, OrgSource::VietCalendar { .. }) {
            return Err(StoreError::InvalidSource);
        }
        self.server(original_source)?;
        if let Some(follow) = self.person_calendars()?.into_iter().find(|follow| {
            follow.source == *original_source && follow.person.opaque_id == person.opaque_id
        }) {
            return Ok(follow);
        }
        self.add_follow(original_source, person, visible).await
    }

    async fn add_follow(
        &self,
        source: &OrgSource,
        person: &Person,
        visible: bool,
    ) -> Result<Follow, StoreError> {
        let mut person = person.clone();
        if matches!(source, OrgSource::Google(_)) {
            person.email = person.email.to_ascii_lowercase();
            if !email_candidate(&person.email) {
                return Err(StoreError::InvalidSource);
            }
            person.opaque_id.clone_from(&person.email);
        }
        let id = CalendarId(Uuid::new_v4());
        let start = Utc::now();
        let range = UtcRange {
            start,
            end: start + chrono::TimeDelta::days(1),
        };
        let mode = match self
            .resolve_overlay(source, &person, id, range, true)
            .await?
        {
            FollowOverlay::Details(_) => FollowMode::Details,
            FollowOverlay::BusyOnly(_) => FollowMode::BusyOnly,
            FollowOverlay::Denied => return Err(StoreError::ReadOnly),
        };
        self.save_follow(source, &person, id, mode, visible)
    }

    fn save_follow(
        &self,
        source: &OrgSource,
        person: &Person,
        id: CalendarId,
        mode: FollowMode,
        visible: bool,
    ) -> Result<Follow, StoreError> {
        let (provider, key) = source.key();
        let account = source.account().map(|(id, _)| id.to_string());
        let (server, viewer) = match source {
            OrgSource::VietCalendar { server, user_id } => (Some(server), Some(user_id)),
            _ => (None, None),
        };
        let db = self.db()?;
        let (id, visible): (String, bool) = db.query_row(
            "INSERT INTO org_follow(id, account, provider, source_key, server, viewer, remote, name, email, details, visible)
             VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11)
             ON CONFLICT(provider,source_key,remote) DO UPDATE SET name=excluded.name, email=excluded.email, details=excluded.details
             RETURNING id,visible",
            params![id.to_string(), account, provider, key, server, viewer, person.opaque_id, person.name, person.email,
                mode == FollowMode::Details, visible],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )?;
        let follow = Follow {
            id: id.parse()?,
            source: source.clone(),
            person: person.clone(),
            mode,
            visible,
        };
        self.notify(StoreChange::Calendar(follow.id));
        Ok(follow)
    }

    pub async fn free_busy(&self, range: UtcRange, subjects: &[Subject]) -> Vec<Availability> {
        let mut results = Vec::with_capacity(subjects.len());
        // Bound the number of in-flight requests while preserving the subject order.
        for chunk in subjects.chunks(8) {
            let mut requests = tokio::task::JoinSet::new();
            for (index, subject) in chunk.iter().cloned().enumerate() {
                let store = self.clone();
                requests.spawn(async move { (index, store.subject_busy(range, subject).await) });
            }
            let mut chunk_results = requests.join_all().await;
            chunk_results.sort_by_key(|(index, _)| *index);
            results.extend(chunk_results.into_iter().map(|(_, result)| result));
        }
        results
    }

    async fn subject_busy(&self, range: UtcRange, subject: Subject) -> Availability {
        if range.end <= range.start {
            return Availability::Unavailable;
        }
        let (source, person) = match subject {
            Subject::Person { source, person } => (source, person),
            Subject::Follow(id) => match self.person_calendars().and_then(|follows| {
                follows
                    .into_iter()
                    .find(|follow| follow.id == id)
                    .ok_or(StoreError::ReadOnly)
            }) {
                Ok(follow) => (follow.source, follow.person),
                Err(StoreError::ReadOnly) => return Availability::Denied,
                Err(_) => return Availability::Unavailable,
            },
        };
        match self.read_busy(&source, &person, range).await {
            Ok(intervals) => Availability::Known(clip(range, intervals)),
            Err(StoreError::ReadOnly) => Availability::Denied,
            Err(_) => Availability::Unavailable,
        }
    }

    async fn read_busy(
        &self,
        source: &OrgSource,
        person: &Person,
        range: UtcRange,
    ) -> Result<Vec<UtcRange>, StoreError> {
        if matches!(source, OrgSource::VietCalendar { .. }) {
            let result = self
                .server(source)?
                .availability(&AvailabilityInput {
                    user_ids: vec![person.opaque_id.clone()],
                    resource_ids: Vec::new(),
                    range: range.into(),
                    duration_minutes: 1,
                })
                .await
                .map_err(server_error)?;
            return result
                .into_iter()
                .find(|entry| entry.subject_id == person.opaque_id)
                .ok_or(StoreError::InvalidSource)?
                .intervals
                .into_iter()
                .map(UtcRange::try_from)
                .collect();
        }
        self.org_cloud(source)
            .await?
            .colleague_busy(&self.0.http, &person.email, range)
            .await
    }

    pub fn person_calendars(&self) -> Result<Vec<Follow>, StoreError> {
        let active = self
            .0
            .org_session
            .lock()
            .map_err(|_| StoreError::Storage)?
            .as_ref()
            .map(|(source, _)| source.clone());
        let db = self.db()?;
        let mut query = db.prepare("SELECT id,provider,account,server,viewer,remote,name,email,details,visible FROM org_follow ORDER BY rowid")?;
        let rows = query.query_map([], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, Option<String>>(2)?,
                row.get::<_, Option<String>>(3)?,
                row.get::<_, Option<String>>(4)?,
                row.get(5)?,
                row.get(6)?,
                row.get(7)?,
                row.get::<_, bool>(8)?,
                row.get(9)?,
            ))
        })?;
        let mut follows = Vec::new();
        for row in rows {
            let (id, provider, account, server, viewer, opaque_id, name, email, details, visible) =
                row?;
            let source = if let Some(account) = account {
                let id = account.parse()?;
                match Provider::parse(&provider)? {
                    Provider::Google => OrgSource::Google(id),
                    Provider::Microsoft => OrgSource::Microsoft(id),
                    _ => return Err(StoreError::Storage),
                }
            } else {
                let source = OrgSource::VietCalendar {
                    server: server.ok_or(StoreError::Storage)?,
                    user_id: viewer.ok_or(StoreError::Storage)?,
                };
                if Some(&source) != active.as_ref() {
                    continue;
                }
                source
            };
            follows.push(Follow {
                id: id.parse()?,
                source,
                person: Person {
                    opaque_id,
                    name,
                    email,
                },
                mode: if details {
                    FollowMode::Details
                } else {
                    FollowMode::BusyOnly
                },
                visible,
            });
        }
        Ok(follows)
    }

    pub fn set_person_calendar_visible(
        &self,
        id: CalendarId,
        visible: bool,
    ) -> Result<(), StoreError> {
        if !self
            .person_calendars()?
            .iter()
            .any(|follow| follow.id == id)
        {
            return Err(StoreError::ReadOnly);
        }
        self.db()?.execute(
            "UPDATE org_follow SET visible=?2 WHERE id=?1",
            params![id.to_string(), visible],
        )?;
        self.notify(StoreChange::Calendar(id));
        Ok(())
    }

    pub async fn person_calendar_occurrences(
        &self,
        id: CalendarId,
        range: UtcRange,
    ) -> Result<FollowOverlay, StoreError> {
        if range.start >= range.end {
            return Err(StoreError::InvalidSource);
        }
        let follow = self
            .person_calendars()?
            .into_iter()
            .find(|f| f.id == id)
            .ok_or(StoreError::ReadOnly)?;
        let overlay = self
            .resolve_overlay(&follow.source, &follow.person, id, range, false)
            .await?;
        // Recheck session/unlink and never return details fetched for a stale session.
        if !self.person_calendars()?.iter().any(|f| f.id == id) {
            return Ok(FollowOverlay::Denied);
        }
        let details = matches!(overlay, FollowOverlay::Details(_));
        self.db()?.execute(
            "UPDATE org_follow SET details=?2 WHERE id=?1",
            params![id.to_string(), details],
        )?;
        Ok(overlay)
    }

    async fn resolve_overlay(
        &self,
        source: &OrgSource,
        person: &Person,
        id: CalendarId,
        range: UtcRange,
        add: bool,
    ) -> Result<FollowOverlay, StoreError> {
        let details = match source {
            OrgSource::VietCalendar { .. } => {
                let client = self.server(source)?;
                let calendars = client.calendars().await.map_err(server_error)?;
                let ids: Vec<_> = calendars
                    .into_iter()
                    .filter(|calendar| {
                        calendar.owner_id == person.opaque_id
                            && calendar.resource_id.is_none()
                            && matches!(
                                calendar.effective_role,
                                Permission::Details | Permission::Edit | Permission::Manage
                            )
                    })
                    .map(|c| c.id)
                    .collect();
                if ids.is_empty() {
                    Err(StoreError::ReadOnly)
                } else {
                    client
                        .occurrences(&range.into(), &ids, None)
                        .await
                        .map_err(server_error)
                }
            }
            OrgSource::Google(_) | OrgSource::Microsoft(_) => {
                let cloud = self.org_cloud(source).await?;
                if matches!(source, OrgSource::Google(_))
                    && cloud
                        .google_calendar_role(&self.0.http, &person.opaque_id, add)
                        .await?
                        != Some(FollowMode::Details)
                {
                    Err(StoreError::ReadOnly)
                } else {
                    cloud
                        .colleague_details(&self.0.http, person, id, range)
                        .await
                }
            }
        };
        match details {
            Ok(mut events) => {
                for event in &mut events {
                    event.calendar_id = id.to_string();
                    event.reminders.clear();
                }
                Ok(FollowOverlay::Details(events))
            }
            Err(StoreError::ReadOnly) => match self.read_busy(source, person, range).await {
                Ok(intervals) => Ok(FollowOverlay::BusyOnly(clip(range, intervals))),
                Err(StoreError::ReadOnly) => Ok(FollowOverlay::Denied),
                Err(error) => Err(error),
            },
            Err(error) => Err(error),
        }
    }
}

fn clip(range: UtcRange, busy: Vec<UtcRange>) -> Vec<UtcRange> {
    let mut intervals: Vec<_> = busy
        .into_iter()
        .filter_map(|i| {
            let start = range.start.max(i.start);
            let end = range.end.min(i.end);
            (start < end).then_some(UtcRange { start, end })
        })
        .collect();
    intervals.sort_by_key(|interval| interval.start);
    let mut merged: Vec<UtcRange> = Vec::new();
    for interval in intervals {
        if let Some(last) = merged.last_mut()
            && interval.start <= last.end
        {
            last.end = last.end.max(interval.end);
        } else {
            merged.push(interval);
        }
    }
    merged
}

fn server_error(error: Error) -> StoreError {
    match error {
        Error::Transport(_) => StoreError::Offline,
        Error::Http { status, .. } => match status.as_u16() {
            401 => StoreError::ReauthRequired,
            403 | 404 => StoreError::ReadOnly,
            _ => StoreError::InvalidSource,
        },
        _ => StoreError::InvalidSource,
    }
}

#[cfg(test)]
mod tests;

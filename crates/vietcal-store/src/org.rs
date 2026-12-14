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

impl Store {
    pub fn set_org_session(&self, _session: Option<(OrgSource, vietcal_client::Client)>) {}

    pub async fn begin_org_consent(&self, _source: &OrgSource) -> Result<ConnectStep, StoreError> {
        Err(StoreError::InvalidSource)
    }

    pub async fn search_people(&self, _query: &str) -> Vec<PeopleGroup> {
        Vec::new()
    }

    pub async fn add_person_calendar(
        &self,
        _source: &OrgSource,
        _person: &Person,
    ) -> Result<Follow, StoreError> {
        Err(StoreError::ReadOnly)
    }

    pub async fn free_busy(&self, _range: UtcRange, subjects: &[Subject]) -> Vec<Availability> {
        vec![Availability::Unavailable; subjects.len()]
    }

    pub fn person_calendars(&self) -> Result<Vec<Follow>, StoreError> {
        Ok(Vec::new())
    }

    pub fn set_person_calendar_visible(
        &self,
        _id: CalendarId,
        _visible: bool,
    ) -> Result<(), StoreError> {
        Ok(())
    }

    pub async fn person_calendar_occurrences(
        &self,
        _id: CalendarId,
        _range: UtcRange,
    ) -> Result<FollowOverlay, StoreError> {
        Err(StoreError::ReadOnly)
    }
}

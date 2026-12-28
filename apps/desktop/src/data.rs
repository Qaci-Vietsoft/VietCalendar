//! Calendar data types, `CalendarSource` trait, in-memory fixture, and `vietcal-client` backend.

use crate::auth::format_client_error;
use crate::cache::{EventRevision, MutationKind, OfflineStore, QueuedMutation};
use crate::org::{
    AddPersonOutcome, OrgPerson, OrgProvider, OrgSearchGroup, OrgSearchStatus, OrgSource,
    SubjectAvailability,
};
use crate::people::{
    FollowedPerson, PersonAccess, PersonOverlay, compare_vietnamese_name, matches_vi,
    subtract_intervals,
};
use chrono::{DateTime, Datelike, Duration, Local, NaiveDate, NaiveDateTime, NaiveTime, TimeZone};
use std::collections::{HashMap, VecDeque};
use std::sync::mpsc;
use tokio::runtime::Handle;
use vietcal_client::{
    AllDay as ApiAllDay, Attendee, AvailabilityInput, BirthdayCalendar, Busy, CalendarSubscription,
    CalendarSubscriptionInput, Contact, ContactInput, Department, Event as ApiEvent, EventInput,
    EventKind as ApiEventKind, Grant, Group, ImportResult, Invitation, PendingInvitation, Range,
    Repeat, Resource, Response, Scope, SolarRule, Timed as ApiTimed, TimetableEntry,
    TimetableImportInput, TimetableImportResult, User, When as ApiWhen,
};
use vietcal_store::UndoPoint;

pub const BIRTHDAYS_CALENDAR_ID: &str = "birthdays";

pub fn birthdays_calendar() -> Calendar {
    Calendar {
        id: BIRTHDAYS_CALENDAR_ID.to_string(),
        name: "Sinh nhật".to_string(),
        color: "#db2777".to_string(),
        group: CalendarGroup::Mine,
        visible: true,
        effective_role: EffectiveRole::Details,
        owner_id: String::new(),
        resource_id: None,
    }
}

pub fn project_contact_birthdays(
    contacts: &[Contact],
    start: NaiveDate,
    end: NaiveDate,
) -> Vec<Occurrence> {
    let mut out = Vec::new();
    let mut day = start;
    while day <= end {
        if let (Ok(l), Ok(l_days)) = (
            vietcal_core::lunar::solar_to_lunar(day),
            vietcal_core::lunar::lunar_month_days(day),
        ) {
            for c in contacts {
                let (Some(b_month), Some(b_day)) = (c.birthday_month, c.birthday_day) else {
                    continue;
                };
                let b_month = b_month as i32;
                let b_day = b_day as i32;
                let b_cal = c.birthday_calendar.unwrap_or(BirthdayCalendar::Solar);
                let b_leap = c.birthday_leap_month.unwrap_or(false);
                let matched = match b_cal {
                    BirthdayCalendar::Lunar => {
                        let expected_day = b_day.min(l_days);
                        let leap_matches = if b_leap {
                            if vietcal_core::lunar::has_leap_month(l.year, b_month) {
                                l.leap
                            } else {
                                !l.leap
                            }
                        } else {
                            !l.leap
                        };
                        l.month == b_month && l.day == expected_day && leap_matches
                    }
                    BirthdayCalendar::Solar => {
                        let max_day = match b_month {
                            2 => {
                                let y = day.year();
                                if (y % 4 == 0 && y % 100 != 0) || y % 400 == 0 {
                                    29
                                } else {
                                    28
                                }
                            }
                            4 | 6 | 9 | 11 => 30,
                            _ => 31,
                        };
                        day.month() == b_month as u32 && day.day() == b_day.min(max_day) as u32
                    }
                };
                if !matched {
                    continue;
                }
                let mut notes = Vec::new();
                if let Some(y) = c.birthday_year.map(|y| y as i32) {
                    let age = match b_cal {
                        BirthdayCalendar::Lunar => l.year - y,
                        BirthdayCalendar::Solar => day.year() - y,
                    };
                    if age > 0 {
                        notes.push(format!("{age} tuổi"));
                    }
                }
                if b_cal == BirthdayCalendar::Lunar {
                    let leap_s = if b_leap { "N" } else { "" };
                    notes.push(format!("{b_day}/{b_month}{leap_s} âm lịch"));
                }
                let title = if notes.is_empty() {
                    format!("Sinh nhật {}", c.name)
                } else {
                    format!("Sinh nhật {} ({})", c.name, notes.join(" · "))
                };
                out.push(Occurrence {
                    event_id: format!("birthday:{}", c.id),
                    instance_key: day.to_string(),
                    calendar_id: BIRTHDAYS_CALENDAR_ID.to_string(),
                    title,
                    when: When::AllDay {
                        start_date: day,
                        end_date_exclusive: day + Duration::days(1),
                    },
                    kind: EventKind::Event,
                    busy: false,
                    is_invited: false,
                    answer: AttendeeAnswer::Yes,
                    location: None,
                });
            }
        }
        let Some(next) = day.succ_opt() else {
            break;
        };
        day = next;
    }
    out
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EffectiveRole {
    None,
    Busy,
    Details,
    Edit,
    Manage,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CalendarGroup {
    Mine,
    Other,
}

#[derive(Debug, Clone)]
pub struct Calendar {
    pub id: String,
    pub name: String,
    pub color: String,
    pub group: CalendarGroup,
    pub visible: bool,
    pub effective_role: EffectiveRole,
    pub owner_id: String,
    pub resource_id: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EventKind {
    Event,
    Focus,
    OutOfOffice,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AttendeeAnswer {
    Pending,
    Yes,
    No,
    Maybe,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum When {
    /// Inclusive `start_date`, exclusive `end_date_exclusive` (matching RFC 5545 / API contract).
    AllDay {
        start_date: NaiveDate,
        end_date_exclusive: NaiveDate,
    },
    Timed {
        start: NaiveDateTime,
        end: NaiveDateTime,
    },
}

#[derive(Debug, Clone)]
pub struct Occurrence {
    pub event_id: String,
    pub instance_key: String,
    pub calendar_id: String,
    pub title: String,
    pub when: When,
    pub kind: EventKind,
    pub busy: bool,
    pub answer: AttendeeAnswer,
    pub is_invited: bool,
    pub location: Option<String>,
}

impl Occurrence {
    pub fn is_all_day(&self) -> bool {
        matches!(self.when, When::AllDay { .. })
    }

    /// Returns true if this occurrence intersects `[range_start, range_end]` (inclusive dates).
    pub fn intersects_dates(&self, range_start: NaiveDate, range_end: NaiveDate) -> bool {
        match &self.when {
            When::AllDay {
                start_date,
                end_date_exclusive,
            } => *start_date <= range_end && *end_date_exclusive > range_start,
            When::Timed { start, end } => {
                let last = if end > start {
                    (*end - Duration::seconds(1)).date()
                } else {
                    start.date()
                };
                start.date() <= range_end && last >= range_start
            }
        }
    }

    pub fn intersects_day(&self, day: NaiveDate) -> bool {
        self.intersects_dates(day, day)
    }
}

#[derive(Debug, Clone)]
pub enum MutationOutcome {
    Created(Box<ApiEvent>),
    Updated {
        scope: Scope,
        /// Set when `previous` must be written back to one occurrence.
        instance_key: Option<String>,
        previous: Option<Box<ApiEvent>>,
        current: Box<ApiEvent>,
        restore: Option<UndoPoint>,
    },
    Deleted {
        scope: Scope,
        event_id: String,
        previous: Option<Box<ApiEvent>>,
        restore: Option<UndoPoint>,
    },
}

pub fn event_to_input(ev: &ApiEvent) -> EventInput {
    EventInput {
        calendar_id: ev.calendar_id.clone(),
        title: ev.title.clone(),
        when: ev.when.clone(),
        kind: ev.kind,
        busy: ev.busy,
        guests: ev.guests.clone(),
        resource_ids: ev.resource_ids.clone(),
        reminders: ev.reminders.clone(),
        repeat: ev.repeat.clone(),
        description: ev.description.clone(),
        location: ev.location.clone(),
        meeting_url: ev.meeting_url.clone(),
    }
}

pub fn occurrence_to_fallback_event(occ: &Occurrence) -> ApiEvent {
    let when = match &occ.when {
        When::AllDay {
            start_date,
            end_date_exclusive,
        } => ApiWhen::AllDay(ApiAllDay {
            start_date: start_date.format("%Y-%m-%d").to_string(),
            end_date: end_date_exclusive.format("%Y-%m-%d").to_string(),
            timezone: "Asia/Ho_Chi_Minh".to_string(),
        }),
        When::Timed { start, end } => ApiWhen::Timed(ApiTimed {
            start: format_local_rfc3339(*start),
            end: format_local_rfc3339(*end),
            timezone: "Asia/Ho_Chi_Minh".to_string(),
        }),
    };
    ApiEvent {
        id: occ.event_id.clone(),
        calendar_id: occ.calendar_id.clone(),
        title: occ.title.clone(),
        when,
        kind: match occ.kind {
            EventKind::Event => ApiEventKind::Event,
            EventKind::Focus => ApiEventKind::Focus,
            EventKind::OutOfOffice => ApiEventKind::OutOfOffice,
        },
        busy: occ.busy,
        guests: Vec::new(),
        resource_ids: Vec::new(),
        reminders: Vec::new(),
        repeat: None,
        description: None,
        location: occ.location.clone(),
        meeting_url: None,
    }
}

pub fn format_local_rfc3339(dt: NaiveDateTime) -> String {
    match Local.from_local_datetime(&dt).earliest() {
        Some(ldt) => ldt.to_rfc3339(),
        None => format!("{}+07:00", dt.format("%Y-%m-%dT%H:%M:%S")),
    }
}

/// Abstract source of calendars, occurrences, and event mutations.
pub trait CalendarSource {
    fn list_calendars(&self) -> Vec<Calendar>;
    /// Calendars grouped by account (device-first workspace); empty for server-only sources.
    fn account_groups(&self) -> Vec<crate::local::AccountGroup> {
        Vec::new()
    }
    fn list_occurrences(&self, start: NaiveDate, end: NaiveDate) -> Vec<Occurrence>;

    /// Invitations, sharing, people search, rooms and booking need an F-Eco server account.
    fn collaboration_enabled(&self) -> bool {
        true
    }

    // Optional F-Eco server workspace layered on the device workspace
    fn attach_feco(&mut self, _source: Box<dyn CalendarSource>) {}
    fn detach_feco(&mut self) {}

    // Two-way sync state (events waiting to be sent to their provider)
    fn unsynced_count(&self, _calendar_id: &str) -> usize {
        0
    }
    fn sync_failure(&self) -> Option<String> {
        None
    }
    /// A change its provider refused, for the user to retry or discard.
    fn rejected_change(&self) -> Option<String> {
        None
    }
    fn discard_rejected_change(&mut self) {}
    fn retry_sync(&mut self) {}
    fn set_calendar_visible(&mut self, _calendar_id: &str, _visible: bool) {}
    fn set_calendar_color(&mut self, _calendar_id: &str, _hex: &str) {}
    fn last_used_calendar(&self) -> Option<String> {
        None
    }
    fn set_last_used_calendar(&mut self, _calendar_id: &str) {}
    /// Account whose calendar checklist should open after a connect step, if any.
    fn take_pending_choice(&mut self) -> Option<String> {
        None
    }

    // Linked accounts (device-first workspace)
    fn connect_account(&mut self, _request: crate::local::AccountRequest) {}
    fn take_connect_result(&mut self) -> Option<Result<(), String>> {
        None
    }
    fn refresh_account(&mut self, _account: vietcal_store::AccountId) {}
    fn remove_account(&mut self, _account: vietcal_store::AccountId) {}
    fn select_account_calendars(
        &mut self,
        _account: vietcal_store::AccountId,
        _selected: Vec<String>,
    ) {
    }
    fn take_remove_result(&mut self) -> Option<Result<(), String>> {
        None
    }

    fn ensure_range(&mut self, _start: NaiveDate, _end: NaiveDate, _ctx: &egui::Context) {}
    /// Drain any background fetch updates; returns `true` when the calendar list changed.
    fn poll(&mut self) -> bool {
        false
    }
    fn is_loading(&self) -> bool {
        false
    }
    fn error(&self) -> Option<&str> {
        None
    }
    fn refresh(&mut self, _ctx: &egui::Context) {}

    fn get_cached_event(&self, _event_id: &str) -> Option<ApiEvent> {
        None
    }
    fn fetch_event(&mut self, _event_id: &str, _instance_key: Option<&str>, _ctx: &egui::Context) {}
    /// The next event read by `fetch_event`, with the instance key that was asked for.
    fn take_fetched_event(&mut self) -> Option<(ApiEvent, Option<String>)> {
        None
    }
    fn create_event(&mut self, _input: EventInput, _ctx: &egui::Context) {}
    fn update_event(
        &mut self,
        _event_id: &str,
        _scope: Scope,
        _instance_key: Option<&str>,
        _input: EventInput,
        _previous: Option<ApiEvent>,
        _ctx: &egui::Context,
    ) {
    }
    fn delete_event(
        &mut self,
        _event_id: &str,
        _scope: Scope,
        _instance_key: Option<&str>,
        _previous: Option<ApiEvent>,
        _ctx: &egui::Context,
    ) {
    }
    /// Undo by the stored revision, for sources that keep one.
    fn undo_restore(&mut self, _point: &UndoPoint) {}
    fn take_mutation(&mut self) -> Option<MutationOutcome> {
        None
    }

    // D3: Directory, contacts & resources
    fn directory_people(&self) -> &[User] {
        &[]
    }
    fn directory_groups(&self) -> &[Group] {
        &[]
    }
    fn directory_departments(&self) -> &[Department] {
        &[]
    }
    fn contacts(&self) -> &[Contact] {
        &[]
    }
    fn create_contact(&mut self, _input: ContactInput, _ctx: &egui::Context) {}
    fn update_contact(&mut self, _id: &str, _input: ContactInput, _ctx: &egui::Context) {}
    fn delete_contact(&mut self, _id: &str, _ctx: &egui::Context) {}
    fn take_contact_feedback(&mut self) -> Option<Result<String, String>> {
        None
    }
    fn resources(&self) -> &[Resource] {
        &[]
    }
    fn search_people(&mut self, _query: &str, _ctx: &egui::Context) {}
    fn searched_people(&self) -> Option<&[User]> {
        None
    }

    // Organization multi-source people search, consent, availability & calendar ACLs
    fn org_search_people(&mut self, query: &str, ctx: &egui::Context) {
        if crate::org::SERVER_DIRECTORY_ENABLED {
            self.search_people(query, ctx);
        }
    }
    fn org_search_groups(&self, query: &str) -> Vec<OrgSearchGroup> {
        if !crate::org::SERVER_DIRECTORY_ENABLED || !self.collaboration_enabled() {
            return Vec::new();
        }
        let q = query.trim();
        let raw = self
            .searched_people()
            .unwrap_or_else(|| self.directory_people());
        let depts = self.directory_departments();
        let mut matched: Vec<&User> = raw
            .iter()
            .filter(|u| q.is_empty() || matches_vi(q, &[&u.name, &u.email]))
            .collect();
        matched.sort_by(|a, b| {
            compare_vietnamese_name(&a.name, &b.name).then_with(|| a.id.cmp(&b.id))
        });
        let people = matched
            .into_iter()
            .map(|u| {
                let department = u
                    .department_id
                    .as_deref()
                    .and_then(|did| depts.iter().find(|d| d.id == did).map(|d| d.name.clone()));
                OrgPerson {
                    opaque_id: u.id.clone(),
                    name: u.name.clone(),
                    email: u.email.clone(),
                    department,
                }
            })
            .collect();
        vec![OrgSearchGroup {
            source: OrgSource::vietcalendar("server"),
            label: OrgProvider::VietCalendar.display_label().to_string(),
            status: if self.is_offline() {
                OrgSearchStatus::Offline
            } else {
                OrgSearchStatus::Ready
            },
            people,
        }]
    }
    fn org_add_person(
        &mut self,
        _source: &OrgSource,
        _person: &OrgPerson,
        _ctx: &egui::Context,
    ) -> Option<AddPersonOutcome> {
        None
    }
    fn take_org_add_result(&mut self) -> Option<AddPersonOutcome> {
        None
    }
    fn set_org_session(
        &mut self,
        _server: &str,
        _user_id: &str,
        _client: Option<vietcal_client::Client>,
    ) {
    }
    fn org_follows(&self) -> Option<Vec<FollowedPerson>> {
        None
    }
    fn set_org_follow_visible(&mut self, _follow_id: &str, _visible: bool) {}
    fn org_request_consent(&mut self, _source: &OrgSource, _ctx: &egui::Context) {}
    fn org_free_busy(
        &mut self,
        _start: NaiveDateTime,
        _end: NaiveDateTime,
        _subjects: &[String],
        _ctx: &egui::Context,
    ) {
    }
    fn org_take_free_busy(&mut self) -> Option<HashMap<String, SubjectAvailability>> {
        None
    }
    fn fetch_calendar_grants(&mut self, _calendar_id: &str, _ctx: &egui::Context) {}
    fn get_calendar_grants(&self, _calendar_id: &str) -> Option<Result<&[Grant], &str>> {
        None
    }
    fn update_calendar_grants(
        &mut self,
        _calendar_id: &str,
        _grants: Vec<Grant>,
        _ctx: &egui::Context,
    ) {
    }
    fn take_grants_feedback(&mut self) -> Option<Result<String, String>> {
        None
    }

    // D3: Invitations & RSVP
    fn provider_meeting(
        &self,
        _event_id: &str,
        _key: &str,
    ) -> Option<vietcal_store::MeetingDetails> {
        None
    }
    fn respond_provider_rsvp(&mut self, _event_id: &str, _key: &str, _response: Response) -> bool {
        false
    }
    fn fetch_attendees(&mut self, _event_id: &str, _ctx: &egui::Context) {}
    fn get_attendees(&self, _event_id: &str) -> Option<&[Attendee]> {
        None
    }
    fn fetch_rsvp(&mut self, _event_id: &str, _ctx: &egui::Context) {}
    fn get_rsvp(&self, _event_id: &str) -> Option<&Invitation> {
        None
    }
    fn respond_rsvp(&mut self, _event_id: &str, _response: Response, _ctx: &egui::Context) {}
    fn propose_time(&mut self, _event_id: &str, _proposal: ApiTimed, _ctx: &egui::Context) {}
    fn take_rsvp_feedback(&mut self) -> Option<Result<String, String>> {
        None
    }
    fn list_invitations(&self) -> Vec<Occurrence> {
        Vec::new()
    }
    fn fetch_pending_invitations(&mut self, _ctx: &egui::Context) {}
    fn list_pending_invitations(&self) -> &[PendingInvitation] {
        &[]
    }
    fn approve_pending_invitation(
        &mut self,
        _event_id: &str,
        _trust_sender: bool,
        _ctx: &egui::Context,
    ) {
    }
    fn reject_pending_invitation(&mut self, _event_id: &str, _ctx: &egui::Context) {}

    // D3: Tìm người overlays
    fn fetch_overlays(
        &mut self,
        _people: &[FollowedPerson],
        _start: NaiveDate,
        _end: NaiveDate,
        _with_busy: bool,
        _ctx: &egui::Context,
    ) {
    }
    fn get_overlays(&self) -> &[PersonOverlay] {
        &[]
    }

    // D3: Room availability & slot suggestions
    fn check_availability(
        &mut self,
        _input: AvailabilityInput,
        _tag: String,
        _ctx: &egui::Context,
    ) {
    }
    fn take_availability(&mut self, _tag: &str) -> Option<Result<Vec<Busy>, String>> {
        None
    }
    fn fetch_suggestions(&mut self, _input: AvailabilityInput, _ctx: &egui::Context) {}
    fn take_suggestions(&mut self) -> Option<Result<Vec<Range>, String>> {
        None
    }

    // D3: .ics import / export
    fn export_ics(&mut self, _calendar_id: &str, _ctx: &egui::Context) {}
    fn take_ics_export(&mut self) -> Option<Result<(String, String), String>> {
        None
    }
    fn import_ics(&mut self, _calendar_id: &str, _source: String, _ctx: &egui::Context) {}
    fn take_ics_import(&mut self) -> Option<Result<ImportResult, String>> {
        None
    }

    // Read-only iCalendar feed subscriptions & academic timetable import
    fn subscriptions(&self) -> &[CalendarSubscription] {
        &[]
    }
    fn create_subscription(&mut self, _input: CalendarSubscriptionInput, _ctx: &egui::Context) {}
    fn refresh_subscription(&mut self, _id: &str, _ctx: &egui::Context) {}
    fn delete_subscription(&mut self, _id: &str, _ctx: &egui::Context) {}
    fn take_subscription_feedback(&mut self) -> Option<Result<String, String>> {
        None
    }
    fn import_timetable(
        &mut self,
        _calendar_id: &str,
        _input: TimetableImportInput,
        _ctx: &egui::Context,
    ) {
    }
    fn take_timetable_import(&mut self) -> Option<Result<TimetableImportResult, String>> {
        None
    }

    // D3: Local alarm scheduler access
    fn all_occurrences(&self) -> &[Occurrence] {
        &[]
    }
    fn events_cache(&self) -> &HashMap<String, ApiEvent> {
        static EMPTY: std::sync::OnceLock<HashMap<String, ApiEvent>> = std::sync::OnceLock::new();
        EMPTY.get_or_init(HashMap::new)
    }

    // D4: Offline cache, FIFO mutation queue, 409 conflict & version history
    fn is_offline(&self) -> bool {
        false
    }
    fn set_offline_simulated(&mut self, _offline: bool) {}
    fn pending_mutations_count(&self) -> usize {
        0
    }
    fn sync_pending(&mut self, _ctx: &egui::Context) {}
    fn active_conflict(&self) -> Option<&QueuedMutation> {
        None
    }
    fn resolve_conflict(&mut self, _keep_local: bool, _ctx: &egui::Context) {}
    fn list_event_history(&self, _event_id: &str) -> Vec<EventRevision> {
        Vec::new()
    }
    fn restore_event_revision(&mut self, _rev: &EventRevision, _ctx: &egui::Context) {}
}

pub struct DirectorySnapshot {
    pub people: Vec<User>,
    pub groups: Vec<Group>,
    pub departments: Vec<Department>,
    pub contacts: Vec<Contact>,
    pub resources: Vec<Resource>,
}

#[derive(Debug, Clone)]
pub enum ReplayFailure {
    Conflict(String),
    Transport(String),
    Other(String),
}

enum ClientMsg {
    Calendars(Result<(Vec<Calendar>, Vec<vietcal_client::Calendar>), String>),
    Occurrences {
        range: (NaiveDate, NaiveDate),
        result: Result<(Vec<Occurrence>, Vec<vietcal_client::Occurrence>), String>,
    },
    /// A transport failure names the event, so the cached copy can answer instead.
    FetchedEvent(
        Box<Result<ApiEvent, (Option<String>, String)>>,
        Option<String>,
    ),
    Mutated(Box<Result<MutationOutcome, String>>),
    MutationTransportFailed {
        kind: MutationKind,
        event_id: Option<String>,
        scope: Option<Scope>,
        instance_key: Option<String>,
        payload_json: String,
    },
    ReplayedMutation {
        seq: i64,
        result: Result<(), ReplayFailure>,
    },
    Directory(Box<Result<DirectorySnapshot, String>>),
    SearchedPeople(Result<Vec<User>, String>),
    Attendees {
        event_id: String,
        result: Result<Vec<Attendee>, String>,
    },
    Rsvp {
        event_id: String,
        result: Box<Result<Invitation, String>>,
    },
    RsvpFeedback(Result<String, String>),
    PendingInvitations(Result<Vec<PendingInvitation>, String>),
    PendingDecision {
        event_id: String,
        approved: bool,
        result: Result<String, String>,
    },
    Overlays(Vec<PersonOverlay>),
    Availability {
        tag: String,
        result: Result<Vec<Busy>, String>,
    },
    Suggestions(Result<Vec<Range>, String>),
    IcsExport(Result<(String, String), String>),
    IcsImport(Result<ImportResult, String>),
    ContactSaved(Result<Contact, String>),
    ContactDeleted {
        id: String,
        result: Result<(), String>,
    },
    Subscriptions(Result<Vec<CalendarSubscription>, String>),
    SubscriptionMutated(Result<String, String>),
    TimetableImport(Result<TimetableImportResult, String>),
    CalendarGrants {
        calendar_id: String,
        result: Result<Vec<Grant>, String>,
    },
    CalendarGrantsSaved {
        calendar_id: String,
        grants: Vec<Grant>,
        result: Result<(), String>,
    },
}

/// Live `vietcal-client` backed `CalendarSource`.
pub struct VietCalClientSource {
    client: vietcal_client::Client,
    current_user_id: String,
    rt: Handle,
    calendars: Vec<Calendar>,
    occurrences: Vec<Occurrence>,
    events_cache: HashMap<String, ApiEvent>,
    fetched_events: VecDeque<(ApiEvent, Option<String>)>,
    mutations: VecDeque<MutationOutcome>,
    loaded_range: Option<(NaiveDate, NaiveDate)>,
    in_flight_range: Option<(NaiveDate, NaiveDate)>,
    loading_calendars: bool,
    loading_occurrences: bool,
    mutating: bool,
    error: Option<String>,
    tx: mpsc::Sender<ClientMsg>,
    rx: mpsc::Receiver<ClientMsg>,
    // D3 caches & channels
    people: Vec<User>,
    groups: Vec<Group>,
    departments: Vec<Department>,
    contacts: Vec<Contact>,
    resources: Vec<Resource>,
    searched_people: Option<Vec<User>>,
    attendees_cache: HashMap<String, Vec<Attendee>>,
    rsvp_cache: HashMap<String, Invitation>,
    rsvp_feedback: VecDeque<Result<String, String>>,
    pending_invitations: Vec<PendingInvitation>,
    overlays: Vec<PersonOverlay>,
    availability_results: HashMap<String, Result<Vec<Busy>, String>>,
    suggestions_result: Option<Result<Vec<Range>, String>>,
    ics_export_result: Option<Result<(String, String), String>>,
    ics_import_result: Option<Result<ImportResult, String>>,
    contact_feedback: VecDeque<Result<String, String>>,
    subscriptions: Vec<CalendarSubscription>,
    subscription_feedback: Option<Result<String, String>>,
    timetable_import_result: Option<Result<TimetableImportResult, String>>,
    grants_cache: HashMap<String, Result<Vec<Grant>, String>>,
    grants_feedback: Option<Result<String, String>>,
    // D4 offline SQLite cache, mutation queue & conflict
    store: Option<OfflineStore>,
    is_offline: bool,
    simulated_offline: bool,
    replaying_seq: Option<i64>,
    active_conflict: Option<QueuedMutation>,
    /// Events opened offline without ever having been read: what the grid knew of them.
    partial: HashMap<String, EventInput>,
}

impl VietCalClientSource {
    pub fn new(
        client: vietcal_client::Client,
        current_user_id: String,
        rt: Handle,
        ctx: &egui::Context,
    ) -> Self {
        Self::new_with_cache_dir(client, current_user_id, rt, ctx, None)
    }

    pub fn new_with_cache_dir(
        client: vietcal_client::Client,
        current_user_id: String,
        rt: Handle,
        ctx: &egui::Context,
        cache_base_dir: Option<&std::path::Path>,
    ) -> Self {
        let (tx, rx) = mpsc::channel();
        let store = OfflineStore::open_for_subject(cache_base_dir, &current_user_id).ok();
        let cached_cals = store
            .as_ref()
            .map(|s| {
                s.load_calendars()
                    .into_iter()
                    .map(|c| map_calendar(c, &current_user_id))
                    .collect()
            })
            .unwrap_or_default();
        let cached_occs = store
            .as_ref()
            .map(|s| {
                s.load_occurrences()
                    .into_iter()
                    .filter_map(map_occurrence)
                    .collect()
            })
            .unwrap_or_default();
        let mut src = Self {
            client,
            current_user_id,
            rt,
            calendars: cached_cals,
            occurrences: cached_occs,
            events_cache: HashMap::new(),
            fetched_events: VecDeque::new(),
            mutations: VecDeque::new(),
            loaded_range: None,
            in_flight_range: None,
            loading_calendars: false,
            loading_occurrences: false,
            mutating: false,
            error: None,
            tx,
            rx,
            people: Vec::new(),
            groups: Vec::new(),
            departments: Vec::new(),
            contacts: Vec::new(),
            resources: Vec::new(),
            searched_people: None,
            attendees_cache: HashMap::new(),
            rsvp_cache: HashMap::new(),
            rsvp_feedback: VecDeque::new(),
            pending_invitations: Vec::new(),
            overlays: Vec::new(),
            availability_results: HashMap::new(),
            suggestions_result: None,
            ics_export_result: None,
            ics_import_result: None,
            contact_feedback: VecDeque::new(),
            subscriptions: Vec::new(),
            subscription_feedback: None,
            timetable_import_result: None,
            grants_cache: HashMap::new(),
            grants_feedback: None,
            store,
            is_offline: false,
            simulated_offline: false,
            replaying_seq: None,
            active_conflict: None,
            partial: HashMap::new(),
        };
        src.fetch_calendars(ctx);
        src.fetch_directory(ctx);
        src.fetch_subscriptions(ctx);
        src
    }

    fn fetch_directory(&mut self, ctx: &egui::Context) {
        let client = self.client.clone();
        let tx = self.tx.clone();
        let ctx = ctx.clone();
        self.rt.spawn(async move {
            let (people, groups, departments, contacts, resources) = tokio::join!(
                client.people(None),
                client.groups(None),
                client.departments(None),
                client.contacts(None),
                client.resources(),
            );
            let res = Ok(DirectorySnapshot {
                people: people.unwrap_or_default(),
                groups: groups.unwrap_or_default(),
                departments: departments.unwrap_or_default(),
                contacts: contacts.unwrap_or_default(),
                resources: resources.unwrap_or_default(),
            });
            let _ = tx.send(ClientMsg::Directory(Box::new(res)));
            ctx.request_repaint();
        });
    }

    fn fetch_subscriptions(&mut self, ctx: &egui::Context) {
        let client = self.client.clone();
        let tx = self.tx.clone();
        let ctx = ctx.clone();
        self.rt.spawn(async move {
            let res = client.subscriptions().await.map_err(format_client_error);
            let _ = tx.send(ClientMsg::Subscriptions(res));
            ctx.request_repaint();
        });
    }

    fn fetch_calendars(&mut self, ctx: &egui::Context) {
        if self.simulated_offline {
            self.is_offline = true;
            return;
        }
        self.loading_calendars = true;
        self.error = None;
        let client = self.client.clone();
        let user_id = self.current_user_id.clone();
        let tx = self.tx.clone();
        let ctx = ctx.clone();
        self.fetch_pending_invitations(&ctx);
        self.rt.spawn(async move {
            let res = client
                .calendars()
                .await
                .map(|raw| {
                    let mapped = raw
                        .iter()
                        .cloned()
                        .map(|c| map_calendar(c, &user_id))
                        .collect();
                    (mapped, raw)
                })
                .map_err(format_client_error);
            let _ = tx.send(ClientMsg::Calendars(res));
            ctx.request_repaint();
        });
    }

    fn fetch_occurrences(&mut self, start: NaiveDate, end: NaiveDate, ctx: &egui::Context) {
        if self.calendars.is_empty() || self.simulated_offline {
            return;
        }
        self.loading_occurrences = true;
        self.in_flight_range = Some((start, end));
        self.error = None;

        let client = self.client.clone();
        let mut cal_ids: Vec<String> = self.calendars.iter().map(|c| c.id.clone()).collect();
        cal_ids.push(BIRTHDAYS_CALENDAR_ID.to_string());
        let range = vietcal_client::Range {
            start: format!("{start}T00:00:00+07:00"),
            end: format!("{}T00:00:00+07:00", end + Duration::days(1)),
        };
        let tx = self.tx.clone();
        let ctx = ctx.clone();
        self.rt.spawn(async move {
            let res = client
                .occurrences(&range, &cal_ids, None)
                .await
                .map(|raw| {
                    let mapped = raw.iter().cloned().filter_map(map_occurrence).collect();
                    (mapped, raw)
                })
                .map_err(format_client_error);
            let _ = tx.send(ClientMsg::Occurrences {
                range: (start, end),
                result: res,
            });
            ctx.request_repaint();
        });
    }

    fn apply_local_create(&mut self, input: &EventInput) -> ApiEvent {
        let local_id = format!(
            "offline-{}-{}",
            self.occurrences.len() + 1,
            input.title.len()
        );
        let ev = ApiEvent {
            id: local_id.clone(),
            calendar_id: input.calendar_id.clone(),
            title: input.title.clone(),
            when: input.when.clone(),
            kind: input.kind,
            busy: input.busy,
            guests: input.guests.clone(),
            resource_ids: input.resource_ids.clone(),
            reminders: input.reminders.clone(),
            repeat: input.repeat.clone(),
            description: input.description.clone(),
            location: input.location.clone(),
            meeting_url: input.meeting_url.clone(),
        };
        self.events_cache.insert(local_id.clone(), ev.clone());
        if let Some(occ) = event_to_occurrence(&ev, &format!("{local_id}:offline")) {
            self.occurrences.push(occ);
        }
        if let Some(store) = &self.store {
            let _ = store.save_event(&ev);
            let _ = store.record_history(&ev.id, &now_label(), "Tạo ngoại tuyến", &ev);
        }
        ev
    }

    /// Show an offline edit. Each occurrence keeps its own date: a changed time moves the
    /// affected ones by the same difference as the occurrence that was edited.
    fn apply_local_update(
        &mut self,
        event_id: &str,
        scope: Scope,
        instance_key: Option<&str>,
        input: &EventInput,
    ) -> ApiEvent {
        let updated = ApiEvent {
            id: event_id.to_string(),
            calendar_id: input.calendar_id.clone(),
            title: input.title.clone(),
            when: input.when.clone(),
            kind: input.kind,
            busy: input.busy,
            guests: input.guests.clone(),
            resource_ids: input.resource_ids.clone(),
            reminders: input.reminders.clone(),
            repeat: input.repeat.clone(),
            description: input.description.clone(),
            location: input.location.clone(),
            meeting_url: input.meeting_url.clone(),
        };
        self.events_cache
            .insert(event_id.to_string(), updated.clone());
        let new = event_to_occurrence(&updated, "").map(|o| o.when);
        let old = self
            .occurrences
            .iter()
            .find(|o| o.event_id == event_id && instance_key == Some(o.instance_key.as_str()))
            .map(|o| o.when.clone());
        for occ in &mut self.occurrences {
            let affected = occ.event_id == event_id
                && instance_key.is_none_or(|key| match scope {
                    Scope::This => occ.instance_key == key,
                    Scope::Following => occ.instance_key.as_str() >= key,
                    Scope::All => true,
                });
            if !affected {
                continue;
            }
            occ.title = updated.title.clone();
            occ.calendar_id = updated.calendar_id.clone();
            occ.location = updated.location.clone();
            let Some(new) = &new else { continue };
            match &old {
                Some(old) if old == new => {}
                Some(old) => occ.when = moved_like(&occ.when, old, new),
                None => occ.when = new.clone(),
            }
        }
        if let Some(store) = &self.store {
            let _ = store.save_event(&updated);
            let _ = store.record_history(event_id, &now_label(), "Cập nhật ngoại tuyến", &updated);
        }
        updated
    }

    /// Whether a queued change to this series will give its occurrences new keys on the
    /// server, so that another queued change could no longer find them.
    fn held_by_queue(&self, event_id: &str) -> bool {
        self.store.as_ref().is_some_and(|store| {
            store.list_pending_mutations().iter().any(|m| {
                m.kind == MutationKind::Update
                    && m.event_id.as_deref() == Some(event_id)
                    && m.scope != Some(Scope::This)
                    && serde_json::from_str::<EventInput>(&m.payload_json)
                        .is_ok_and(|input| input.repeat.is_some())
            })
        })
    }

    /// The occurrence at `key` as last seen, for reading without a connection.
    fn cached_view(&self, event_id: &str, key: Option<&str>) -> Option<ApiEvent> {
        let cached = self.events_cache.get(event_id).cloned().or_else(|| {
            self.store
                .as_ref()
                .and_then(|store| store.load_event(event_id))
        });
        let mut event = cached?;
        if event.repeat.is_none() {
            return Some(event);
        }
        let occ = self
            .occurrences
            .iter()
            .find(|o| o.event_id == event_id && key == Some(o.instance_key.as_str()))?;
        let timezone = match &event.when {
            ApiWhen::Timed(t) => t.timezone.clone(),
            ApiWhen::AllDay(a) => a.timezone.clone(),
        };
        event.when = match occ.when {
            When::Timed { start, end } => ApiWhen::Timed(ApiTimed {
                start: format_local_rfc3339(start),
                end: format_local_rfc3339(end),
                timezone,
            }),
            When::AllDay {
                start_date,
                end_date_exclusive,
            } => ApiWhen::AllDay(ApiAllDay {
                start_date: start_date.to_string(),
                end_date: end_date_exclusive.to_string(),
                timezone,
            }),
        };
        event.title = occ.title.clone();
        event.location = occ.location.clone();
        event.calendar_id = occ.calendar_id.clone();
        Some(event)
    }

    /// Queue an edit of an event that was never read. Only what changed will be applied,
    /// and nothing partial is cached as if it were the event.
    fn queue_partial(
        &mut self,
        event_id: &str,
        key: Option<&str>,
        input: &EventInput,
        shown: &EventInput,
    ) {
        let Ok(mut payload) = serde_json::to_value(input) else {
            return;
        };
        payload[PARTIAL] = serde_json::json!(shown);
        if let Some(store) = &self.store {
            let _ = store.enqueue_update(event_id, Scope::This, key, &payload, &now_label());
        }
        for occ in &mut self.occurrences {
            if occ.event_id == event_id && key == Some(&occ.instance_key) {
                occ.title = input.title.clone();
                occ.location = input.location.clone();
                let ev = ApiEvent {
                    when: input.when.clone(),
                    ..occurrence_to_fallback_event(occ)
                };
                if let Some(new) = event_to_occurrence(&ev, &occ.instance_key) {
                    occ.when = new.when;
                }
            }
        }
    }

    /// Answer a read without a connection.
    fn read_offline(&mut self, event_id: &str, key: Option<String>) {
        let event = self.cached_view(event_id, key.as_deref()).or_else(|| {
            let occ = self
                .occurrences
                .iter()
                .find(|o| o.event_id == event_id && key.as_deref() == Some(&o.instance_key))?;
            let event = occurrence_to_fallback_event(occ);
            self.partial
                .insert(event_id.to_string(), event_to_input(&event));
            Some(event)
        });
        if let Some(event) = event {
            self.fetched_events.push_back((event, key));
        }
    }

    fn spawn_replay(&mut self, item: QueuedMutation, ctx: &egui::Context) {
        self.replaying_seq = Some(item.seq);
        let client = self.client.clone();
        let tx = self.tx.clone();
        let ctx = ctx.clone();
        self.rt.spawn(async move {
            let res: Result<(), vietcal_client::Error> = match item.kind {
                MutationKind::Create => {
                    match serde_json::from_str::<EventInput>(&item.payload_json) {
                        Ok(input) => client.create_event(&input).await.map(|_| ()),
                        Err(_) => Ok(()),
                    }
                }
                MutationKind::Update => {
                    match (
                        item.event_id.as_deref(),
                        serde_json::from_str::<EventInput>(&item.payload_json),
                    ) {
                        (Some(id), Ok(input)) => send_update(
                            &client,
                            id,
                            item.scope.unwrap_or(Scope::All),
                            item.instance_key.as_deref(),
                            input,
                            partial_of(&item.payload_json),
                        )
                        .await
                        .map(|_| ()),
                        _ => Ok(()),
                    }
                }
                MutationKind::Delete => match item.event_id.as_deref() {
                    Some(id) => {
                        let scope = item.scope.unwrap_or(Scope::All);
                        client
                            .delete_event(
                                id,
                                scope,
                                item.instance_key.as_deref().filter(|_| scope != Scope::All),
                            )
                            .await
                    }
                    None => Ok(()),
                },
            };
            let mapped = res.map_err(|err| match &err {
                vietcal_client::Error::Http { status, .. } if status.as_u16() == 409 => {
                    ReplayFailure::Conflict(
                        "Sự kiện đã bị thay đổi trên máy chủ trong lúc bạn ngoại tuyến (HTTP 409)."
                            .to_string(),
                    )
                }
                vietcal_client::Error::Transport(_) => {
                    ReplayFailure::Transport(format_client_error(err))
                }
                _ => ReplayFailure::Other(format_client_error(err)),
            });
            let _ = tx.send(ClientMsg::ReplayedMutation {
                seq: item.seq,
                result: mapped,
            });
            ctx.request_repaint();
        });
    }
}

impl CalendarSource for VietCalClientSource {
    fn list_calendars(&self) -> Vec<Calendar> {
        self.calendars.clone()
    }

    fn list_occurrences(&self, start: NaiveDate, end: NaiveDate) -> Vec<Occurrence> {
        self.occurrences
            .iter()
            .filter(|o| o.intersects_dates(start, end))
            .cloned()
            .collect()
    }

    fn ensure_range(&mut self, start: NaiveDate, end: NaiveDate, ctx: &egui::Context) {
        if self.loading_calendars || self.calendars.is_empty() {
            return;
        }
        let already_covered = self
            .loaded_range
            .is_some_and(|(ls, le)| ls <= start && le >= end);
        let already_in_flight = self
            .in_flight_range
            .is_some_and(|(fs, fe)| fs <= start && fe >= end);
        if !already_covered && !already_in_flight && self.error.is_none() {
            self.fetch_occurrences(start, end, ctx);
        }
    }

    fn poll(&mut self) -> bool {
        let mut calendars_changed = false;
        while let Ok(msg) = self.rx.try_recv() {
            match msg {
                ClientMsg::Calendars(Ok((cals, raw))) => {
                    self.loading_calendars = false;
                    self.is_offline = false;
                    self.calendars = cals;
                    self.loaded_range = None;
                    self.error = None;
                    if let Some(store) = &mut self.store {
                        let _ = store.save_calendars(&raw);
                    }
                    calendars_changed = true;
                }
                ClientMsg::Calendars(Err(err)) => {
                    self.loading_calendars = false;
                    self.is_offline = true;
                    self.error = Some(err);
                }
                ClientMsg::Occurrences { range, result } => {
                    self.loading_occurrences = false;
                    if self.in_flight_range == Some(range) {
                        self.in_flight_range = None;
                    }
                    match result {
                        Ok((occs, raw)) => {
                            self.is_offline = false;
                            self.occurrences = occs;
                            self.loaded_range = Some(range);
                            self.error = None;
                            if let Some(store) = &mut self.store {
                                let _ = store.replace_occurrences(&raw);
                            }
                        }
                        Err(err) => {
                            self.is_offline = true;
                            self.error = Some(err);
                        }
                    }
                }
                ClientMsg::FetchedEvent(res, key) => match *res {
                    Ok(ev) => {
                        self.partial.remove(&ev.id);
                        self.events_cache.insert(ev.id.clone(), ev.clone());
                        if let Some(store) = &self.store {
                            let _ = store.save_event(&ev);
                        }
                        self.fetched_events.push_back((ev, key));
                    }
                    Err((unreachable, err)) => {
                        if let Some(id) = unreachable {
                            self.is_offline = true;
                            self.read_offline(&id, key);
                        }
                        self.error = Some(err);
                    }
                },
                ClientMsg::Mutated(res) => match *res {
                    Ok(outcome) => {
                        self.mutating = false;
                        self.is_offline = false;
                        self.error = None;
                        match &outcome {
                            MutationOutcome::Created(ev) => {
                                self.events_cache.insert(ev.id.clone(), (**ev).clone());
                                if let Some(store) = &self.store {
                                    let _ = store.save_event(ev);
                                    let _ =
                                        store.record_history(&ev.id, &now_label(), "Tạo mới", ev);
                                }
                            }
                            MutationOutcome::Updated { current, .. } => {
                                self.events_cache
                                    .insert(current.id.clone(), (**current).clone());
                                if let Some(store) = &self.store {
                                    let _ = store.save_event(current);
                                    let _ = store.record_history(
                                        &current.id,
                                        &now_label(),
                                        "Cập nhật",
                                        current,
                                    );
                                }
                            }
                            MutationOutcome::Deleted {
                                scope: Scope::All,
                                event_id,
                                ..
                            } => {
                                self.events_cache.remove(event_id);
                            }
                            MutationOutcome::Deleted { .. } => {}
                        }
                        // Force re-fetch of visible occurrences on next frame
                        self.loaded_range = None;
                        self.in_flight_range = None;
                        self.mutations.push_back(outcome);
                    }
                    Err(err) => {
                        self.mutating = false;
                        self.error = Some(err);
                    }
                },
                ClientMsg::MutationTransportFailed {
                    kind,
                    event_id,
                    scope,
                    instance_key,
                    payload_json,
                } => {
                    self.mutating = false;
                    self.is_offline = true;
                    self.error = None;
                    let ts = now_label();
                    match kind {
                        MutationKind::Create => {
                            if let Ok(input) = serde_json::from_str::<EventInput>(&payload_json) {
                                if let Some(store) = &self.store {
                                    let _ = store.enqueue_create(&input, &ts);
                                }
                                let ev = self.apply_local_create(&input);
                                self.mutations
                                    .push_back(MutationOutcome::Created(Box::new(ev)));
                            }
                        }
                        MutationKind::Update => {
                            if let (Some(id), Ok(input)) = (
                                event_id.as_deref(),
                                serde_json::from_str::<EventInput>(&payload_json),
                            ) {
                                if self.held_by_queue(id) {
                                    self.error = Some(HELD_BY_QUEUE.to_string());
                                    continue;
                                }
                                if let Some(store) = &self.store {
                                    let _ = store.enqueue_update(
                                        id,
                                        scope.unwrap_or(Scope::All),
                                        instance_key.as_deref(),
                                        &input,
                                        &ts,
                                    );
                                }
                                let prev = self.events_cache.get(id).cloned();
                                let sc = scope.unwrap_or(Scope::All);
                                let only = instance_key.clone().filter(|_| sc == Scope::This);
                                let cur = self.apply_local_update(
                                    id,
                                    sc,
                                    instance_key.as_deref(),
                                    &input,
                                );
                                self.mutations.push_back(MutationOutcome::Updated {
                                    scope: sc,
                                    previous: prev.map(Box::new).filter(|_| sc == Scope::This),
                                    instance_key: only,
                                    current: Box::new(cur),
                                    restore: None,
                                });
                            }
                        }
                        MutationKind::Delete => {
                            if let Some(id) = event_id.as_deref() {
                                let sc = scope.unwrap_or(Scope::All);
                                if sc != Scope::All && self.held_by_queue(id) {
                                    self.error = Some(HELD_BY_QUEUE.to_string());
                                    continue;
                                }
                                if let Some(store) = &self.store {
                                    let _ =
                                        store.enqueue_delete(id, sc, instance_key.as_deref(), &ts);
                                }
                                self.occurrences.retain(|o| {
                                    o.event_id != id
                                        || kept_after_delete(
                                            &o.instance_key,
                                            sc,
                                            instance_key.as_deref(),
                                        )
                                });
                                let prev = self.events_cache.get(id).cloned();
                                self.mutations.push_back(MutationOutcome::Deleted {
                                    scope: sc,
                                    event_id: id.to_string(),
                                    previous: prev.map(Box::new).filter(|_| sc == Scope::All),
                                    restore: None,
                                });
                            }
                        }
                    }
                }
                ClientMsg::ReplayedMutation { seq, result } => {
                    self.replaying_seq = None;
                    match result {
                        Ok(()) => {
                            self.is_offline = false;
                            if let Some(store) = &self.store {
                                let _ = store.remove_mutation(seq);
                            }
                            self.loaded_range = None;
                            self.in_flight_range = None;
                        }
                        Err(ReplayFailure::Conflict(_msg)) => {
                            self.is_offline = false;
                            if let Some(store) = &self.store {
                                self.active_conflict = store
                                    .list_pending_mutations()
                                    .into_iter()
                                    .find(|m| m.seq == seq);
                            }
                        }
                        Err(ReplayFailure::Transport(err)) => {
                            self.is_offline = true;
                            self.error = Some(err);
                        }
                        Err(ReplayFailure::Other(err)) => {
                            if let Some(store) = &self.store {
                                let _ = store.remove_mutation(seq);
                            }
                            self.error = Some(err);
                        }
                    }
                }
                ClientMsg::Directory(res) => {
                    if let Ok(mut snap) = *res {
                        snap.people.sort_by(|a, b| {
                            vietcal_core::vietnamese::compare_vietnamese_name(&a.name, &b.name)
                                .then_with(|| a.id.cmp(&b.id))
                        });
                        snap.contacts.sort_by(|a, b| {
                            vietcal_core::vietnamese::compare_vietnamese_name(&a.name, &b.name)
                                .then_with(|| a.email.cmp(&b.email))
                        });
                        self.people = snap.people;
                        self.groups = snap.groups;
                        self.departments = snap.departments;
                        self.contacts = snap.contacts;
                        self.resources = snap.resources;
                    }
                }
                ClientMsg::SearchedPeople(res) => {
                    if let Ok(mut list) = res {
                        list.sort_by(|a, b| {
                            vietcal_core::vietnamese::compare_vietnamese_name(&a.name, &b.name)
                                .then_with(|| a.id.cmp(&b.id))
                        });
                        self.searched_people = Some(list);
                    }
                }
                ClientMsg::Attendees { event_id, result } => {
                    if let Ok(list) = result {
                        self.attendees_cache.insert(event_id, list);
                    }
                }
                ClientMsg::Rsvp { event_id, result } => {
                    if let Ok(inv) = *result {
                        self.rsvp_cache.insert(event_id, inv);
                    }
                }
                ClientMsg::RsvpFeedback(res) => {
                    if res.is_ok() {
                        self.loaded_range = None;
                        self.in_flight_range = None;
                    }
                    self.rsvp_feedback.push_back(res);
                }
                ClientMsg::PendingInvitations(res) => {
                    if let Ok(list) = res {
                        self.pending_invitations = list;
                    }
                }
                ClientMsg::PendingDecision {
                    event_id,
                    approved,
                    result,
                } => {
                    if result.is_ok() {
                        self.pending_invitations.retain(|p| p.event_id != event_id);
                        if approved {
                            self.loaded_range = None;
                            self.in_flight_range = None;
                        }
                    }
                    self.rsvp_feedback.push_back(result);
                }
                ClientMsg::Overlays(overlays) => {
                    self.overlays = overlays;
                }
                ClientMsg::Availability { tag, result } => {
                    self.availability_results.insert(tag, result);
                }
                ClientMsg::Suggestions(res) => {
                    self.suggestions_result = Some(res);
                }
                ClientMsg::IcsExport(res) => {
                    self.ics_export_result = Some(res);
                }
                ClientMsg::IcsImport(res) => {
                    if res.is_ok() {
                        self.loaded_range = None;
                        self.in_flight_range = None;
                    }
                    self.ics_import_result = Some(res);
                }
                ClientMsg::ContactSaved(res) => match res {
                    Ok(saved) => {
                        if let Some(existing) = self.contacts.iter_mut().find(|c| c.id == saved.id)
                        {
                            *existing = saved;
                        } else {
                            self.contacts.push(saved);
                        }
                        self.contacts
                            .sort_by(|a, b| compare_vietnamese_name(&a.name, &b.name));
                        self.loaded_range = None;
                        self.in_flight_range = None;
                        self.contact_feedback
                            .push_back(Ok("Đã lưu liên hệ.".to_string()));
                    }
                    Err(e) => self.contact_feedback.push_back(Err(e)),
                },
                ClientMsg::ContactDeleted { id, result } => match result {
                    Ok(()) => {
                        self.contacts.retain(|c| c.id != id);
                        self.loaded_range = None;
                        self.in_flight_range = None;
                        self.contact_feedback
                            .push_back(Ok("Đã xóa liên hệ.".to_string()));
                    }
                    Err(e) => self.contact_feedback.push_back(Err(e)),
                },
                ClientMsg::Subscriptions(res) => {
                    if let Ok(list) = res {
                        self.subscriptions = list;
                    }
                }
                ClientMsg::SubscriptionMutated(res) => {
                    if res.is_ok() {
                        self.loaded_range = None;
                        self.in_flight_range = None;
                        calendars_changed = true;
                    }
                    self.subscription_feedback = Some(res);
                }
                ClientMsg::TimetableImport(res) => {
                    if res.is_ok() {
                        self.loaded_range = None;
                        self.in_flight_range = None;
                    }
                    self.timetable_import_result = Some(res);
                }
                ClientMsg::CalendarGrants {
                    calendar_id,
                    result,
                } => {
                    self.grants_cache.insert(calendar_id, result);
                }
                ClientMsg::CalendarGrantsSaved {
                    calendar_id,
                    grants,
                    result,
                } => match result {
                    Ok(()) => {
                        self.grants_cache.insert(calendar_id, Ok(grants));
                        self.grants_feedback = Some(Ok("Đã lưu quyền chia sẻ lịch.".to_string()));
                    }
                    Err(e) => {
                        self.grants_feedback = Some(Err(e));
                    }
                },
            }
        }
        calendars_changed
    }

    fn is_loading(&self) -> bool {
        self.loading_calendars || self.loading_occurrences || self.mutating
    }

    fn error(&self) -> Option<&str> {
        self.error.as_deref()
    }

    fn refresh(&mut self, ctx: &egui::Context) {
        self.loaded_range = None;
        self.in_flight_range = None;
        self.error = None;
        if self.calendars.is_empty() {
            self.fetch_calendars(ctx);
        }
        self.fetch_pending_invitations(ctx);
    }

    fn get_cached_event(&self, event_id: &str) -> Option<ApiEvent> {
        self.events_cache.get(event_id).cloned()
    }

    fn fetch_event(&mut self, event_id: &str, instance_key: Option<&str>, ctx: &egui::Context) {
        if event_id.starts_with("birthday:") {
            return;
        }
        if self.simulated_offline || self.is_offline {
            self.read_offline(event_id, instance_key.map(str::to_string));
            return;
        }
        let client = self.client.clone();
        let event_id = event_id.to_string();
        let instance_key = instance_key.map(str::to_string);
        let tx = self.tx.clone();
        let ctx = ctx.clone();
        self.rt.spawn(async move {
            let res = match client.event(&event_id, instance_key.as_deref()).await {
                Err(err @ vietcal_client::Error::Transport(_)) => {
                    Err((Some(event_id), format_client_error(err)))
                }
                res => res.map_err(|err| (None, format_client_error(err))),
            };
            let _ = tx.send(ClientMsg::FetchedEvent(Box::new(res), instance_key));
            ctx.request_repaint();
        });
    }

    fn take_fetched_event(&mut self) -> Option<(ApiEvent, Option<String>)> {
        self.fetched_events.pop_front()
    }

    fn create_event(&mut self, input: EventInput, ctx: &egui::Context) {
        if self.simulated_offline || self.is_offline {
            if let Some(store) = &self.store {
                let _ = store.enqueue_create(&input, &now_label());
            }
            let ev = self.apply_local_create(&input);
            self.mutations
                .push_back(MutationOutcome::Created(Box::new(ev)));
            return;
        }
        self.mutating = true;
        self.error = None;
        let client = self.client.clone();
        let tx = self.tx.clone();
        let ctx = ctx.clone();
        self.rt.spawn(async move {
            match client.create_event(&input).await {
                Ok(ev) => {
                    let _ = tx.send(ClientMsg::Mutated(Box::new(Ok(MutationOutcome::Created(
                        Box::new(ev),
                    )))));
                }
                Err(vietcal_client::Error::Transport(_)) => {
                    let _ = tx.send(ClientMsg::MutationTransportFailed {
                        kind: MutationKind::Create,
                        event_id: None,
                        scope: None,
                        instance_key: None,
                        payload_json: serde_json::to_string(&input).unwrap_or_default(),
                    });
                }
                Err(err) => {
                    let _ = tx.send(ClientMsg::Mutated(Box::new(Err(format_client_error(err)))));
                }
            }
            ctx.request_repaint();
        });
    }

    fn update_event(
        &mut self,
        event_id: &str,
        scope: Scope,
        instance_key: Option<&str>,
        input: EventInput,
        previous: Option<ApiEvent>,
        ctx: &egui::Context,
    ) {
        if self.simulated_offline || self.is_offline {
            if self.held_by_queue(event_id) {
                self.error = Some(HELD_BY_QUEUE.to_string());
                return;
            }
            if let Some(shown) = self.partial.get(event_id).cloned() {
                self.queue_partial(event_id, instance_key, &input, &shown);
                return;
            }
            if let Some(store) = &self.store {
                let _ = store.enqueue_update(event_id, scope, instance_key, &input, &now_label());
            }
            let prev = previous.or_else(|| self.events_cache.get(event_id).cloned());
            let only = instance_key.filter(|_| scope == Scope::This);
            let cur = self.apply_local_update(event_id, scope, instance_key, &input);
            self.mutations.push_back(MutationOutcome::Updated {
                scope,
                instance_key: only.map(str::to_string),
                previous: prev.map(Box::new).filter(|_| scope == Scope::This),
                current: Box::new(cur),
                restore: None,
            });
            return;
        }
        self.mutating = true;
        self.error = None;
        let client = self.client.clone();
        let event_id = event_id.to_string();
        let instance_key = instance_key.map(str::to_string);
        let tx = self.tx.clone();
        let ctx = ctx.clone();
        let partial = self.partial.get(&event_id).cloned();
        self.rt.spawn(async move {
            match send_update(
                &client,
                &event_id,
                scope,
                instance_key.as_deref(),
                input.clone(),
                partial,
            )
            .await
            {
                Ok((current, series)) => {
                    // Undo only where writing the old values back is exact: one occurrence,
                    // or the whole series from its stored definition.
                    let (previous, instance_key) = match scope {
                        Scope::This => (previous, instance_key),
                        Scope::All => (series.or(previous), None),
                        Scope::Following => (None, None),
                    };
                    let _ = tx.send(ClientMsg::Mutated(Box::new(Ok(MutationOutcome::Updated {
                        scope,
                        instance_key,
                        previous: previous.map(Box::new),
                        current: Box::new(current),
                        restore: None,
                    }))));
                }
                Err(vietcal_client::Error::Transport(_)) => {
                    let _ = tx.send(ClientMsg::MutationTransportFailed {
                        kind: MutationKind::Update,
                        event_id: Some(event_id),
                        scope: Some(scope),
                        instance_key,
                        payload_json: serde_json::to_string(&input).unwrap_or_default(),
                    });
                }
                Err(err) => {
                    let _ = tx.send(ClientMsg::Mutated(Box::new(Err(format_client_error(err)))));
                }
            }
            ctx.request_repaint();
        });
    }

    fn delete_event(
        &mut self,
        event_id: &str,
        scope: Scope,
        instance_key: Option<&str>,
        previous: Option<ApiEvent>,
        ctx: &egui::Context,
    ) {
        if self.partial.contains_key(event_id) {
            // It may be a series, which a plain delete would remove entirely.
            self.error = Some("Hãy kết nối mạng và mở lại sự kiện trước khi xóa.".to_string());
            return;
        }
        if self.simulated_offline || self.is_offline {
            // Deleting the whole series needs no occurrence key.
            if scope != Scope::All && self.held_by_queue(event_id) {
                self.error = Some(HELD_BY_QUEUE.to_string());
                return;
            }
            if let Some(store) = &self.store {
                let _ = store.enqueue_delete(event_id, scope, instance_key, &now_label());
            }
            self.occurrences.retain(|o| {
                o.event_id != event_id || kept_after_delete(&o.instance_key, scope, instance_key)
            });
            let prev = previous.or_else(|| self.events_cache.get(event_id).cloned());
            self.mutations.push_back(MutationOutcome::Deleted {
                scope,
                event_id: event_id.to_string(),
                previous: prev.map(Box::new).filter(|_| scope == Scope::All),
                restore: None,
            });
            return;
        }
        self.mutating = true;
        self.error = None;
        let client = self.client.clone();
        let event_id = event_id.to_string();
        let instance_key = instance_key.map(str::to_string);
        let tx = self.tx.clone();
        let ctx = ctx.clone();
        self.rt.spawn(async move {
            // Deleting a whole series is undone by creating it again, from its definition.
            let previous = match scope {
                Scope::All => client.event(&event_id, None).await.ok().or(previous),
                Scope::This | Scope::Following => None,
            };
            let key = instance_key.as_deref().filter(|_| scope != Scope::All);
            match client.delete_event(&event_id, scope, key).await {
                Ok(()) => {
                    let _ = tx.send(ClientMsg::Mutated(Box::new(Ok(MutationOutcome::Deleted {
                        scope,
                        event_id,
                        previous: previous.map(Box::new),
                        restore: None,
                    }))));
                }
                Err(vietcal_client::Error::Transport(_)) => {
                    let _ = tx.send(ClientMsg::MutationTransportFailed {
                        kind: MutationKind::Delete,
                        event_id: Some(event_id),
                        scope: Some(scope),
                        instance_key,
                        payload_json: "{}".to_string(),
                    });
                }
                Err(err) => {
                    let _ = tx.send(ClientMsg::Mutated(Box::new(Err(format_client_error(err)))));
                }
            }
            ctx.request_repaint();
        });
    }

    fn take_mutation(&mut self) -> Option<MutationOutcome> {
        self.mutations.pop_front()
    }

    fn directory_people(&self) -> &[User] {
        &self.people
    }
    fn directory_groups(&self) -> &[Group] {
        &self.groups
    }
    fn directory_departments(&self) -> &[Department] {
        &self.departments
    }
    fn contacts(&self) -> &[Contact] {
        &self.contacts
    }
    fn create_contact(&mut self, input: ContactInput, ctx: &egui::Context) {
        let client = self.client.clone();
        let tx = self.tx.clone();
        let ctx = ctx.clone();
        self.rt.spawn(async move {
            let res = client
                .create_contact(&input)
                .await
                .map_err(format_client_error);
            let _ = tx.send(ClientMsg::ContactSaved(res));
            ctx.request_repaint();
        });
    }
    fn update_contact(&mut self, id: &str, input: ContactInput, ctx: &egui::Context) {
        let client = self.client.clone();
        let id = id.to_string();
        let tx = self.tx.clone();
        let ctx = ctx.clone();
        self.rt.spawn(async move {
            let res = client
                .update_contact(&id, &input)
                .await
                .map_err(format_client_error);
            let _ = tx.send(ClientMsg::ContactSaved(res));
            ctx.request_repaint();
        });
    }
    fn delete_contact(&mut self, id: &str, ctx: &egui::Context) {
        let client = self.client.clone();
        let id = id.to_string();
        let tx = self.tx.clone();
        let ctx = ctx.clone();
        self.rt.spawn(async move {
            let res = client
                .delete_contact(&id)
                .await
                .map_err(format_client_error);
            let _ = tx.send(ClientMsg::ContactDeleted { id, result: res });
            ctx.request_repaint();
        });
    }
    fn take_contact_feedback(&mut self) -> Option<Result<String, String>> {
        self.contact_feedback.pop_front()
    }
    fn resources(&self) -> &[Resource] {
        &self.resources
    }
    fn search_people(&mut self, query: &str, ctx: &egui::Context) {
        let client = self.client.clone();
        let q = query.trim().to_string();
        if q.is_empty() {
            self.searched_people = None;
            return;
        }
        let tx = self.tx.clone();
        let ctx = ctx.clone();
        self.rt.spawn(async move {
            let res = client.people(Some(&q)).await.map_err(format_client_error);
            let _ = tx.send(ClientMsg::SearchedPeople(res));
            ctx.request_repaint();
        });
    }
    fn searched_people(&self) -> Option<&[User]> {
        self.searched_people.as_deref()
    }

    fn fetch_attendees(&mut self, event_id: &str, ctx: &egui::Context) {
        let client = self.client.clone();
        let event_id = event_id.to_string();
        let tx = self.tx.clone();
        let ctx = ctx.clone();
        self.rt.spawn(async move {
            let res = client
                .attendees(&event_id)
                .await
                .map_err(format_client_error);
            let _ = tx.send(ClientMsg::Attendees {
                event_id,
                result: res,
            });
            ctx.request_repaint();
        });
    }
    fn get_attendees(&self, event_id: &str) -> Option<&[Attendee]> {
        self.attendees_cache.get(event_id).map(Vec::as_slice)
    }

    fn fetch_rsvp(&mut self, event_id: &str, ctx: &egui::Context) {
        let client = self.client.clone();
        let event_id = event_id.to_string();
        let tx = self.tx.clone();
        let ctx = ctx.clone();
        self.rt.spawn(async move {
            let res = client.rsvp(&event_id).await.map_err(format_client_error);
            let _ = tx.send(ClientMsg::Rsvp {
                event_id,
                result: Box::new(res),
            });
            ctx.request_repaint();
        });
    }
    fn get_rsvp(&self, event_id: &str) -> Option<&Invitation> {
        self.rsvp_cache.get(event_id)
    }

    fn respond_rsvp(&mut self, event_id: &str, response: Response, ctx: &egui::Context) {
        let client = self.client.clone();
        let event_id = event_id.to_string();
        let label = match response.answer {
            vietcal_client::Reply::Yes => "Đã trả lời: Có",
            vietcal_client::Reply::No => "Đã trả lời: Không",
            vietcal_client::Reply::Maybe => "Đã trả lời: Có thể",
        };
        let tx = self.tx.clone();
        let ctx = ctx.clone();
        self.rt.spawn(async move {
            let res = client
                .respond(&event_id, &response)
                .await
                .map(|()| label.to_string())
                .map_err(format_client_error);
            let _ = tx.send(ClientMsg::RsvpFeedback(res));
            ctx.request_repaint();
        });
    }

    fn propose_time(&mut self, event_id: &str, proposal: ApiTimed, ctx: &egui::Context) {
        let client = self.client.clone();
        let event_id = event_id.to_string();
        let tx = self.tx.clone();
        let ctx = ctx.clone();
        self.rt.spawn(async move {
            let res = client
                .propose(&event_id, &proposal)
                .await
                .map(|()| "Đã gửi đề xuất thời gian khác.".to_string())
                .map_err(format_client_error);
            let _ = tx.send(ClientMsg::RsvpFeedback(res));
            ctx.request_repaint();
        });
    }

    fn take_rsvp_feedback(&mut self) -> Option<Result<String, String>> {
        self.rsvp_feedback.pop_front()
    }

    fn list_invitations(&self) -> Vec<Occurrence> {
        self.occurrences
            .iter()
            .filter(|o| o.is_invited)
            .cloned()
            .collect()
    }

    fn fetch_pending_invitations(&mut self, ctx: &egui::Context) {
        if self.simulated_offline || self.is_offline {
            return;
        }
        let client = self.client.clone();
        let tx = self.tx.clone();
        let ctx = ctx.clone();
        self.rt.spawn(async move {
            let res = client
                .pending_invitations()
                .await
                .map_err(format_client_error);
            let _ = tx.send(ClientMsg::PendingInvitations(res));
            ctx.request_repaint();
        });
    }

    fn list_pending_invitations(&self) -> &[PendingInvitation] {
        &self.pending_invitations
    }

    fn approve_pending_invitation(
        &mut self,
        event_id: &str,
        trust_sender: bool,
        ctx: &egui::Context,
    ) {
        let client = self.client.clone();
        let event_id = event_id.to_string();
        let tx = self.tx.clone();
        let ctx = ctx.clone();
        self.rt.spawn(async move {
            let res = client
                .approve_invitation(&event_id, trust_sender)
                .await
                .map(|_| {
                    if trust_sender {
                        "Đã duyệt lời mời và tin cậy người gửi".to_string()
                    } else {
                        "Đã duyệt lời mời vào lịch".to_string()
                    }
                })
                .map_err(format_client_error);
            let _ = tx.send(ClientMsg::PendingDecision {
                event_id,
                approved: true,
                result: res,
            });
            ctx.request_repaint();
        });
    }

    fn reject_pending_invitation(&mut self, event_id: &str, ctx: &egui::Context) {
        let client = self.client.clone();
        let event_id = event_id.to_string();
        let tx = self.tx.clone();
        let ctx = ctx.clone();
        self.rt.spawn(async move {
            let res = client
                .reject_invitation(&event_id)
                .await
                .map(|_| "Đã từ chối lời mời".to_string())
                .map_err(format_client_error);
            let _ = tx.send(ClientMsg::PendingDecision {
                event_id,
                approved: false,
                result: res,
            });
            ctx.request_repaint();
        });
    }

    fn fetch_overlays(
        &mut self,
        people: &[FollowedPerson],
        start: NaiveDate,
        end: NaiveDate,
        with_busy: bool,
        ctx: &egui::Context,
    ) {
        let shown: Vec<FollowedPerson> = people.iter().filter(|p| p.shown).cloned().collect();
        if shown.is_empty() {
            self.overlays.clear();
            return;
        }
        let client = self.client.clone();
        let calendars = self.calendars.clone();
        let range = Range {
            start: format!("{start}T00:00:00+07:00"),
            end: format!("{}T00:00:00+07:00", end + Duration::days(1)),
        };
        let tx = self.tx.clone();
        let ctx = ctx.clone();
        self.rt.spawn(async move {
            let mut overlays = Vec::with_capacity(shown.len());
            for person in shown {
                let detailed_cals: Vec<String> = calendars
                    .iter()
                    .filter(|c| {
                        c.owner_id == person.id
                            && c.resource_id.is_none()
                            && matches!(
                                c.effective_role,
                                EffectiveRole::Details
                                    | EffectiveRole::Edit
                                    | EffectiveRole::Manage
                            )
                    })
                    .map(|c| c.id.clone())
                    .collect();
                let has_any_cal = calendars.iter().any(|c| {
                    c.owner_id == person.id
                        && c.resource_id.is_none()
                        && c.effective_role != EffectiveRole::None
                });
                let access = if !detailed_cals.is_empty() {
                    PersonAccess::Details
                } else if has_any_cal {
                    PersonAccess::Busy
                } else {
                    PersonAccess::None
                };

                if access == PersonAccess::None {
                    overlays.push(PersonOverlay {
                        person,
                        access: PersonAccess::None,
                        events: Vec::new(),
                        busy: Vec::new(),
                    });
                    continue;
                }

                let events = if detailed_cals.is_empty() {
                    Vec::new()
                } else {
                    client
                        .occurrences(&range, &detailed_cals, None)
                        .await
                        .map(|list| list.into_iter().filter_map(map_occurrence).collect())
                        .unwrap_or_default()
                };

                if !with_busy {
                    overlays.push(PersonOverlay {
                        person,
                        access,
                        events,
                        busy: Vec::new(),
                    });
                    continue;
                }

                // Call POST /availability once per person (one person without access fails the request).
                let avail_input = AvailabilityInput {
                    user_ids: vec![person.id.clone()],
                    resource_ids: Vec::new(),
                    range: range.clone(),
                    duration_minutes: 30,
                };
                match client.availability(&avail_input).await {
                    Ok(busy_list) => {
                        let raw_busy: Vec<(NaiveDateTime, NaiveDateTime)> = busy_list
                            .into_iter()
                            .flat_map(|b| b.intervals)
                            .filter_map(|r| {
                                Some((parse_api_datetime(&r.start)?, parse_api_datetime(&r.end)?))
                            })
                            .collect();
                        let known: Vec<(NaiveDateTime, NaiveDateTime)> = events
                            .iter()
                            .filter_map(|o| match &o.when {
                                When::Timed { start, end } => Some((*start, *end)),
                                When::AllDay { .. } => None,
                            })
                            .collect();
                        overlays.push(PersonOverlay {
                            person,
                            access,
                            events,
                            busy: subtract_intervals(&raw_busy, &known),
                        });
                    }
                    Err(_) => {
                        overlays.push(PersonOverlay {
                            person,
                            access: if events.is_empty() {
                                PersonAccess::None
                            } else {
                                access
                            },
                            events,
                            busy: Vec::new(),
                        });
                    }
                }
            }
            let _ = tx.send(ClientMsg::Overlays(overlays));
            ctx.request_repaint();
        });
    }

    fn get_overlays(&self) -> &[PersonOverlay] {
        &self.overlays
    }

    fn check_availability(&mut self, input: AvailabilityInput, tag: String, ctx: &egui::Context) {
        let client = self.client.clone();
        let tx = self.tx.clone();
        let ctx = ctx.clone();
        self.rt.spawn(async move {
            let res = client
                .availability(&input)
                .await
                .map_err(format_client_error);
            let _ = tx.send(ClientMsg::Availability { tag, result: res });
            ctx.request_repaint();
        });
    }
    fn take_availability(&mut self, tag: &str) -> Option<Result<Vec<Busy>, String>> {
        self.availability_results.remove(tag)
    }

    fn fetch_suggestions(&mut self, input: AvailabilityInput, ctx: &egui::Context) {
        let client = self.client.clone();
        let tx = self.tx.clone();
        let ctx = ctx.clone();
        self.rt.spawn(async move {
            let res = client
                .suggestions(&input)
                .await
                .map_err(format_client_error);
            let _ = tx.send(ClientMsg::Suggestions(res));
            ctx.request_repaint();
        });
    }
    fn take_suggestions(&mut self) -> Option<Result<Vec<Range>, String>> {
        self.suggestions_result.take()
    }

    fn fetch_calendar_grants(&mut self, calendar_id: &str, ctx: &egui::Context) {
        let client = self.client.clone();
        let calendar_id = calendar_id.to_string();
        let tx = self.tx.clone();
        let ctx = ctx.clone();
        self.rt.spawn(async move {
            let result = client
                .calendar_grants(&calendar_id)
                .await
                .map_err(format_client_error);
            let _ = tx.send(ClientMsg::CalendarGrants {
                calendar_id,
                result,
            });
            ctx.request_repaint();
        });
    }
    fn get_calendar_grants(&self, calendar_id: &str) -> Option<Result<&[Grant], &str>> {
        self.grants_cache.get(calendar_id).map(|res| match res {
            Ok(v) => Ok(v.as_slice()),
            Err(e) => Err(e.as_str()),
        })
    }
    fn update_calendar_grants(
        &mut self,
        calendar_id: &str,
        grants: Vec<Grant>,
        ctx: &egui::Context,
    ) {
        let client = self.client.clone();
        let calendar_id = calendar_id.to_string();
        let tx = self.tx.clone();
        let ctx = ctx.clone();
        self.rt.spawn(async move {
            let result = client
                .update_calendar_grants(&calendar_id, &grants)
                .await
                .map_err(format_client_error);
            let _ = tx.send(ClientMsg::CalendarGrantsSaved {
                calendar_id,
                grants,
                result,
            });
            ctx.request_repaint();
        });
    }
    fn take_grants_feedback(&mut self) -> Option<Result<String, String>> {
        self.grants_feedback.take()
    }

    fn export_ics(&mut self, calendar_id: &str, ctx: &egui::Context) {
        let client = self.client.clone();
        let calendar_id = calendar_id.to_string();
        let tx = self.tx.clone();
        let ctx = ctx.clone();
        self.rt.spawn(async move {
            let res = client
                .export_ics(&calendar_id)
                .await
                .map(|ics| (calendar_id, ics))
                .map_err(format_client_error);
            let _ = tx.send(ClientMsg::IcsExport(res));
            ctx.request_repaint();
        });
    }
    fn take_ics_export(&mut self) -> Option<Result<(String, String), String>> {
        self.ics_export_result.take()
    }

    fn import_ics(&mut self, calendar_id: &str, source: String, ctx: &egui::Context) {
        let client = self.client.clone();
        let calendar_id = calendar_id.to_string();
        let tx = self.tx.clone();
        let ctx = ctx.clone();
        let is_imip = source.contains("METHOD:REQUEST")
            || source.contains("METHOD:REPLY")
            || source.contains("METHOD:CANCEL");
        self.rt.spawn(async move {
            let res = if is_imip {
                client
                    .import_invite_ics(&source, Some(&calendar_id))
                    .await
                    .map(|r| ImportResult {
                        created: r.imported + r.updated,
                        skipped: 0,
                    })
                    .map_err(format_client_error)
            } else {
                client
                    .import_ics(&calendar_id, &source)
                    .await
                    .map_err(format_client_error)
            };
            let _ = tx.send(ClientMsg::IcsImport(res));
            ctx.request_repaint();
        });
    }
    fn take_ics_import(&mut self) -> Option<Result<ImportResult, String>> {
        self.ics_import_result.take()
    }

    fn subscriptions(&self) -> &[CalendarSubscription] {
        &self.subscriptions
    }
    fn create_subscription(&mut self, input: CalendarSubscriptionInput, ctx: &egui::Context) {
        let client = self.client.clone();
        let tx = self.tx.clone();
        let ctx = ctx.clone();
        let uid = self.current_user_id.clone();
        self.rt.spawn(async move {
            let res = match client.create_subscription(&input).await {
                Ok(sub) => {
                    if let Ok(list) = client.subscriptions().await {
                        let _ = tx.send(ClientMsg::Subscriptions(Ok(list)));
                    }
                    if let Ok(raw_cals) = client.calendars().await {
                        let mapped = raw_cals
                            .iter()
                            .cloned()
                            .map(|c| map_calendar(c, &uid))
                            .collect();
                        let _ = tx.send(ClientMsg::Calendars(Ok((mapped, raw_cals))));
                    }
                    if sub.last_status == "error" {
                        Ok(format!(
                            "Đã đăng ký '{}' nhưng làm mới lỗi: {}",
                            sub.name,
                            sub.last_error.as_deref().unwrap_or("Không rõ nguyên nhân")
                        ))
                    } else {
                        Ok(format!("Đã đăng ký và đồng bộ lịch '{}'.", sub.name))
                    }
                }
                Err(e) => Err(format_client_error(e)),
            };
            let _ = tx.send(ClientMsg::SubscriptionMutated(res));
            ctx.request_repaint();
        });
    }
    fn refresh_subscription(&mut self, id: &str, ctx: &egui::Context) {
        let client = self.client.clone();
        let id = id.to_string();
        let tx = self.tx.clone();
        let ctx = ctx.clone();
        self.rt.spawn(async move {
            let res = match client.refresh_subscription(&id).await {
                Ok(sub) => {
                    if let Ok(list) = client.subscriptions().await {
                        let _ = tx.send(ClientMsg::Subscriptions(Ok(list)));
                    }
                    if sub.last_status == "error" {
                        Err(format!(
                            "Làm mới '{}' thất bại (giữ nguyên dữ liệu cũ): {}",
                            sub.name,
                            sub.last_error.as_deref().unwrap_or("Lỗi kết nối")
                        ))
                    } else {
                        Ok(format!("Đã làm mới lịch '{}'.", sub.name))
                    }
                }
                Err(e) => Err(format_client_error(e)),
            };
            let _ = tx.send(ClientMsg::SubscriptionMutated(res));
            ctx.request_repaint();
        });
    }
    fn delete_subscription(&mut self, id: &str, ctx: &egui::Context) {
        let client = self.client.clone();
        let id = id.to_string();
        let tx = self.tx.clone();
        let ctx = ctx.clone();
        let uid = self.current_user_id.clone();
        self.rt.spawn(async move {
            let res = match client.delete_subscription(&id).await {
                Ok(()) => {
                    if let Ok(list) = client.subscriptions().await {
                        let _ = tx.send(ClientMsg::Subscriptions(Ok(list)));
                    }
                    if let Ok(raw_cals) = client.calendars().await {
                        let mapped = raw_cals
                            .iter()
                            .cloned()
                            .map(|c| map_calendar(c, &uid))
                            .collect();
                        let _ = tx.send(ClientMsg::Calendars(Ok((mapped, raw_cals))));
                    }
                    Ok("Đã hủy đăng ký lịch.".to_string())
                }
                Err(e) => Err(format_client_error(e)),
            };
            let _ = tx.send(ClientMsg::SubscriptionMutated(res));
            ctx.request_repaint();
        });
    }
    fn take_subscription_feedback(&mut self) -> Option<Result<String, String>> {
        self.subscription_feedback.take()
    }
    fn import_timetable(
        &mut self,
        calendar_id: &str,
        input: TimetableImportInput,
        ctx: &egui::Context,
    ) {
        let client = self.client.clone();
        let calendar_id = calendar_id.to_string();
        let tx = self.tx.clone();
        let ctx = ctx.clone();
        self.rt.spawn(async move {
            let res = client
                .import_timetable(&calendar_id, &input)
                .await
                .map_err(format_client_error);
            let _ = tx.send(ClientMsg::TimetableImport(res));
            ctx.request_repaint();
        });
    }
    fn take_timetable_import(&mut self) -> Option<Result<TimetableImportResult, String>> {
        self.timetable_import_result.take()
    }

    fn all_occurrences(&self) -> &[Occurrence] {
        &self.occurrences
    }
    fn events_cache(&self) -> &HashMap<String, ApiEvent> {
        &self.events_cache
    }

    fn is_offline(&self) -> bool {
        self.is_offline || self.simulated_offline
    }
    fn set_offline_simulated(&mut self, offline: bool) {
        self.simulated_offline = offline;
        if !offline {
            self.is_offline = false;
        }
    }
    fn pending_mutations_count(&self) -> usize {
        self.store.as_ref().map(|s| s.pending_count()).unwrap_or(0)
    }
    fn sync_pending(&mut self, ctx: &egui::Context) {
        if self.simulated_offline || self.replaying_seq.is_some() || self.active_conflict.is_some()
        {
            return;
        }
        if let Some(next) = self
            .store
            .as_ref()
            .and_then(|s| s.list_pending_mutations().into_iter().next())
        {
            self.spawn_replay(next, ctx);
        }
    }
    fn active_conflict(&self) -> Option<&QueuedMutation> {
        self.active_conflict.as_ref()
    }
    fn resolve_conflict(&mut self, keep_local: bool, ctx: &egui::Context) {
        let Some(conflict) = self.active_conflict.take() else {
            return;
        };
        if keep_local {
            // Replay again (caller/server accepts overwrite or creates new copy)
            self.spawn_replay(conflict, ctx);
        } else {
            if let Some(store) = &self.store {
                let _ = store.remove_mutation(conflict.seq);
            }
            self.refresh(ctx);
        }
    }
    fn list_event_history(&self, event_id: &str) -> Vec<EventRevision> {
        self.store
            .as_ref()
            .map(|s| s.list_history(event_id))
            .unwrap_or_default()
    }
    fn restore_event_revision(&mut self, rev: &EventRevision, ctx: &egui::Context) {
        let input = event_to_input(&rev.event);
        let prev = self.events_cache.get(&rev.event_id).cloned();
        self.update_event(&rev.event_id, Scope::All, None, input, prev, ctx);
    }
}

/// Save an edit on the V-Eco server. The form holds what one occurrence showed, so for the
/// wider scopes only the changes go to the series. Also returns the series as it was.
async fn send_update(
    client: &vietcal_client::Client,
    id: &str,
    scope: Scope,
    instance_key: Option<&str>,
    input: EventInput,
    partial: Option<EventInput>,
) -> Result<(ApiEvent, Option<ApiEvent>), vietcal_client::Error> {
    if let Some(shown) = partial {
        return send_partial(client, id, instance_key, &shown, input)
            .await
            .map(|current| (current, None));
    }
    let mut input = input;
    let mut series = None;
    if scope != Scope::This
        && let Some(key) = instance_key
    {
        let stored = client.event(id, None).await?;
        if stored.repeat.is_some() {
            let shown = client.event(id, Some(key)).await?;
            if let Some(merged) = series_input(&stored, shown, key, scope, &input) {
                input = merged;
            }
        }
        series = Some(stored);
    }
    let key = instance_key.filter(|_| scope != Scope::All);
    let current = client.update_event(id, scope, key, &input).await?;
    Ok((current, series))
}

/// Payload field holding what the grid showed, for an edit of an event never read.
const PARTIAL: &str = "partialShown";

fn partial_of(payload: &str) -> Option<EventInput> {
    let mut value: serde_json::Value = serde_json::from_str(payload).ok()?;
    serde_json::from_value(value.get_mut(PARTIAL)?.take()).ok()
}

/// Apply only what was changed to the event as the server holds it; on a series, to that
/// one occurrence.
async fn send_partial(
    client: &vietcal_client::Client,
    id: &str,
    instance_key: Option<&str>,
    shown: &EventInput,
    input: EventInput,
) -> Result<ApiEvent, vietcal_client::Error> {
    let stored = client.event(id, None).await?;
    let (target, scope, key) = match instance_key {
        Some(key) if stored.repeat.is_some() => {
            (client.event(id, Some(key)).await?, Scope::This, Some(key))
        }
        _ => (stored, Scope::All, None),
    };
    let merged = (|| {
        serde_json::from_value(vietcal_core::edit::occurrence_edit(
            &serde_json::to_value(event_to_input(&target)).ok()?,
            &serde_json::to_value(shown).ok()?,
            &serde_json::to_value(&input).ok()?,
        ))
        .ok()
    })();
    client
        .update_event(id, scope, key, &merged.unwrap_or(input))
        .await
}

fn series_input(
    series: &ApiEvent,
    mut shown: ApiEvent,
    key: &str,
    scope: Scope,
    input: &EventInput,
) -> Option<EventInput> {
    use vietcal_core::edit;
    shown.repeat.clone_from(&series.repeat);
    let shown = serde_json::to_value(event_to_input(&shown)).ok()?;
    let base = serde_json::to_value(event_to_input(series)).ok()?;
    let edited = serde_json::to_value(input).ok()?;
    let following = scope == Scope::Following;
    serde_json::from_value(edit::series_edit(&base, &shown, &edited, key, following).ok()?).ok()
}

const HELD_BY_QUEUE: &str =
    "Chuỗi này có thay đổi đang chờ đồng bộ. Hãy kết nối mạng rồi sửa tiếp.";

/// `when` moved by the difference between `old` and `new`, taking the length of `new`.
fn moved_like(when: &When, old: &When, new: &When) -> When {
    match (when, old, new) {
        (
            When::Timed { start, .. },
            When::Timed { start: from, .. },
            When::Timed { start: to, end },
        ) => {
            let start = *start + (*to - *from);
            When::Timed {
                start,
                end: start + (*end - *to),
            }
        }
        _ => {
            let date = |w: &When| match w {
                When::Timed { start, .. } => start.date(),
                When::AllDay { start_date, .. } => *start_date,
            };
            let days = date(when) + (date(new) - date(old));
            match new {
                When::Timed { start, end } => {
                    let start_at = days.and_time(start.time());
                    When::Timed {
                        start: start_at,
                        end: start_at + (*end - *start),
                    }
                }
                When::AllDay {
                    start_date,
                    end_date_exclusive,
                } => When::AllDay {
                    start_date: days,
                    end_date_exclusive: days + (*end_date_exclusive - *start_date),
                },
            }
        }
    }
}

fn kept_after_delete(occurrence: &str, scope: Scope, key: Option<&str>) -> bool {
    key.is_some_and(|key| match scope {
        Scope::This => occurrence != key,
        Scope::Following => occurrence < key,
        Scope::All => false,
    })
}

fn now_label() -> String {
    Local::now().format("%d/%m/%Y %H:%M").to_string()
}

fn map_calendar(c: vietcal_client::Calendar, current_user_id: &str) -> Calendar {
    let is_mine = c.owner_id == current_user_id && c.resource_id.is_none();
    Calendar {
        id: c.id,
        name: c.name,
        color: c.color,
        group: if is_mine {
            CalendarGroup::Mine
        } else {
            CalendarGroup::Other
        },
        visible: c.resource_id.is_none(),
        effective_role: match c.effective_role {
            vietcal_client::Permission::None => EffectiveRole::None,
            vietcal_client::Permission::Busy => EffectiveRole::Busy,
            vietcal_client::Permission::Details => EffectiveRole::Details,
            vietcal_client::Permission::Edit => EffectiveRole::Edit,
            vietcal_client::Permission::Manage => EffectiveRole::Manage,
        },
        owner_id: c.owner_id,
        resource_id: c.resource_id,
    }
}

pub(crate) fn map_occurrence(o: vietcal_client::Occurrence) -> Option<Occurrence> {
    let when = match o.when {
        vietcal_client::When::AllDay(a) => {
            let start_date = NaiveDate::parse_from_str(&a.start_date, "%Y-%m-%d").ok()?;
            let end_date_exclusive = NaiveDate::parse_from_str(&a.end_date, "%Y-%m-%d").ok()?;
            When::AllDay {
                start_date,
                end_date_exclusive,
            }
        }
        vietcal_client::When::Timed(t) => {
            let start = parse_api_datetime(&t.start)?;
            let end = parse_api_datetime(&t.end)?;
            When::Timed { start, end }
        }
    };
    Some(Occurrence {
        event_id: o.event_id,
        instance_key: o.instance_key,
        calendar_id: o.calendar_id,
        title: o.title,
        when,
        kind: match o.kind {
            vietcal_client::EventKind::Event => EventKind::Event,
            vietcal_client::EventKind::Focus => EventKind::Focus,
            vietcal_client::EventKind::OutOfOffice => EventKind::OutOfOffice,
        },
        busy: o.busy,
        is_invited: o.answer.is_some(),
        answer: match o.answer {
            Some(vietcal_client::Answer::Yes) => AttendeeAnswer::Yes,
            Some(vietcal_client::Answer::No) => AttendeeAnswer::No,
            Some(vietcal_client::Answer::Maybe) => AttendeeAnswer::Maybe,
            Some(vietcal_client::Answer::Pending) | None => AttendeeAnswer::Pending,
        },
        location: None,
    })
}

fn parse_api_datetime(raw: &str) -> Option<NaiveDateTime> {
    if let Ok(dt) = DateTime::parse_from_rfc3339(raw) {
        return Some(dt.with_timezone(&Local).naive_local());
    }
    NaiveDateTime::parse_from_str(raw, "%Y-%m-%dT%H:%M:%S").ok()
}

/// In-memory fixture matching `docs/ui-v2/week.html` and `docs/ui-v2/month.html`.
pub struct InMemoryFixtureSource {
    calendars: Vec<Calendar>,
    occurrences: Vec<Occurrence>,
    events: HashMap<String, ApiEvent>,
    fetched_events: VecDeque<(ApiEvent, Option<String>)>,
    mutations: VecDeque<MutationOutcome>,
    next_id: usize,
    people: Vec<User>,
    groups: Vec<Group>,
    departments: Vec<Department>,
    contacts: Vec<Contact>,
    resources: Vec<Resource>,
    attendees: HashMap<String, Vec<Attendee>>,
    rsvps: HashMap<String, Invitation>,
    rsvp_feedback: VecDeque<Result<String, String>>,
    pending_invitations: Vec<PendingInvitation>,
    overlays: Vec<PersonOverlay>,
    availability_results: HashMap<String, Result<Vec<Busy>, String>>,
    suggestions_result: Option<Result<Vec<Range>, String>>,
    ics_export_result: Option<Result<(String, String), String>>,
    ics_import_result: Option<Result<ImportResult, String>>,
    contact_feedback: VecDeque<Result<String, String>>,
    subscriptions: Vec<CalendarSubscription>,
    subscription_feedback: Option<Result<String, String>>,
    timetable_import_result: Option<Result<TimetableImportResult, String>>,
    grants: HashMap<String, Vec<Grant>>,
    grants_feedback: Option<Result<String, String>>,
    store: Option<OfflineStore>,
}

impl InMemoryFixtureSource {
    pub fn new(today: NaiveDate) -> Self {
        let calendars = vec![
            Calendar {
                id: "cal-me".into(),
                name: "Nguyễn Minh An".into(),
                color: "#0f6e5c".into(),
                group: CalendarGroup::Mine,
                visible: true,
                effective_role: EffectiveRole::Manage,
                owner_id: "user-me".into(),
                resource_id: None,
            },
            Calendar {
                id: "cal-team".into(),
                name: "Nhóm Sản phẩm".into(),
                color: "#4b55b8".into(),
                group: CalendarGroup::Mine,
                visible: true,
                effective_role: EffectiveRole::Edit,
                owner_id: "user-me".into(),
                resource_id: None,
            },
            Calendar {
                id: "cal-home".into(),
                name: "Gia đình".into(),
                color: "#a8501f".into(),
                group: CalendarGroup::Mine,
                visible: true,
                effective_role: EffectiveRole::Manage,
                owner_id: "user-me".into(),
                resource_id: None,
            },
            Calendar {
                id: "cal-hol".into(),
                name: "Ngày lễ Việt Nam".into(),
                color: "#5d6b1c".into(),
                group: CalendarGroup::Other,
                visible: true,
                effective_role: EffectiveRole::Details,
                owner_id: "org".into(),
                resource_id: None,
            },
            Calendar {
                id: "cal-room-sen".into(),
                name: "Phòng Sen".into(),
                color: "#1d6a96".into(),
                group: CalendarGroup::Other,
                visible: false,
                effective_role: EffectiveRole::Busy,
                owner_id: "org".into(),
                resource_id: Some("room-sen".into()),
            },
        ];

        let mut occurrences = Vec::new();
        let dec9 = NaiveDate::from_ymd_opt(2026, 12, 9).unwrap();
        let dec_monday = NaiveDate::from_ymd_opt(2026, 12, 7).unwrap();
        Self::push_week_events(&mut occurrences, dec_monday, "dec2026");
        Self::push_month_extras(&mut occurrences);

        // If running live on a different date, also populate the current week so views stay rich.
        let current_monday = today - Duration::days(today.weekday().num_days_from_monday() as i64);
        if current_monday != dec_monday && (today - dec9).num_days().abs() > 14 {
            Self::push_week_events(&mut occurrences, current_monday, "cur");
        }

        // Mark `dec2026-w2` ("Demo sprint") as an invited event for D3 fixture tests.
        if let Some(demo) = occurrences.iter_mut().find(|o| o.event_id == "dec2026-w2") {
            demo.is_invited = true;
            demo.answer = AttendeeAnswer::Pending;
        }

        let mut events = HashMap::new();
        for occ in &occurrences {
            events
                .entry(occ.event_id.clone())
                .or_insert_with(|| occurrence_to_fallback_event(occ));
        }
        if let Some(standup) = events.get_mut("dec2026-m1") {
            standup.repeat = Some(Repeat::SolarRule(SolarRule {
                rrule: "FREQ=WEEKLY;BYDAY=MO,FR".to_string(),
            }));
        }
        if let Some(demo) = events.get_mut("dec2026-w2") {
            demo.guests = vec![
                vietcal_client::Guest {
                    email: "ha@vietcalendar.local".into(),
                    name: Some("Trần Thu Hà".into()),
                },
                vietcal_client::Guest {
                    email: "minh@vietcalendar.local".into(),
                    name: Some("Lê Quang Minh".into()),
                },
                vietcal_client::Guest {
                    email: "linh@vietcalendar.local".into(),
                    name: Some("Phạm Ngọc Linh".into()),
                },
            ];
            demo.resource_ids = vec!["room-sen".into()];
            demo.description = Some("Trình diễn tính năng của sprint 24.".into());
        }

        let mut people = vec![
            User {
                id: "u-ha".into(),
                name: "Trần Thu Hà".into(),
                email: "ha@vietcalendar.local".into(),
                org_role: vietcal_client::OrgRole::Member,
                department_id: Some("dept-sp".into()),
            },
            User {
                id: "u-minh".into(),
                name: "Lê Quang Minh".into(),
                email: "minh@vietcalendar.local".into(),
                org_role: vietcal_client::OrgRole::Member,
                department_id: Some("dept-kt".into()),
            },
            User {
                id: "u-linh".into(),
                name: "Phạm Ngọc Linh".into(),
                email: "linh@vietcalendar.local".into(),
                org_role: vietcal_client::OrgRole::Member,
                department_id: Some("dept-sp".into()),
            },
            User {
                id: "u-tuan".into(),
                name: "Hoàng Anh Tuấn".into(),
                email: "tuan@vietcalendar.local".into(),
                org_role: vietcal_client::OrgRole::Member,
                department_id: Some("dept-kt".into()),
            },
        ];
        people.sort_by(|a, b| {
            vietcal_core::vietnamese::compare_vietnamese_name(&a.name, &b.name)
                .then_with(|| a.id.cmp(&b.id))
        });
        let groups = vec![Group {
            id: "grp-sp".into(),
            name: "Nhóm Sản phẩm".into(),
            member_ids: vec!["u-ha".into(), "u-linh".into()],
        }];
        let departments = vec![
            Department {
                id: "dept-sp".into(),
                name: "Sản phẩm".into(),
            },
            Department {
                id: "dept-kt".into(),
                name: "Kỹ thuật".into(),
            },
        ];
        let contacts = vec![Contact {
            id: "ct-1".into(),
            name: "Đối tác Bảo Châu".into(),
            email: "chau@partner.vn".into(),
            birthday_month: Some(8),
            birthday_day: Some(15),
            birthday_year: Some(1995),
            birthday_calendar: Some(BirthdayCalendar::Lunar),
            birthday_leap_month: Some(false),
        }];
        let resources = vec![
            Resource {
                id: "room-sen".into(),
                calendar_id: "cal-room-sen".into(),
                name: "Phòng Sen".into(),
                kind: vietcal_client::ResourceKind::Room,
                capacity: 8,
                floor: "Tầng 3".into(),
                equipment: vec!["TV 65\"".into(), "Bảng trắng".into()],
            },
            Resource {
                id: "room-truc".into(),
                calendar_id: "cal-room-truc".into(),
                name: "Phòng Trúc".into(),
                kind: vietcal_client::ResourceKind::Room,
                capacity: 14,
                floor: "Tầng 4".into(),
                equipment: vec!["Máy chiếu".into(), "Hội nghị truyền hình".into()],
            },
        ];

        let mut attendees = HashMap::new();
        attendees.insert(
            "dec2026-w2".to_string(),
            vec![
                Attendee {
                    email: "ha@vietcalendar.local".into(),
                    answer: vietcal_client::Answer::Yes,
                    note: String::new(),
                    proposal: None,
                },
                Attendee {
                    email: "minh@vietcalendar.local".into(),
                    answer: vietcal_client::Answer::Yes,
                    note: "Tham gia đúng giờ".into(),
                    proposal: None,
                },
                Attendee {
                    email: "linh@vietcalendar.local".into(),
                    answer: vietcal_client::Answer::Pending,
                    note: String::new(),
                    proposal: None,
                },
            ],
        );

        let mut rsvps = HashMap::new();
        rsvps.insert(
            "dec2026-w2".to_string(),
            Invitation {
                organizer: "Trần Thu Hà".into(),
                location: Some("Phòng Sen, tầng 3".into()),
                proposal: None,
                title: "Demo sprint".into(),
                when: events["dec2026-w2"].when.clone(),
                answer: vietcal_client::Answer::Pending,
                note: String::new(),
            },
        );

        Self {
            calendars,
            occurrences,
            events,
            fetched_events: VecDeque::new(),
            mutations: VecDeque::new(),
            next_id: 1,
            people,
            groups,
            departments,
            contacts,
            resources,
            attendees,
            rsvps,
            rsvp_feedback: VecDeque::new(),
            pending_invitations: Vec::new(),
            overlays: Vec::new(),
            availability_results: HashMap::new(),
            suggestions_result: None,
            ics_export_result: None,
            ics_import_result: None,
            contact_feedback: VecDeque::new(),
            subscriptions: Vec::new(),
            subscription_feedback: None,
            timetable_import_result: None,
            grants: HashMap::new(),
            grants_feedback: None,
            store: OfflineStore::open_in_memory().ok(),
        }
    }

    pub fn push_pending_invitation(&mut self, inv: PendingInvitation) {
        self.pending_invitations.push(inv);
    }

    fn timed(
        id: &str,
        cal: &str,
        title: &str,
        day: NaiveDate,
        start_hm: (u32, u32),
        end_hm: (u32, u32),
        location: Option<&str>,
    ) -> Occurrence {
        let start = NaiveDateTime::new(
            day,
            NaiveTime::from_hms_opt(start_hm.0, start_hm.1, 0).unwrap(),
        );
        let end = NaiveDateTime::new(day, NaiveTime::from_hms_opt(end_hm.0, end_hm.1, 0).unwrap());
        Occurrence {
            event_id: id.into(),
            instance_key: format!("{id}:{day}"),
            calendar_id: cal.into(),
            title: title.into(),
            when: When::Timed { start, end },
            kind: EventKind::Event,
            busy: true,
            answer: AttendeeAnswer::Yes,
            is_invited: false,
            location: location.map(str::to_string),
        }
    }

    fn allday(id: &str, cal: &str, title: &str, start: NaiveDate, days: i64) -> Occurrence {
        Occurrence {
            event_id: id.into(),
            instance_key: format!("{id}:{start}"),
            calendar_id: cal.into(),
            title: title.into(),
            when: When::AllDay {
                start_date: start,
                end_date_exclusive: start + Duration::days(days),
            },
            kind: EventKind::Event,
            busy: false,
            answer: AttendeeAnswer::Yes,
            is_invited: false,
            location: None,
        }
    }

    fn push_week_events(out: &mut Vec<Occurrence>, mon: NaiveDate, prefix: &str) {
        let tue = mon + Duration::days(1);
        let wed = mon + Duration::days(2);
        let thu = mon + Duration::days(3);
        let fri = mon + Duration::days(4);
        let sat = mon + Duration::days(5);
        let sun = mon + Duration::days(6);

        // All-day strip
        out.push(Self::allday(
            &format!("{prefix}-ad1"),
            "cal-home",
            "Cúng mùng 1",
            wed,
            1,
        ));
        out.push(Self::allday(
            &format!("{prefix}-ad2"),
            "cal-team",
            "Hội thảo UX",
            thu,
            2,
        ));
        out.push(Self::allday(
            &format!("{prefix}-ad3"),
            "cal-home",
            "Về quê Nam Định",
            sat,
            2,
        ));

        // Monday
        out.push(Self::timed(
            &format!("{prefix}-m1"),
            "cal-team",
            "Họp giao ban",
            mon,
            (9, 0),
            (10, 0),
            Some("Phòng Sen"),
        ));
        out.push(Self::timed(
            &format!("{prefix}-m2"),
            "cal-me",
            "Duyệt thiết kế",
            mon,
            (14, 0),
            (15, 30),
            None,
        ));

        // Tuesday
        out.push(Self::timed(
            &format!("{prefix}-t1"),
            "cal-team",
            "Lập kế hoạch quý",
            tue,
            (10, 0),
            (11, 30),
            Some("Phòng Sen"),
        ));
        out.push(Self::timed(
            &format!("{prefix}-t2"),
            "cal-home",
            "Ăn trưa với Chi",
            tue,
            (12, 0),
            (13, 0),
            Some("Phố Huế"),
        ));

        // Wednesday (today in mockup: 09/12/2026)
        out.push(Self::timed(
            &format!("{prefix}-w1"),
            "cal-team",
            "Họp nhanh",
            wed,
            (9, 0),
            (9, 30),
            None,
        ));
        out.push(Self::timed(
            &format!("{prefix}-w2"),
            "cal-team",
            "Demo sprint",
            wed,
            (10, 0),
            (11, 0),
            Some("Google Meet"),
        ));
        out.push(Self::timed(
            &format!("{prefix}-w3"),
            "cal-me",
            "Gọi đối tác An Phát",
            wed,
            (15, 0),
            (16, 0),
            None,
        ));

        // Thursday
        out.push(Self::timed(
            &format!("{prefix}-th1"),
            "cal-me",
            "Phỏng vấn ứng viên",
            thu,
            (8, 30),
            (10, 0),
            Some("Phòng Sen"),
        ));
        out.push(Self::timed(
            &format!("{prefix}-th2"),
            "cal-me",
            "Thời gian tập trung",
            thu,
            (14, 0),
            (17, 0),
            None,
        ));

        // Friday (with overlapping events!)
        out.push(Self::timed(
            &format!("{prefix}-f1"),
            "cal-team",
            "Họp giao ban",
            fri,
            (9, 0),
            (10, 0),
            None,
        ));
        out.push(Self::timed(
            &format!("{prefix}-f2"),
            "cal-me",
            "Rà soát ngân sách",
            fri,
            (10, 0),
            (11, 0),
            None,
        ));
        out.push(Self::timed(
            &format!("{prefix}-f3"),
            "cal-me",
            "Hỗ trợ khách hàng",
            fri,
            (10, 30),
            (11, 30),
            None,
        ));
        out.push(Self::timed(
            &format!("{prefix}-f4"),
            "cal-home",
            "Đón con",
            fri,
            (17, 30),
            (18, 30),
            None,
        ));

        // Saturday & Sunday
        out.push(Self::timed(
            &format!("{prefix}-s1"),
            "cal-home",
            "Lớp bơi của Bống",
            sat,
            (8, 0),
            (9, 30),
            None,
        ));
        out.push(Self::timed(
            &format!("{prefix}-su1"),
            "cal-home",
            "Ăn tối cả nhà",
            sun,
            (18, 0),
            (20, 0),
            None,
        ));
    }

    fn push_month_extras(out: &mut Vec<Occurrence>) {
        let d = |y, m, day| NaiveDate::from_ymd_opt(y, m, day).unwrap();

        // Early Dec 2026
        out.push(Self::timed(
            "dec-30",
            "cal-team",
            "Họp giao ban",
            d(2026, 11, 30),
            (9, 0),
            (10, 0),
            None,
        ));
        out.push(Self::timed(
            "dec-1a",
            "cal-me",
            "Duyệt thiết kế",
            d(2026, 12, 1),
            (10, 0),
            (11, 0),
            None,
        ));
        out.push(Self::timed(
            "dec-1b",
            "cal-team",
            "Lập kế hoạch quý",
            d(2026, 12, 1),
            (14, 0),
            (15, 30),
            None,
        ));
        out.push(Self::timed(
            "dec-2",
            "cal-me",
            "Gọi khách hàng",
            d(2026, 12, 2),
            (14, 0),
            (15, 0),
            None,
        ));
        out.push(Self::timed(
            "dec-3",
            "cal-home",
            "Ăn trưa với Chi",
            d(2026, 12, 3),
            (12, 0),
            (13, 0),
            None,
        ));
        out.push(Self::timed(
            "dec-4a",
            "cal-team",
            "Demo sprint",
            d(2026, 12, 4),
            (10, 0),
            (11, 0),
            None,
        ));
        out.push(Self::timed(
            "dec-4b",
            "cal-me",
            "Thời gian tập trung",
            d(2026, 12, 4),
            (14, 0),
            (16, 0),
            None,
        ));

        // Extra items on Fri Dec 11 to trigger "+N mục khác" in Month view
        out.push(Self::timed(
            "dec-11-extra1",
            "cal-me",
            "Họp báo cáo tuần",
            d(2026, 12, 11),
            (15, 0),
            (15, 30),
            None,
        ));
        out.push(Self::timed(
            "dec-11-extra2",
            "cal-room-sen",
            "Đặt phòng Sen",
            d(2026, 12, 11),
            (16, 0),
            (17, 0),
            None,
        ));

        // Mid & Late Dec 2026
        for day in [14, 21, 28] {
            out.push(Self::timed(
                &format!("dec-gb-{day}"),
                "cal-team",
                "Họp giao ban",
                d(2026, 12, day),
                (9, 0),
                (10, 0),
                None,
            ));
        }
        out.push(Self::timed(
            "dec-16",
            "cal-team",
            "Demo sprint",
            d(2026, 12, 16),
            (10, 0),
            (11, 0),
            None,
        ));
        out.push(Self::timed(
            "dec-18a",
            "cal-team",
            "Họp giao ban",
            d(2026, 12, 18),
            (9, 0),
            (10, 0),
            None,
        ));
        out.push(Self::timed(
            "dec-18b",
            "cal-team",
            "Tiệc cuối năm",
            d(2026, 12, 18),
            (18, 30),
            (21, 0),
            Some("Quận 1"),
        ));
        out.push(Self::allday(
            "dec-23",
            "cal-home",
            "Cúng rằm",
            d(2026, 12, 23),
            1,
        ));
        out.push(Self::allday(
            "dec-25",
            "cal-me",
            "Liên hoan Giáng sinh",
            d(2026, 12, 25),
            1,
        ));
        out.push(Self::allday(
            "dec-31",
            "cal-team",
            "Chốt sổ năm",
            d(2026, 12, 31),
            1,
        ));
        out.push(Self::allday(
            "jan-1",
            "cal-hol",
            "Tết Dương lịch",
            d(2027, 1, 1),
            1,
        ));
    }
}

impl CalendarSource for InMemoryFixtureSource {
    fn list_calendars(&self) -> Vec<Calendar> {
        self.calendars.clone()
    }

    fn list_occurrences(&self, start: NaiveDate, end: NaiveDate) -> Vec<Occurrence> {
        let mut out: Vec<Occurrence> = self
            .occurrences
            .iter()
            .filter(|o| o.intersects_dates(start, end))
            .cloned()
            .collect();
        out.extend(project_contact_birthdays(&self.contacts, start, end));
        out
    }

    fn get_cached_event(&self, event_id: &str) -> Option<ApiEvent> {
        self.events.get(event_id).cloned()
    }

    fn fetch_event(&mut self, event_id: &str, instance_key: Option<&str>, _ctx: &egui::Context) {
        if let Some(ev) = self.events.get(event_id).cloned() {
            let key = instance_key.map(str::to_string);
            self.fetched_events.push_back((ev, key));
        }
    }

    fn take_fetched_event(&mut self) -> Option<(ApiEvent, Option<String>)> {
        self.fetched_events.pop_front()
    }

    fn create_event(&mut self, input: EventInput, _ctx: &egui::Context) {
        let id = format!("local-ev-{}", self.next_id);
        self.next_id += 1;
        let ev = ApiEvent {
            id: id.clone(),
            calendar_id: input.calendar_id,
            title: input.title,
            when: input.when,
            kind: input.kind,
            busy: input.busy,
            guests: input.guests,
            resource_ids: input.resource_ids,
            reminders: input.reminders,
            repeat: input.repeat,
            description: input.description,
            location: input.location,
            meeting_url: input.meeting_url,
        };
        if let Some(occ) = event_to_occurrence(&ev, &id) {
            self.occurrences.push(occ);
        }
        self.events.insert(id.clone(), ev.clone());
        if let Some(store) = &self.store {
            let _ = store.record_history(&id, "Hiện tại", "Tạo mới", &ev);
        }
        self.mutations
            .push_back(MutationOutcome::Created(Box::new(ev)));
    }

    fn update_event(
        &mut self,
        event_id: &str,
        scope: Scope,
        instance_key: Option<&str>,
        input: EventInput,
        previous: Option<ApiEvent>,
        _ctx: &egui::Context,
    ) {
        let prev = previous.or_else(|| self.events.get(event_id).cloned());
        if let Some(store) = &self.store
            && let Some(p) = &prev
            && store.list_history(event_id).is_empty()
        {
            let _ = store.record_history(event_id, "Bản gốc", "Trước chỉnh sửa", p);
        }
        let updated = ApiEvent {
            id: event_id.to_string(),
            calendar_id: input.calendar_id,
            title: input.title,
            when: input.when,
            kind: input.kind,
            busy: input.busy,
            guests: input.guests,
            resource_ids: input.resource_ids,
            reminders: input.reminders,
            repeat: input.repeat,
            description: input.description,
            location: input.location,
            meeting_url: input.meeting_url,
        };
        self.events.insert(event_id.to_string(), updated.clone());
        if let Some(store) = &self.store {
            let _ = store.record_history(event_id, "Cập nhật", "Chỉnh sửa", &updated);
        }

        let target_date = instance_key
            .and_then(|k| k.rsplit(':').next())
            .and_then(|d| NaiveDate::parse_from_str(d, "%Y-%m-%d").ok());

        for occ in &mut self.occurrences {
            if occ.event_id != event_id {
                continue;
            }
            let matches = match scope {
                Scope::All => true,
                Scope::This => instance_key.is_none_or(|k| occ.instance_key == k),
                Scope::Following => match (target_date, occ_start_date(&occ.when)) {
                    (Some(td), Some(od)) => od >= td,
                    _ => true,
                },
            };
            if matches {
                occ.calendar_id = updated.calendar_id.clone();
                occ.title = updated.title.clone();
                occ.kind = map_kind(updated.kind);
                occ.busy = updated.busy;
                occ.location = updated.location.clone();
                if (scope == Scope::All || instance_key.is_none_or(|k| occ.instance_key == k))
                    && let Some(new_occ) = event_to_occurrence(&updated, &occ.instance_key)
                {
                    occ.when = new_occ.when;
                }
            }
        }
        self.mutations.push_back(MutationOutcome::Updated {
            scope,
            instance_key: None,
            restore: None,
            previous: prev.map(Box::new),
            current: Box::new(updated),
        });
    }

    fn delete_event(
        &mut self,
        event_id: &str,
        scope: Scope,
        instance_key: Option<&str>,
        previous: Option<ApiEvent>,
        _ctx: &egui::Context,
    ) {
        let prev = previous.or_else(|| self.events.get(event_id).cloned());
        let target_date = instance_key
            .and_then(|k| k.rsplit(':').next())
            .and_then(|d| NaiveDate::parse_from_str(d, "%Y-%m-%d").ok());

        self.occurrences.retain(|occ| {
            if occ.event_id != event_id {
                return true;
            }
            match scope {
                Scope::All => false,
                Scope::This => instance_key.is_some_and(|k| occ.instance_key != k),
                Scope::Following => match (target_date, occ_start_date(&occ.when)) {
                    (Some(td), Some(od)) => od < td,
                    _ => false,
                },
            }
        });
        if scope == Scope::All {
            self.events.remove(event_id);
        }
        self.mutations.push_back(MutationOutcome::Deleted {
            scope,
            restore: None,
            event_id: event_id.to_string(),
            previous: prev.map(Box::new),
        });
    }

    fn take_mutation(&mut self) -> Option<MutationOutcome> {
        self.mutations.pop_front()
    }

    fn directory_people(&self) -> &[User] {
        &self.people
    }
    fn directory_groups(&self) -> &[Group] {
        &self.groups
    }
    fn directory_departments(&self) -> &[Department] {
        &self.departments
    }
    fn contacts(&self) -> &[Contact] {
        &self.contacts
    }
    fn create_contact(&mut self, input: ContactInput, _ctx: &egui::Context) {
        let id = format!("ct-{}", self.next_id);
        self.next_id += 1;
        self.contacts.push(Contact {
            id,
            name: input.name,
            email: input.email,
            birthday_month: input.birthday_month,
            birthday_day: input.birthday_day,
            birthday_year: input.birthday_year,
            birthday_calendar: input.birthday_calendar,
            birthday_leap_month: input.birthday_leap_month,
        });
        self.contact_feedback
            .push_back(Ok("Đã lưu liên hệ.".to_string()));
    }
    fn update_contact(&mut self, id: &str, input: ContactInput, _ctx: &egui::Context) {
        if let Some(c) = self.contacts.iter_mut().find(|c| c.id == id) {
            c.name = input.name;
            c.email = input.email;
            c.birthday_month = input.birthday_month;
            c.birthday_day = input.birthday_day;
            c.birthday_year = input.birthday_year;
            c.birthday_calendar = input.birthday_calendar;
            c.birthday_leap_month = input.birthday_leap_month;
            self.contact_feedback
                .push_back(Ok("Đã lưu liên hệ.".to_string()));
        }
    }
    fn delete_contact(&mut self, id: &str, _ctx: &egui::Context) {
        self.contacts.retain(|c| c.id != id);
        self.contact_feedback
            .push_back(Ok("Đã xóa liên hệ.".to_string()));
    }
    fn take_contact_feedback(&mut self) -> Option<Result<String, String>> {
        self.contact_feedback.pop_front()
    }
    fn resources(&self) -> &[Resource] {
        &self.resources
    }
    fn fetch_attendees(&mut self, event_id: &str, _ctx: &egui::Context) {
        if !self.attendees.contains_key(event_id)
            && let Some(ev) = self.events.get(event_id)
        {
            let list = ev
                .guests
                .iter()
                .map(|g| Attendee {
                    email: g.email.clone(),
                    answer: vietcal_client::Answer::Pending,
                    note: String::new(),
                    proposal: None,
                })
                .collect();
            self.attendees.insert(event_id.to_string(), list);
        }
    }
    fn get_attendees(&self, event_id: &str) -> Option<&[Attendee]> {
        self.attendees.get(event_id).map(Vec::as_slice)
    }
    fn get_rsvp(&self, event_id: &str) -> Option<&Invitation> {
        self.rsvps.get(event_id)
    }
    fn respond_rsvp(&mut self, event_id: &str, response: Response, _ctx: &egui::Context) {
        let answer = match response.answer {
            vietcal_client::Reply::Yes => AttendeeAnswer::Yes,
            vietcal_client::Reply::No => AttendeeAnswer::No,
            vietcal_client::Reply::Maybe => AttendeeAnswer::Maybe,
        };
        let api_answer = match response.answer {
            vietcal_client::Reply::Yes => vietcal_client::Answer::Yes,
            vietcal_client::Reply::No => vietcal_client::Answer::No,
            vietcal_client::Reply::Maybe => vietcal_client::Answer::Maybe,
        };
        for occ in &mut self.occurrences {
            if occ.event_id == event_id {
                occ.answer = answer;
            }
        }
        if let Some(inv) = self.rsvps.get_mut(event_id) {
            inv.answer = api_answer;
            inv.note = response.note;
        }
        let msg = match response.answer {
            vietcal_client::Reply::Yes => "Đã trả lời: Có",
            vietcal_client::Reply::No => "Đã trả lời: Không",
            vietcal_client::Reply::Maybe => "Đã trả lời: Có thể",
        };
        self.rsvp_feedback.push_back(Ok(msg.to_string()));
    }
    fn propose_time(&mut self, event_id: &str, proposal: ApiTimed, _ctx: &egui::Context) {
        if let Some(inv) = self.rsvps.get_mut(event_id) {
            inv.proposal = Some(proposal);
        }
        self.rsvp_feedback
            .push_back(Ok("Đã gửi đề xuất thời gian khác.".to_string()));
    }
    fn take_rsvp_feedback(&mut self) -> Option<Result<String, String>> {
        self.rsvp_feedback.pop_front()
    }
    fn list_invitations(&self) -> Vec<Occurrence> {
        self.occurrences
            .iter()
            .filter(|o| o.is_invited)
            .cloned()
            .collect()
    }
    fn list_pending_invitations(&self) -> &[PendingInvitation] {
        &self.pending_invitations
    }
    fn approve_pending_invitation(
        &mut self,
        event_id: &str,
        trust_sender: bool,
        _ctx: &egui::Context,
    ) {
        if let Some(pos) = self
            .pending_invitations
            .iter()
            .position(|p| p.event_id == event_id)
        {
            let inv = self.pending_invitations.remove(pos);
            let when = match inv.when {
                ApiWhen::AllDay(d) => When::AllDay {
                    start_date: NaiveDate::parse_from_str(&d.start_date, "%Y-%m-%d")
                        .unwrap_or_else(|_| Local::now().date_naive()),
                    end_date_exclusive: NaiveDate::parse_from_str(&d.end_date, "%Y-%m-%d")
                        .unwrap_or_else(|_| Local::now().date_naive()),
                },
                ApiWhen::Timed(t) => When::Timed {
                    start: parse_api_datetime(&t.start)
                        .unwrap_or_else(|| Local::now().naive_local()),
                    end: parse_api_datetime(&t.end).unwrap_or_else(|| Local::now().naive_local()),
                },
            };
            let calendar_id = self
                .calendars
                .first()
                .map(|c| c.id.clone())
                .unwrap_or_else(|| "work".into());
            self.occurrences.push(Occurrence {
                event_id: inv.event_id,
                instance_key: "fixture".into(),
                calendar_id,
                title: inv.title,
                kind: EventKind::Event,
                busy: true,
                when,
                answer: AttendeeAnswer::Pending,
                is_invited: true,
                location: inv.location,
            });
            let msg = if trust_sender {
                "Đã duyệt lời mời và tin cậy người gửi"
            } else {
                "Đã duyệt lời mời vào lịch"
            };
            self.rsvp_feedback.push_back(Ok(msg.to_string()));
        }
    }
    fn reject_pending_invitation(&mut self, event_id: &str, _ctx: &egui::Context) {
        self.pending_invitations.retain(|p| p.event_id != event_id);
        self.rsvp_feedback
            .push_back(Ok("Đã từ chối lời mời".to_string()));
    }
    fn fetch_overlays(
        &mut self,
        people: &[FollowedPerson],
        start: NaiveDate,
        end: NaiveDate,
        with_busy: bool,
        _ctx: &egui::Context,
    ) {
        let dec9 = NaiveDate::from_ymd_opt(2026, 12, 9).unwrap();
        let mut out = Vec::new();
        for p in people.iter().filter(|p| p.shown) {
            let (access, events, busy) = match p.id.as_str() {
                "u-ha" => {
                    let evs = if dec9 >= start && dec9 <= end {
                        vec![Self::timed(
                            "overlay-ha-1",
                            "cal-ha",
                            "Họp khách hàng",
                            dec9,
                            (13, 30),
                            (15, 0),
                            Some("Phòng Trúc"),
                        )]
                    } else {
                        Vec::new()
                    };
                    (PersonAccess::Details, evs, Vec::new())
                }
                "u-minh" => {
                    let b = if with_busy && dec9 >= start && dec9 <= end {
                        vec![(
                            dec9.and_hms_opt(10, 0, 0).unwrap(),
                            dec9.and_hms_opt(11, 30, 0).unwrap(),
                        )]
                    } else {
                        Vec::new()
                    };
                    (PersonAccess::Busy, Vec::new(), b)
                }
                _ => {
                    let b = if with_busy && dec9 >= start && dec9 <= end {
                        vec![(
                            dec9.and_hms_opt(14, 0, 0).unwrap(),
                            dec9.and_hms_opt(15, 0, 0).unwrap(),
                        )]
                    } else {
                        Vec::new()
                    };
                    (PersonAccess::Busy, Vec::new(), b)
                }
            };
            out.push(PersonOverlay {
                person: p.clone(),
                access,
                events,
                busy,
            });
        }
        self.overlays = out;
    }
    fn get_overlays(&self) -> &[PersonOverlay] {
        &self.overlays
    }
    fn check_availability(&mut self, input: AvailabilityInput, tag: String, _ctx: &egui::Context) {
        let mut busy_list = Vec::new();
        for rid in &input.resource_ids {
            let mut intervals = Vec::new();
            for ev in self.events.values() {
                if ev.resource_ids.contains(rid)
                    && let ApiWhen::Timed(t) = &ev.when
                {
                    intervals.push(Range {
                        start: t.start.clone(),
                        end: t.end.clone(),
                    });
                }
            }
            if !intervals.is_empty() {
                busy_list.push(Busy {
                    subject_id: rid.clone(),
                    intervals,
                });
            }
        }
        self.availability_results.insert(tag, Ok(busy_list));
    }
    fn take_availability(&mut self, tag: &str) -> Option<Result<Vec<Busy>, String>> {
        self.availability_results.remove(tag)
    }
    fn fetch_suggestions(&mut self, input: AvailabilityInput, _ctx: &egui::Context) {
        let start = parse_api_datetime(&input.range.start).unwrap_or_else(|| {
            NaiveDate::from_ymd_opt(2026, 12, 9)
                .unwrap()
                .and_hms_opt(9, 0, 0)
                .unwrap()
        });
        let dur = Duration::minutes(input.duration_minutes.max(15));
        let day = start.date();
        let slot1_s = day.and_hms_opt(15, 0, 0).unwrap();
        let slot2_s = (day + Duration::days(1)).and_hms_opt(9, 30, 0).unwrap();
        let slots = vec![
            Range {
                start: format_local_rfc3339(slot1_s),
                end: format_local_rfc3339(slot1_s + dur),
            },
            Range {
                start: format_local_rfc3339(slot2_s),
                end: format_local_rfc3339(slot2_s + dur),
            },
        ];
        self.suggestions_result = Some(Ok(slots));
    }
    fn take_suggestions(&mut self) -> Option<Result<Vec<Range>, String>> {
        self.suggestions_result.take()
    }

    fn fetch_calendar_grants(&mut self, calendar_id: &str, _ctx: &egui::Context) {
        self.grants.entry(calendar_id.to_string()).or_default();
    }
    fn get_calendar_grants(&self, calendar_id: &str) -> Option<Result<&[Grant], &str>> {
        self.grants.get(calendar_id).map(|g| Ok(g.as_slice()))
    }
    fn update_calendar_grants(
        &mut self,
        calendar_id: &str,
        grants: Vec<Grant>,
        _ctx: &egui::Context,
    ) {
        self.grants.insert(calendar_id.to_string(), grants);
        self.grants_feedback = Some(Ok("Đã lưu quyền chia sẻ lịch.".to_string()));
    }
    fn take_grants_feedback(&mut self) -> Option<Result<String, String>> {
        self.grants_feedback.take()
    }
    fn export_ics(&mut self, calendar_id: &str, _ctx: &egui::Context) {
        let mut exports = Vec::new();
        for ev in self.events.values() {
            if ev.calendar_id != calendar_id {
                continue;
            }
            if let Ok(body) = serde_json::to_value(ev) {
                exports.push(vietcal_core::ics::ExportEvent {
                    uid: format!("{}@vietcalendar.local", ev.id),
                    sequence: 0,
                    body,
                    stop: None,
                    exceptions: Vec::new(),
                });
            }
        }
        let res = vietcal_core::ics::serialize(&exports, 1_796_800_000_000)
            .map(|ics| (calendar_id.to_string(), ics))
            .map_err(|e| e.to_string());
        self.ics_export_result = Some(res);
    }
    fn take_ics_export(&mut self) -> Option<Result<(String, String), String>> {
        self.ics_export_result.take()
    }
    fn import_ics(&mut self, calendar_id: &str, source: String, _ctx: &egui::Context) {
        let mut seq = self.next_id;
        let res = vietcal_core::ics::parse_import(&source, calendar_id, "Asia/Ho_Chi_Minh", || {
            let id = format!("ics-imp-{seq}");
            seq += 1;
            id
        })
        .map_err(|e| e.to_string())
        .map(|items| {
            let mut created = 0i64;
            let mut skipped = 0i64;
            for (_uid, body, _ex) in items {
                if let Ok(mut input) = serde_json::from_value::<EventInput>(body) {
                    input.calendar_id = calendar_id.to_string();
                    let id = format!("ics-{}", self.next_id);
                    self.next_id += 1;
                    let ev = ApiEvent {
                        id: id.clone(),
                        calendar_id: input.calendar_id,
                        title: input.title,
                        when: input.when,
                        kind: input.kind,
                        busy: input.busy,
                        guests: input.guests,
                        resource_ids: input.resource_ids,
                        reminders: input.reminders,
                        repeat: input.repeat,
                        description: input.description,
                        location: input.location,
                        meeting_url: input.meeting_url,
                    };
                    if let Some(occ) = event_to_occurrence(&ev, &format!("{id}:0")) {
                        self.occurrences.push(occ);
                    }
                    self.events.insert(id, ev);
                    created += 1;
                } else {
                    skipped += 1;
                }
            }
            self.next_id = seq;
            ImportResult { created, skipped }
        });
        self.ics_import_result = Some(res);
    }
    fn take_ics_import(&mut self) -> Option<Result<ImportResult, String>> {
        self.ics_import_result.take()
    }
    fn subscriptions(&self) -> &[CalendarSubscription] {
        &self.subscriptions
    }
    fn create_subscription(&mut self, input: CalendarSubscriptionInput, _ctx: &egui::Context) {
        if let Err(e) = vietcal_core::meeting::validate_meeting_url(&input.url) {
            self.subscription_feedback = Some(Err(e.to_string()));
            return;
        }
        let id = format!("sub-{}", self.next_id);
        self.next_id += 1;
        let color = input.color.unwrap_or_else(|| "#2b6cb0".to_string());
        self.calendars.push(Calendar {
            id: id.clone(),
            name: input.name.clone(),
            color: color.clone(),
            group: CalendarGroup::Other,
            visible: true,
            effective_role: EffectiveRole::Details,
            owner_id: "user-me".into(),
            resource_id: None,
        });
        self.subscriptions.push(CalendarSubscription {
            calendar_id: id,
            name: input.name.clone(),
            color,
            url: input.url,
            refresh_interval_minutes: input.refresh_interval_minutes.unwrap_or(60),
            last_refreshed_at: Some("2026-12-10T09:00:00Z".into()),
            last_status: "ok".into(),
            last_error: None,
        });
        self.subscription_feedback = Some(Ok(format!("Đã đăng ký lịch '{}'.", input.name)));
    }
    fn refresh_subscription(&mut self, id: &str, _ctx: &egui::Context) {
        if let Some(sub) = self.subscriptions.iter_mut().find(|s| s.calendar_id == id) {
            sub.last_status = "ok".into();
            sub.last_error = None;
            self.subscription_feedback = Some(Ok(format!("Đã làm mới lịch '{}'.", sub.name)));
        }
    }
    fn delete_subscription(&mut self, id: &str, _ctx: &egui::Context) {
        self.subscriptions.retain(|s| s.calendar_id != id);
        self.calendars.retain(|c| c.id != id);
        self.occurrences.retain(|o| o.calendar_id != id);
        self.subscription_feedback = Some(Ok("Đã hủy đăng ký lịch.".into()));
    }
    fn take_subscription_feedback(&mut self) -> Option<Result<String, String>> {
        self.subscription_feedback.take()
    }
    fn import_timetable(
        &mut self,
        calendar_id: &str,
        input: TimetableImportInput,
        _ctx: &egui::Context,
    ) {
        let default_start = input
            .default_term_start
            .as_deref()
            .and_then(vietcal_core::timetable::parse_date_flex);
        let default_end = input
            .default_term_end
            .as_deref()
            .and_then(vietcal_core::timetable::parse_date_flex);
        let preview =
            vietcal_core::timetable::parse_timetable(&input.content, default_start, default_end);
        let tz = input.timezone.as_deref().unwrap_or("Asia/Ho_Chi_Minh");
        let mut created = 0usize;
        if !input.dry_run.unwrap_or(false) {
            for entry in preview.entries.iter().filter(|e| e.valid) {
                if let Ok(val) =
                    vietcal_core::timetable::entry_to_event_input(entry, calendar_id, tz)
                    && let Ok(ev_in) = serde_json::from_value::<EventInput>(val)
                {
                    let id = format!("tt-{}", self.next_id);
                    self.next_id += 1;
                    let ev = ApiEvent {
                        id: id.clone(),
                        calendar_id: ev_in.calendar_id,
                        title: ev_in.title,
                        when: ev_in.when,
                        kind: ev_in.kind,
                        busy: ev_in.busy,
                        guests: ev_in.guests,
                        resource_ids: ev_in.resource_ids,
                        reminders: ev_in.reminders,
                        repeat: ev_in.repeat,
                        description: ev_in.description,
                        location: ev_in.location,
                        meeting_url: ev_in.meeting_url,
                    };
                    if let Some(occ) = event_to_occurrence(&ev, &format!("{id}:0")) {
                        self.occurrences.push(occ);
                    }
                    self.events.insert(id, ev);
                    created += 1;
                }
            }
        }
        let entries = preview
            .entries
            .into_iter()
            .map(|e| TimetableEntry {
                row_number: e.row_number,
                subject: e.subject,
                weekday: e.weekday,
                weekday_label: e.weekday_label,
                start_time: e.start_time,
                end_time: e.end_time,
                term_start: e.term_start,
                term_end: e.term_end,
                location: e.location,
                notes: e.notes,
                errors: e.errors,
                valid: e.valid,
            })
            .collect();
        self.timetable_import_result = Some(Ok(TimetableImportResult {
            created,
            skipped: preview.invalid_count,
            valid_count: preview.valid_count,
            invalid_count: preview.invalid_count,
            entries,
        }));
    }
    fn take_timetable_import(&mut self) -> Option<Result<TimetableImportResult, String>> {
        self.timetable_import_result.take()
    }
    fn all_occurrences(&self) -> &[Occurrence] {
        &self.occurrences
    }
    fn events_cache(&self) -> &HashMap<String, ApiEvent> {
        &self.events
    }
    fn list_event_history(&self, event_id: &str) -> Vec<EventRevision> {
        self.store
            .as_ref()
            .map(|s| s.list_history(event_id))
            .unwrap_or_default()
    }
    fn restore_event_revision(&mut self, rev: &EventRevision, ctx: &egui::Context) {
        let input = event_to_input(&rev.event);
        let prev = self.events.get(&rev.event_id).cloned();
        self.update_event(&rev.event_id, Scope::All, None, input, prev, ctx);
    }
}

fn occ_start_date(when: &When) -> Option<NaiveDate> {
    match when {
        When::AllDay { start_date, .. } => Some(*start_date),
        When::Timed { start, .. } => Some(start.date()),
    }
}

fn map_kind(kind: ApiEventKind) -> EventKind {
    match kind {
        ApiEventKind::Event => EventKind::Event,
        ApiEventKind::Focus => EventKind::Focus,
        ApiEventKind::OutOfOffice => EventKind::OutOfOffice,
    }
}

fn event_to_occurrence(ev: &ApiEvent, instance_key: &str) -> Option<Occurrence> {
    let when = match &ev.when {
        ApiWhen::AllDay(a) => When::AllDay {
            start_date: NaiveDate::parse_from_str(&a.start_date, "%Y-%m-%d").ok()?,
            end_date_exclusive: NaiveDate::parse_from_str(&a.end_date, "%Y-%m-%d").ok()?,
        },
        ApiWhen::Timed(t) => When::Timed {
            start: parse_api_datetime(&t.start)?,
            end: parse_api_datetime(&t.end)?,
        },
    };
    Some(Occurrence {
        event_id: ev.id.clone(),
        instance_key: instance_key.to_string(),
        calendar_id: ev.calendar_id.clone(),
        title: ev.title.clone(),
        when,
        kind: map_kind(ev.kind),
        busy: ev.busy,
        is_invited: false,
        answer: AttendeeAnswer::Yes,
        location: ev.location.clone(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn project_contact_birthdays_handles_solar_lunar_and_short_month_clamp() {
        let contacts = vec![
            Contact {
                id: "c-lunar".into(),
                name: "Lan".into(),
                email: "lan@example.com".into(),
                birthday_month: Some(8),
                birthday_day: Some(15),
                birthday_year: Some(1996),
                birthday_calendar: Some(BirthdayCalendar::Lunar),
                birthday_leap_month: Some(false),
            },
            Contact {
                id: "c-short".into(),
                name: "Tùng".into(),
                email: "tung@example.com".into(),
                birthday_month: Some(2),
                birthday_day: Some(30),
                birthday_year: None,
                birthday_calendar: Some(BirthdayCalendar::Lunar),
                birthday_leap_month: Some(false),
            },
            Contact {
                id: "c-solar".into(),
                name: "Huy".into(),
                email: "huy@example.com".into(),
                birthday_month: Some(9),
                birthday_day: Some(10),
                birthday_year: Some(1990),
                birthday_calendar: Some(BirthdayCalendar::Solar),
                birthday_leap_month: Some(false),
            },
        ];
        let start = NaiveDate::from_ymd_opt(2026, 1, 1).unwrap();
        let end = NaiveDate::from_ymd_opt(2026, 12, 31).unwrap();
        let occs = project_contact_birthdays(&contacts, start, end);
        assert!(occs.iter().any(|o| o.event_id == "birthday:c-lunar"
            && o.instance_key == "2026-09-25"
            && o.title.contains("15/8 âm lịch")));
        assert!(occs.iter().any(|o| o.event_id == "birthday:c-short"
            && o.instance_key == "2026-04-16"
            && o.title.contains("Tùng")));
        assert!(occs.iter().any(|o| o.event_id == "birthday:c-solar"
            && o.instance_key == "2026-09-10"
            && o.title.contains("36 tuổi")));
    }
}

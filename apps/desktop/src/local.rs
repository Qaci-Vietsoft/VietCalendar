//! Device-first calendar source: the device calendar and linked accounts live in the
//! local `vietcal-store`, so the workspace opens without any server or sign-in.

use crate::data::{
    Calendar, CalendarGroup, CalendarSource, EffectiveRole, MutationOutcome, Occurrence,
    event_to_input, map_occurrence,
};
use crate::org::{
    AddPersonOutcome, OrgFollowMode, OrgPerson, OrgSearchGroup, OrgSource, SubjectAvailability,
    group_from_store,
};
use crate::people::{FollowedPerson, PersonAccess, PersonOverlay};
use chrono::{Datelike, Local, NaiveDate, NaiveDateTime, TimeZone, Utc};
use std::collections::{HashMap, VecDeque};
use std::path::PathBuf;
use std::str::FromStr;
use std::sync::mpsc;
use tokio::runtime::Handle;
use vietcal_client::{
    Answer, AvailabilityInput, Contact, ContactInput, Event as ApiEvent, EventInput, Guest,
    ImportResult, Range, Scope, TimetableImportInput, TimetableImportResult, Window,
};
use vietcal_store::{
    AccountId, AccountView, Availability, CalendarId, ConnectRequest, ConnectStep, DEVICE_ACCOUNT,
    EventMutation, EventSync, Follow, FollowMode, FollowOverlay, OrgSource as StoreOrgSource,
    PeopleGroup, Person as StorePerson, Provider, Secret, Store, StoreChange, StoreError, Subject,
    SyncState, UndoPoint, UtcRange,
};

pub use vietcal_store::SyncState as AccountSyncState;

/// Calendar colours cycle through the VietCalendar palette (jade, indigo, terracotta, plum, ocean).
const PALETTE: [&str; 5] = ["#0f6e5c", "#4b55b8", "#a8501f", "#8e3f8c", "#1d6a96"];

/// Which service an account group belongs to (drives the badge in the sidebar).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProviderKind {
    Device,
    Google,
    Microsoft,
    Apple,
    /// Pasted `.ics` links and generic CalDAV servers.
    Ics,
    FEco,
}

impl ProviderKind {
    pub fn from_store(provider: Provider) -> Self {
        match provider {
            Provider::Device => Self::Device,
            Provider::Google => Self::Google,
            Provider::Microsoft => Self::Microsoft,
            Provider::Apple => Self::Apple,
            Provider::Ics => Self::Ics,
        }
    }

    /// One-letter badge shown in the account header row.
    pub fn badge(self) -> &'static str {
        match self {
            Self::Device => "▣",
            Self::Google => "G",
            Self::Microsoft => "M",
            Self::Apple => "A",
            Self::Ics => "↗",
            Self::FEco => "F",
        }
    }
}

/// One calendar inside an account group.
#[derive(Debug, Clone)]
pub struct GroupCalendar {
    pub id: String,
    pub name: String,
    /// `false` shows a lock and keeps the calendar out of the event calendar picker.
    pub writable: bool,
    /// Chosen for syncing (the "Chọn lịch" checklist).
    pub selected: bool,
}

/// One account with its calendars, as shown in the sidebar and the calendar checklist.
#[derive(Debug, Clone)]
pub struct AccountGroup {
    /// Stable key for collapse state and UI preferences.
    pub key: String,
    /// `None` for the F-Eco server group, which is managed through its own sign-in.
    pub account: Option<AccountId>,
    pub label: String,
    pub kind: ProviderKind,
    pub state: SyncState,
    pub last_success: Option<chrono::DateTime<chrono::Utc>>,
    /// Events on this account's calendars not yet confirmed by the provider.
    pub unsynced: u32,
    pub calendars: Vec<GroupCalendar>,
}

impl AccountGroup {
    pub fn is_device(&self) -> bool {
        self.kind == ProviderKind::Device
    }

    pub fn calendar_ids(&self) -> impl Iterator<Item = &str> {
        self.calendars.iter().map(|c| c.id.as_str())
    }
}

pub(crate) const GUEST_CALENDAR_REQUIRED: &str = "Cần lịch Google hoặc Outlook để mời khách.";

pub(crate) const GUEST_EMAIL_INVALID: &str = "Email khách chưa đúng, ví dụ ten@congty.vn.";

/// Take the address typed in a guest field as a guest. False when it is not an address,
/// so the form stays open with the text.
pub(crate) fn add_typed_guest(guests: &mut Vec<Guest>, typed: &mut String) -> bool {
    let email = typed.trim().to_lowercase();
    if !email.is_empty() {
        let valid = email.split_once('@').is_some_and(|(name, domain)| {
            !name.is_empty() && domain.contains('.') && domain.split('.').all(|p| !p.is_empty())
        }) && email.matches('@').count() == 1
            && !email.contains(|c: char| c.is_whitespace() || ",;:<>()[]\"\\".contains(c));
        if !valid {
            return false;
        }
        if !guests.iter().any(|g| g.email.eq_ignore_ascii_case(&email)) {
            guests.push(Guest { email, name: None });
        }
    }
    typed.clear();
    true
}

pub(crate) fn calendar_kind(groups: &[AccountGroup], calendar_id: &str) -> ProviderKind {
    groups
        .iter()
        .find(|group| group.calendar_ids().any(|id| id == calendar_id))
        .map(|group| group.kind)
        .unwrap_or_else(|| {
            if groups.is_empty() && calendar_id != vietcal_store::DEVICE_CALENDAR.to_string() {
                ProviderKind::FEco
            } else {
                ProviderKind::Device
            }
        })
}

impl ProviderKind {
    pub(crate) fn supports_guests(self) -> bool {
        matches!(self, Self::Google | Self::Microsoft | Self::FEco)
    }
}

/// Plain-language sync status (never exposes URLs or credentials).
pub fn sync_status_text(group: &AccountGroup) -> String {
    match group.state {
        SyncState::Local => "Lưu trên máy".to_string(),
        SyncState::Idle => match group.last_success.map(short_time) {
            Some(t) => format!("Đã đồng bộ lúc {t}"),
            None => "Chưa đồng bộ".to_string(),
        },
        SyncState::Syncing => "Đang đồng bộ…".to_string(),
        SyncState::Offline => "Không có kết nối · Hiển thị dữ liệu đã lưu".to_string(),
        SyncState::ReauthRequired
            if group.unsynced > 0
                && matches!(group.kind, ProviderKind::Google | ProviderKind::Microsoft) =>
        {
            "Cần đăng nhập lại để cho phép sửa".to_string()
        }
        SyncState::ReauthRequired => "Cần đăng nhập lại".to_string(),
        SyncState::KeychainLocked => "Kho khóa của hệ điều hành đang bị khóa".to_string(),
        SyncState::Error => "Đồng bộ lỗi · Hiển thị dữ liệu đã lưu".to_string(),
    }
}

fn short_time(at: chrono::DateTime<chrono::Utc>) -> String {
    at.with_timezone(&chrono::Local)
        .format("%H:%M %d/%m")
        .to_string()
}

/// User-facing text for a store error (Vietnamese, no secrets).
pub fn store_error_text(err: StoreError) -> String {
    match err {
        StoreError::ProviderRecurrenceUnsupported => {
            "Lịch này không hỗ trợ thay đổi lặp lại này khi có khách mời.".to_owned()
        }
        StoreError::GuestCalendarRequired => GUEST_CALENDAR_REQUIRED.to_owned(),
        StoreError::ReadOnly => "Lịch này chỉ đọc.".to_string(),
        StoreError::PendingChanges => "Tài khoản còn thay đổi chưa đồng bộ.".to_string(),
        StoreError::NotConfigured => "Đăng nhập này chưa được cấu hình trong bản này.".to_string(),
        StoreError::Cancelled => "Đã hủy kết nối.".to_string(),
        StoreError::StaleRevision => "Sự kiện đã thay đổi, hãy mở lại.".to_string(),
        StoreError::Offline => "Không kết nối được. Kiểm tra mạng rồi thử lại.".to_string(),
        StoreError::ReauthRequired => "Cần xác thực lại tài khoản.".to_string(),
        StoreError::KeychainLocked => {
            "Kho khóa của hệ điều hành đang bị khóa. Mở khóa rồi thử lại.".to_string()
        }
        StoreError::InvalidSource => {
            "Nguồn lịch không hợp lệ hoặc không đọc được. Kiểm tra địa chỉ và thông tin đăng nhập."
                .to_string()
        }
        StoreError::Storage => "Không truy cập được kho lịch trên máy.".to_string(),
        StoreError::InvalidContactEmail => "Email không hợp lệ.".to_string(),
        StoreError::DuplicateContact => "Email này đã có trong danh bạ.".to_string(),
        StoreError::RetryAfter(_) => "Máy chủ yêu cầu thử lại sau ít phút.".to_string(),
    }
}

/// What the user chose in the add-calendar dialogs. Secrets are wrapped as soon as they leave the UI.
pub enum AccountRequest {
    /// Browser sign-in (PKCE, loopback). Needs the owner's OAuth client ID.
    Google,
    Microsoft,
    /// macOS system calendars (EventKit).
    AppleSystem,
    AppleCalDav {
        apple_id: String,
        app_password: String,
    },
    /// A pasted `.ics` link (read-only).
    Ics {
        url: String,
    },
}

impl AccountRequest {
    fn into_store(self) -> ConnectRequest {
        match self {
            Self::Google => ConnectRequest::Google,
            Self::Microsoft => ConnectRequest::Microsoft,
            Self::AppleSystem => ConnectRequest::AppleSystem,
            Self::AppleCalDav {
                apple_id,
                app_password,
            } => ConnectRequest::AppleCalDav {
                apple_id,
                app_password: Secret::new(app_password),
            },
            Self::Ics { url } => ConnectRequest::Ics {
                url: Secret::new(url),
            },
        }
    }
}

enum Msg {
    Accounts(Vec<(AccountView, Vec<vietcal_store::CalendarView>)>, bool),
    Occurrences {
        range: (NaiveDate, NaiveDate),
        items: Vec<(vietcal_client::Occurrence, EventSync)>,
    },
    Fetched(Box<ApiEvent>, Option<String>),
    /// The event is no longer in the local store (deleted or moved by a remote sync).
    Gone(String),
    Mutated(Box<MutationOutcome>),
    /// An event read for the form, as one occurrence shows it.
    FetchedForForm(Box<ApiEvent>, Option<String>),
    Restored,
    MeetingReply(CalendarId, (String, String), Result<String, String>),
    Exported(Result<(String, String), String>),
    Failed(String),
    Connected(Result<AccountId, String>),
    Removed(Result<(), String>),
    Imported(Result<ImportResult, String>),
    Timetable(Result<TimetableImportResult, String>),
    Refreshed,
    OrgSearch {
        target: DirectoryTarget,
        seq: u64,
        groups: Vec<PeopleGroup>,
    },
    OrgAdded {
        source: OrgSource,
        result: Result<Follow, StoreError>,
    },
    OrgConsent(Result<(), String>),
    OrgFreeBusy(HashMap<String, SubjectAvailability>),
    OrgOverlays(Vec<PersonOverlay>),
    Suggestions(u64, Result<Vec<Range>, String>),
}

#[derive(Clone, Copy)]
enum DirectoryTarget {
    Sidebar,
    Guests,
}

#[derive(Default)]
struct DirectorySearch {
    query: String,
    seq: u64,
    groups: Vec<OrgSearchGroup>,
}

impl DirectorySearch {
    fn begin(&mut self, query: &str) -> u64 {
        if self.query != query {
            self.groups.clear();
        }
        self.query = query.to_string();
        self.seq = self.seq.wrapping_add(1);
        self.seq
    }

    fn groups(&self, query: &str) -> Vec<OrgSearchGroup> {
        if self.query == query.trim() {
            self.groups.clone()
        } else {
            Vec::new()
        }
    }
}

/// The person to ask for free/busy when this directory result has the given address.
fn found(group: &OrgSearchGroup, person: &OrgPerson, email: &str) -> Option<Subject> {
    person.email.eq_ignore_ascii_case(email).then_some(())?;
    Some(Subject::Person {
        source: group.source.to_store()?,
        person: StorePerson {
            opaque_id: person.opaque_id.clone(),
            name: person.name.clone(),
            email: person.email.clone(),
        },
    })
}

pub struct DeviceSource {
    store: Store,
    rt: Handle,
    ctx: egui::Context,
    tx: mpsc::Sender<Msg>,
    rx: mpsc::Receiver<Msg>,
    groups: Vec<AccountGroup>,
    calendars: Vec<Calendar>,
    calendar_ids: HashMap<String, CalendarId>,
    event_calendar: HashMap<String, CalendarId>,
    occurrences: Vec<Occurrence>,
    loaded_range: Option<(NaiveDate, NaiveDate)>,
    requested_range: Option<(NaiveDate, NaiveDate)>,
    focused: bool,
    events_cache: HashMap<String, ApiEvent>,
    fetched: VecDeque<(ApiEvent, Option<String>)>,
    mutations: VecDeque<MutationOutcome>,
    meeting_feedback: VecDeque<Result<String, String>>,
    /// Replies on their way, with the answer to send next if the user changed their mind.
    pending_meeting_replies: HashMap<(String, String), Option<vietcal_client::Response>>,
    rejected: Option<vietcal_store::RejectedChange>,
    error: Option<String>,
    connect_result: Option<Result<(), String>>,
    /// Account that just connected and still needs its calendar checklist.
    pending_choice: Option<AccountId>,
    unsynced_events: std::collections::HashSet<String>,
    last_used: Option<String>,
    remove_result: Option<Result<(), String>>,
    ics_import: Option<Result<ImportResult, String>>,
    ics_export: Option<Result<(String, String), String>>,
    timetable_import: Option<Result<TimetableImportResult, String>>,
    refreshing: usize,
    sync_task: Option<tokio::task::JoinHandle<()>>,
    // Store-backed organization search, follows, overlays & availability
    sidebar_directory: DirectorySearch,
    guest_directory: DirectorySearch,
    /// Colleagues found while adding guests, by email.
    found_guests: HashMap<String, Subject>,
    org_add_result: Option<AddPersonOutcome>,
    org_free_busy_result: Option<HashMap<String, SubjectAvailability>>,
    org_follows: Vec<Follow>,
    org_overlays: Vec<PersonOverlay>,
    org_consent_pending_query: Option<String>,
    contacts: Vec<Contact>,
    contact_feedback: VecDeque<Result<String, String>>,
    working_hours: Vec<Window>,
    suggestion_seq: u64,
    suggestions: Option<Result<Vec<Range>, String>>,
}

impl Drop for DeviceSource {
    fn drop(&mut self) {
        if let Some(task) = self.sync_task.take() {
            task.abort();
        }
    }
}

/// Default location of the device store (`FECO_APP_DATA_DIR` aware).
pub fn default_store_root() -> PathBuf {
    crate::cache::resolve_app_data_dir(None)
}

impl DeviceSource {
    /// Open the store synchronously so the calendar renders before any network call.
    pub fn open(root: PathBuf, rt: Handle, ctx: &egui::Context) -> Result<Self, StoreError> {
        let store = rt.block_on(Store::open(root))?;
        let (tx, rx) = mpsc::channel();
        let mut source = Self {
            store,
            rt,
            ctx: ctx.clone(),
            tx,
            rx,
            groups: Vec::new(),
            calendars: Vec::new(),
            calendar_ids: HashMap::new(),
            event_calendar: HashMap::new(),
            occurrences: Vec::new(),
            loaded_range: None,
            requested_range: None,
            focused: ctx.input(|input| input.focused),
            events_cache: HashMap::new(),
            fetched: VecDeque::new(),
            mutations: VecDeque::new(),
            meeting_feedback: VecDeque::new(),
            pending_meeting_replies: HashMap::new(),
            rejected: None,
            error: None,
            connect_result: None,
            pending_choice: None,
            unsynced_events: Default::default(),
            last_used: None,
            remove_result: None,
            ics_import: None,
            ics_export: None,
            timetable_import: None,
            refreshing: 0,
            sync_task: None,
            sidebar_directory: DirectorySearch::default(),
            guest_directory: DirectorySearch::default(),
            found_guests: HashMap::new(),
            org_add_result: None,
            org_free_busy_result: None,
            org_follows: Vec::new(),
            org_overlays: Vec::new(),
            org_consent_pending_query: None,
            contacts: Vec::new(),
            contact_feedback: VecDeque::new(),
            working_hours: crate::hours::default_working_hours(),
            suggestion_seq: 0,
            suggestions: None,
        };
        source.contacts = source.store.contacts().unwrap_or_default();
        if let Ok(Some(saved)) = source.store.working_hours()
            && let Ok(hours) = serde_json::from_str(&saved)
        {
            source.working_hours = hours;
        }
        // The device group is available immediately, even before linked accounts load.
        if let Ok(accounts) = source.rt.block_on(load_accounts(&source.store)) {
            source.apply_accounts(accounts);
        }
        source.org_follows = source.store.person_calendars().unwrap_or_default();
        source.spawn_change_listener();
        let guard = source.rt.enter();
        source.sync_task = Some(source.store.start_sync());
        source.last_used = source.store.last_used_writable().map(|id| id.to_string());
        drop(guard);
        Ok(source)
    }

    /// `true` when this event was seen in one of the device or linked calendars, or is the
    /// birthday of a contact on this device.
    pub fn owns_event(&self, event_id: &str) -> bool {
        self.event_calendar.contains_key(event_id)
            || event_id
                .strip_prefix("birthday:")
                .is_some_and(|id| self.contacts.iter().any(|c| c.id == id))
    }

    fn contacts_changed(&mut self, result: Result<(), StoreError>, done: &str) {
        let result = result.and_then(|()| {
            self.contacts = self.store.contacts()?;
            Ok(done.to_string())
        });
        self.contact_feedback
            .push_back(result.map_err(store_error_text));
        self.ctx.request_repaint();
    }

    fn directory_search(&mut self, target: DirectoryTarget) -> &mut DirectorySearch {
        match target {
            DirectoryTarget::Sidebar => &mut self.sidebar_directory,
            DirectoryTarget::Guests => &mut self.guest_directory,
        }
    }

    fn search_directory(&mut self, target: DirectoryTarget, query: &str) {
        let query = query.trim();
        let seq = self.directory_search(target).begin(query);
        let query = query.to_string();
        let store = self.store.clone();
        self.spawn(async move {
            let groups = store.search_people(&query).await;
            Msg::OrgSearch {
                target,
                seq,
                groups,
            }
        });
    }

    /// Keep whom the guest search found, so a later search does not lose the guests picked before.
    fn remember_guests(&mut self) {
        for group in &self.guest_directory.groups {
            for person in &group.people {
                if let Some(subject) = found(group, person, &person.email) {
                    self.found_guests
                        .insert(person.email.to_lowercase(), subject);
                }
            }
        }
    }

    /// Who to ask about each guest's free/busy: a followed colleague or a directory result.
    fn free_busy_subjects(&self, emails: &[String]) -> Vec<(String, Option<Subject>)> {
        emails
            .iter()
            .map(|email| {
                let subject = self
                    .org_follows
                    .iter()
                    .find(|f| f.person.email.eq_ignore_ascii_case(email))
                    .map(|f| Subject::Follow(f.id))
                    .or_else(|| self.found_guests.get(&email.to_lowercase()).cloned())
                    .or_else(|| {
                        self.sidebar_directory
                            .groups
                            .iter()
                            .find_map(|g| g.people.iter().find_map(|p| found(g, p, email)))
                    });
                (email.to_lowercase(), subject)
            })
            .collect()
    }

    pub fn store(&self) -> Store {
        self.store.clone()
    }

    pub fn account_groups_snapshot(&self) -> &[AccountGroup] {
        &self.groups
    }

    fn spawn_change_listener(&self) {
        let mut changes = self.store.subscribe();
        let tx = self.tx.clone();
        let store = self.store.clone();
        let ctx = self.ctx.clone();
        self.rt.spawn(async move {
            loop {
                let first = match changes.recv().await {
                    Ok(change) => Some(change),
                    Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) => None,
                    Err(tokio::sync::broadcast::error::RecvError::Closed) => break,
                };
                // Coalesce bursts, then requery (UI requeries after missed notifications).
                tokio::time::sleep(std::time::Duration::from_millis(150)).await;
                let mut reload_events = first.is_none();
                let mut connect_results = Vec::new();
                let mut next = first.map(Ok).unwrap_or_else(|| changes.try_recv());
                loop {
                    match next {
                        Ok(StoreChange::Connect(_, result)) => match result {
                            Ok(
                                ConnectStep::Connected(id) | ConnectStep::NeedsCalendarChoice(id),
                            ) => {
                                connect_results.push(Ok(id));
                            }
                            Ok(ConnectStep::BrowserOpened(_)) => {}
                            Err(err) => connect_results.push(Err(store_error_text(err))),
                        },
                        Ok(StoreChange::Calendar(_) | StoreChange::Account(_))
                        | Err(tokio::sync::broadcast::error::TryRecvError::Lagged(_)) => {
                            reload_events = true;
                        }
                        Ok(StoreChange::Sync(_)) => {}
                        Err(_) => break,
                    }
                    next = changes.try_recv();
                }
                match load_accounts(&store).await {
                    Ok(items) => {
                        let _ = tx.send(Msg::Accounts(items, reload_events));
                    }
                    Err(err) => {
                        let _ = tx.send(Msg::Failed(store_error_text(err)));
                    }
                }
                for result in connect_results {
                    let _ = tx.send(Msg::Connected(result));
                }
                ctx.request_repaint();
            }
        });
    }

    fn apply_accounts(&mut self, items: Vec<(AccountView, Vec<vietcal_store::CalendarView>)>) {
        let mut groups = Vec::new();
        let mut calendars = Vec::new();
        let mut ids = HashMap::new();
        for (account, cals) in items {
            let is_device = account.id == DEVICE_ACCOUNT;
            let kind = ProviderKind::from_store(account.provider);
            let mut group = AccountGroup {
                key: account.id.to_string(),
                account: Some(account.id),
                label: if is_device {
                    "Thiết bị này".to_string()
                } else {
                    account.label.clone()
                },
                kind,
                state: account.sync,
                last_success: account.last_success,
                unsynced: account.unsynced,
                calendars: Vec::new(),
            };
            for cal in cals {
                let id = cal.id.to_string();
                // The store's default colour is shared by all calendars: give each its own.
                let color = if cal.color.eq_ignore_ascii_case("#4285f4") {
                    let pick = PALETTE[calendars.len() % PALETTE.len()].to_string();
                    let store = self.store.clone();
                    let (cid, hex) = (cal.id, pick.clone());
                    self.rt
                        .spawn(async move { store.set_color(cid, &hex).await });
                    pick
                } else {
                    cal.color.clone()
                };
                let name = if is_device {
                    "Cá nhân".to_string()
                } else {
                    cal.name
                };
                calendars.push(Calendar {
                    id: id.clone(),
                    name: name.clone(),
                    color,
                    group: CalendarGroup::Mine,
                    visible: cal.visible,
                    effective_role: if cal.writable {
                        EffectiveRole::Edit
                    } else {
                        EffectiveRole::Details
                    },
                    owner_id: account.id.to_string(),
                    resource_id: None,
                });
                ids.insert(id.clone(), cal.id);
                group.calendars.push(GroupCalendar {
                    id,
                    name,
                    writable: cal.writable,
                    selected: cal.synced,
                });
            }
            groups.push(group);
        }
        self.rejected = self.store.rejected_change().ok().flatten();
        self.groups = groups;
        self.calendars = calendars;
        self.calendar_ids = ids;
    }

    fn request_range(&mut self, start: NaiveDate, end: NaiveDate) {
        self.requested_range = Some((start, end));
        let ids: Vec<CalendarId> = self.calendar_ids.values().copied().collect();
        let store = self.store.clone();
        let tx = self.tx.clone();
        let ctx = self.ctx.clone();
        let range = Range {
            start: local_midnight_rfc3339(start),
            end: local_midnight_rfc3339(end.succ_opt().unwrap_or(end)),
        };
        store.set_visible_range(range.clone());
        self.rt.spawn(async move {
            let mut items = Vec::new();
            for id in ids {
                match store.occurrences(id, range.clone()).await {
                    Ok(mut found) => items.append(&mut found),
                    Err(err) => {
                        let _ = tx.send(Msg::Failed(store_error_text(err)));
                    }
                }
            }
            let _ = tx.send(Msg::Occurrences {
                range: (start, end),
                items,
            });
            ctx.request_repaint();
        });
    }

    fn spawn<F>(&self, fut: F)
    where
        F: std::future::Future<Output = Msg> + Send + 'static,
    {
        let tx = self.tx.clone();
        let ctx = self.ctx.clone();
        self.rt.spawn(async move {
            let _ = tx.send(fut.await);
            ctx.request_repaint();
        });
    }
}

impl DeviceSource {
    fn send_meeting_reply(
        &mut self,
        calendar: CalendarId,
        meeting: (String, String),
        response: vietcal_client::Response,
    ) {
        self.pending_meeting_replies.insert(meeting.clone(), None);
        let store = self.store.clone();
        self.spawn(async move {
            let result = store
                .reply_to_meeting(calendar, &meeting.0, Some(&meeting.1), response)
                .await
                .map(|()| "Đã gửi trả lời.".to_string())
                .map_err(store_error_text);
            Msg::MeetingReply(calendar, meeting, result)
        });
    }

    pub fn refresh_all_accounts(&mut self) {
        let ids: Vec<AccountId> = self
            .groups
            .iter()
            .filter_map(|g| g.account.filter(|_| !g.is_device()))
            .collect();
        for id in ids {
            CalendarSource::refresh_account(self, id);
        }
    }
}

/// What the form changed since it was opened with `previous`, on top of what the event (or its
/// occurrence at `key`) holds now.
async fn merged_edit(
    store: &Store,
    calendar: CalendarId,
    id: &str,
    key: Option<&str>,
    previous: &ApiEvent,
    input: &EventInput,
) -> Result<EventInput, StoreError> {
    let now = store.event_for_form(calendar, id, key).await?;
    let mut merged: EventInput = serde_json::from_value(vietcal_core::edit::occurrence_edit(
        &serde_json::to_value(event_to_input(&now))?,
        &serde_json::to_value(event_to_input(previous))?,
        &serde_json::to_value(input)?,
    ))?;
    merged.guests = merged_guests(now.guests, &previous.guests, &input.guests);
    Ok(merged)
}

/// The guests the user added and removed between `opened` and `saved`, applied to `now`.
fn merged_guests(mut now: Vec<Guest>, opened: &[Guest], saved: &[Guest]) -> Vec<Guest> {
    let has = |guests: &[Guest], guest: &Guest| {
        guests
            .iter()
            .any(|other| other.email.eq_ignore_ascii_case(&guest.email))
    };
    now.retain(|guest| has(saved, guest) || !has(opened, guest));
    for guest in saved {
        if !has(opened, guest) && !has(&now, guest) {
            now.push(guest.clone());
        }
    }
    now
}

async fn load_accounts(
    store: &Store,
) -> Result<Vec<(AccountView, Vec<vietcal_store::CalendarView>)>, StoreError> {
    let mut out = Vec::new();
    for account in store.accounts().await? {
        let cals = store.calendars(account.id).await?;
        out.push((account, cals));
    }
    Ok(out)
}

fn local_midnight_rfc3339(day: NaiveDate) -> String {
    chrono::Local
        .with_ymd_and_hms(day.year(), day.month(), day.day(), 0, 0, 0)
        .earliest()
        .map(|dt| dt.to_rfc3339())
        .unwrap_or_else(|| format!("{day}T00:00:00Z"))
}

fn parse_calendar(id: &str) -> Option<CalendarId> {
    CalendarId::from_str(id).ok()
}

impl CalendarSource for DeviceSource {
    fn list_calendars(&self) -> Vec<Calendar> {
        self.calendars.clone()
    }

    fn account_groups(&self) -> Vec<AccountGroup> {
        self.groups.clone()
    }

    fn collaboration_enabled(&self) -> bool {
        false
    }

    fn list_occurrences(&self, start: NaiveDate, end: NaiveDate) -> Vec<Occurrence> {
        self.occurrences
            .iter()
            .filter(|o| o.intersects_dates(start, end))
            .cloned()
            .chain(crate::data::project_contact_birthdays(
                &self.contacts,
                start,
                end,
            ))
            .collect()
    }

    fn ensure_range(&mut self, start: NaiveDate, end: NaiveDate, _ctx: &egui::Context) {
        let covered = self
            .loaded_range
            .or(self.requested_range)
            .is_some_and(|(s, e)| s <= start && e >= end);
        if !covered && !self.calendar_ids.is_empty() {
            self.request_range(start, end);
        }
    }

    fn poll(&mut self) -> bool {
        let focused = self.ctx.input(|input| input.focused);
        if focused && !self.focused {
            let store = self.store.clone();
            self.rt.spawn(async move {
                let _ = store.reconnect().await;
            });
        }
        self.focused = focused;
        let mut calendars_changed = false;
        while let Ok(msg) = self.rx.try_recv() {
            match msg {
                Msg::Accounts(items, reload_events) => {
                    self.apply_accounts(items);
                    if reload_events {
                        self.loaded_range = None;
                        self.requested_range = None;
                    }
                    calendars_changed = true;
                }
                Msg::Occurrences { range, items } => {
                    if self.requested_range != Some(range) {
                        continue;
                    }
                    self.loaded_range = Some(range);
                    self.unsynced_events.clear();
                    for (item, sync) in &items {
                        if let Some(id) = parse_calendar(&item.calendar_id) {
                            self.event_calendar.insert(item.event_id.clone(), id);
                        }
                        if *sync != EventSync::Synced {
                            self.unsynced_events.insert(item.event_id.clone());
                        }
                    }
                    let unsynced = &self.unsynced_events;
                    self.occurrences = items
                        .into_iter()
                        .filter_map(|(item, _)| map_occurrence(item))
                        .map(|mut occ| {
                            if unsynced.contains(&occ.event_id) {
                                occ.title = format!("↻ {}", occ.title);
                            }
                            occ
                        })
                        .collect();
                }
                Msg::Fetched(event, key) => {
                    self.events_cache.insert(event.id.clone(), (*event).clone());
                    self.fetched.push_back((*event, key));
                }
                Msg::Mutated(outcome) => {
                    self.error = None;
                    if let MutationOutcome::Created(ev)
                    | MutationOutcome::Updated { current: ev, .. } = &*outcome
                    {
                        self.events_cache.insert(ev.id.clone(), (**ev).clone());
                    }
                    self.mutations.push_back(*outcome);
                    // The store broadcasts a change too; requery the visible range right away.
                    self.loaded_range = None;
                    self.requested_range = None;
                }
                Msg::FetchedForForm(event, key) => self.fetched.push_back((*event, key)),
                Msg::MeetingReply(calendar, meeting, result) => {
                    match self.pending_meeting_replies.remove(&meeting).flatten() {
                        Some(next) => self.send_meeting_reply(calendar, meeting, next),
                        None => self.meeting_feedback.push_back(result),
                    }
                }
                Msg::Restored => {
                    self.error = None;
                    self.loaded_range = None;
                    self.requested_range = None;
                }
                Msg::Exported(res) => self.ics_export = Some(res),
                Msg::Gone(id) => {
                    self.event_calendar.remove(&id);
                    self.events_cache.remove(&id);
                    self.occurrences.retain(|o| o.event_id != id);
                    self.loaded_range = None;
                    self.requested_range = None;
                }
                Msg::Failed(err) => self.error = Some(err),
                Msg::Connected(res) => {
                    self.connect_result = Some(res.map(|id| self.pending_choice = Some(id)));
                    calendars_changed = true;
                }
                Msg::Removed(res) => {
                    self.remove_result = Some(res);
                    calendars_changed = true;
                }
                Msg::Imported(res) => {
                    self.ics_import = Some(res);
                    self.loaded_range = None;
                    self.requested_range = None;
                }
                Msg::Timetable(res) => {
                    self.timetable_import = Some(res);
                    self.loaded_range = None;
                    self.requested_range = None;
                }
                Msg::Refreshed => {
                    self.refreshing = self.refreshing.saturating_sub(1);
                    self.loaded_range = None;
                    self.requested_range = None;
                    self.org_follows = self.store.person_calendars().unwrap_or_default();
                }
                Msg::OrgSearch {
                    target,
                    seq,
                    groups,
                } => {
                    let search = self.directory_search(target);
                    if seq == search.seq {
                        search.groups = groups.into_iter().map(group_from_store).collect();
                        self.remember_guests();
                    }
                }
                Msg::OrgAdded { source, result } => match result {
                    Ok(follow) => {
                        self.org_follows = self.store.person_calendars().unwrap_or_default();
                        let mode = match follow.mode {
                            FollowMode::Details => OrgFollowMode::Details,
                            FollowMode::BusyOnly => OrgFollowMode::BusyOnly,
                        };
                        self.org_add_result = Some(AddPersonOutcome::Added {
                            id: follow.id.to_string(),
                            source: OrgSource::from_store(&follow.source),
                            person: OrgPerson {
                                opaque_id: follow.person.opaque_id,
                                name: follow.person.name,
                                email: follow.person.email,
                                department: None,
                            },
                            mode,
                        });
                    }
                    Err(StoreError::ReadOnly) => {
                        self.org_add_result = Some(AddPersonOutcome::Denied(
                            "Không có quyền xem lịch của người này.".to_string(),
                        ));
                    }
                    Err(StoreError::ReauthRequired) => {
                        self.org_add_result = Some(AddPersonOutcome::ConsentRequired(source));
                    }
                    Err(err) => {
                        self.org_add_result = Some(AddPersonOutcome::Failed(store_error_text(err)));
                    }
                },
                Msg::OrgConsent(res) => match res {
                    Ok(()) => {
                        if let Some(q) = self.org_consent_pending_query.take() {
                            let ctx = self.ctx.clone();
                            self.org_search_people(&q, &ctx);
                        }
                    }
                    Err(err) => {
                        self.org_consent_pending_query = None;
                        self.error = Some(err);
                    }
                },
                Msg::OrgFreeBusy(map) => {
                    self.org_free_busy_result = Some(map);
                }
                Msg::OrgOverlays(overlays) => {
                    self.org_overlays = overlays;
                }
                Msg::Suggestions(seq, result) => {
                    if seq == self.suggestion_seq {
                        self.suggestions = Some(result);
                    }
                }
            }
        }
        calendars_changed
    }

    fn is_loading(&self) -> bool {
        self.refreshing > 0
    }

    fn error(&self) -> Option<&str> {
        self.error.as_deref()
    }

    fn refresh(&mut self, _ctx: &egui::Context) {
        // "Thử lại": drop the stale error and reload the visible range plus all accounts.
        self.error = None;
        self.loaded_range = None;
        self.requested_range = None;
        self.refresh_all_accounts();
    }

    fn connect_account(&mut self, request: AccountRequest) {
        let store = self.store.clone();
        let tx = self.tx.clone();
        let ctx = self.ctx.clone();
        self.rt.spawn(async move {
            let result = match store.begin_connect(request.into_store()).await {
                Ok(ConnectStep::Connected(id) | ConnectStep::NeedsCalendarChoice(id)) => Ok(id),
                Ok(ConnectStep::BrowserOpened(_)) => return,
                Err(err) => Err(store_error_text(err)),
            };
            let _ = tx.send(Msg::Connected(result));
            ctx.request_repaint();
        });
    }

    fn take_connect_result(&mut self) -> Option<Result<(), String>> {
        self.connect_result.take()
    }

    fn refresh_account(&mut self, account: AccountId) {
        let store = self.store.clone();
        self.refreshing += 1;
        self.spawn(async move {
            let _ = store.sync_now(account).await;
            Msg::Refreshed
        });
    }

    fn remove_account(&mut self, account: AccountId) {
        let store = self.store.clone();
        self.spawn(async move {
            Msg::Removed(
                store
                    .remove_account(account, true)
                    .await
                    .map_err(store_error_text),
            )
        });
    }

    fn take_pending_choice(&mut self) -> Option<String> {
        self.pending_choice.take().map(|id| id.to_string())
    }

    fn unsynced_count(&self, calendar_id: &str) -> usize {
        self.groups
            .iter()
            .find(|g| g.calendars.iter().any(|c| c.id == calendar_id))
            .map_or(0, |g| g.unsynced as usize)
    }

    fn sync_failure(&self) -> Option<String> {
        self.groups
            .iter()
            .find(|g| g.unsynced > 0 && matches!(g.state, SyncState::Offline | SyncState::Error))
            .map(|g| {
                format!(
                    "Chưa đồng bộ lên {}. Thay đổi được giữ trên máy và sẽ tự thử lại.",
                    g.label
                )
            })
    }

    fn rejected_change(&self) -> Option<String> {
        self.rejected.as_ref().map(|change| {
            format!(
                "Không lưu được “{}” lên {}. Thử lại hoặc bỏ thay đổi này.",
                change.title, change.account
            )
        })
    }

    fn discard_rejected_change(&mut self) {
        if let Some(change) = self.rejected.take() {
            let store = self.store.clone();
            self.spawn(async move {
                match store
                    .discard_change(change.calendar, &change.event_id)
                    .await
                {
                    Ok(()) => Msg::Restored,
                    Err(err) => Msg::Failed(store_error_text(err)),
                }
            });
        }
    }

    fn retry_sync(&mut self) {
        let ids: Vec<AccountId> = self
            .groups
            .iter()
            .filter(|g| g.unsynced > 0)
            .filter_map(|g| g.account)
            .collect();
        for id in ids {
            let store = self.store.clone();
            self.spawn(async move {
                let _ = store.retry_failed(id).await;
                Msg::Refreshed
            });
        }
    }

    fn set_calendar_visible(&mut self, calendar_id: &str, visible: bool) {
        if let Some(id) = parse_calendar(calendar_id) {
            let store = self.store.clone();
            self.rt
                .spawn(async move { store.set_visible(id, visible).await });
        }
    }

    fn set_calendar_color(&mut self, calendar_id: &str, hex: &str) {
        if let Some(id) = parse_calendar(calendar_id) {
            let store = self.store.clone();
            let hex = hex.to_string();
            self.rt
                .spawn(async move { store.set_color(id, &hex).await });
        }
    }

    fn last_used_calendar(&self) -> Option<String> {
        self.last_used.clone()
    }

    fn set_last_used_calendar(&mut self, calendar_id: &str) {
        self.last_used = Some(calendar_id.to_string());
        if let Some(id) = parse_calendar(calendar_id) {
            let store = self.store.clone();
            self.rt.spawn(async move { store.set_last_used(id).await });
        }
    }

    fn take_remove_result(&mut self) -> Option<Result<(), String>> {
        self.remove_result.take()
    }

    fn select_account_calendars(&mut self, account: AccountId, selected: Vec<String>) {
        let store = self.store.clone();
        let ids: Vec<CalendarId> = selected
            .iter()
            .filter_map(|id| parse_calendar(id))
            .collect();
        self.spawn(async move {
            match store.select_calendars(account, &ids).await {
                Ok(()) => Msg::Refreshed,
                Err(err) => Msg::Failed(store_error_text(err)),
            }
        });
    }

    fn provider_meeting(&self, event_id: &str, key: &str) -> Option<vietcal_store::MeetingDetails> {
        let calendar = *self.event_calendar.get(event_id)?;
        self.store
            .meeting_details(calendar, event_id, Some(key))
            .ok()
            .flatten()
    }

    fn respond_provider_rsvp(
        &mut self,
        event_id: &str,
        key: &str,
        response: vietcal_client::Response,
    ) -> bool {
        let Some(&calendar) = self.event_calendar.get(event_id) else {
            return false;
        };
        let meeting = (event_id.to_owned(), key.to_owned());
        if let Some(next) = self.pending_meeting_replies.get_mut(&meeting) {
            *next = Some(response);
        } else {
            self.send_meeting_reply(calendar, meeting, response);
        }
        true
    }

    fn take_rsvp_feedback(&mut self) -> Option<Result<String, String>> {
        self.meeting_feedback.pop_front()
    }

    fn get_cached_event(&self, event_id: &str) -> Option<ApiEvent> {
        self.events_cache.get(event_id).cloned()
    }

    fn fetch_event(&mut self, event_id: &str, instance_key: Option<&str>, _ctx: &egui::Context) {
        let Some(calendar) = self.event_calendar.get(event_id).copied() else {
            return;
        };
        let store = self.store.clone();
        let id = event_id.to_string();
        let key = instance_key.map(str::to_string);
        self.spawn(async move {
            // `event` reads the current snapshot. Events pulled from Google/Microsoft have no
            // local revision rows, so `history` is empty for them.
            let series = match store.event(calendar, &id).await {
                Ok((event, _, _)) => event,
                Err(_) => return Msg::Gone(id),
            };
            if series.repeat.is_none() {
                return Msg::Fetched(Box::new(series), key);
            }
            // The occurrence's own date and fields; the series stays in the cache.
            match store.event_for_form(calendar, &id, key.as_deref()).await {
                Ok(event) => Msg::FetchedForForm(Box::new(event), key),
                Err(_) => Msg::Gone(id),
            }
        });
    }

    fn take_fetched_event(&mut self) -> Option<(ApiEvent, Option<String>)> {
        self.fetched.pop_front()
    }

    fn create_event(&mut self, input: EventInput, _ctx: &egui::Context) {
        let Some(calendar) = parse_calendar(&input.calendar_id) else {
            self.error = Some("Chọn một lịch có thể ghi.".to_string());
            return;
        };
        let store = self.store.clone();
        self.spawn(async move {
            match store.mutate(calendar, EventMutation::Create(input)).await {
                Ok(rev) => Msg::Mutated(Box::new(MutationOutcome::Created(Box::new(rev.event)))),
                Err(err) => Msg::Failed(store_error_text(err)),
            }
        });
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
        let Some(calendar) = self
            .event_calendar
            .get(event_id)
            .copied()
            .or_else(|| parse_calendar(&input.calendar_id))
        else {
            return;
        };
        let store = self.store.clone();
        let id = event_id.to_string();
        let instance_key = instance_key.map(str::to_string);
        self.spawn(async move {
            let (_, latest, _) = match store.event(calendar, &id).await {
                Ok(current) => current,
                Err(err) => return Msg::Failed(store_error_text(err)),
            };
            // Apply only what this edit changed. A sync may have brought new guests since the
            // form was opened, and a drag keeps an exception's own fields.
            let input = match previous {
                Some(previous) => {
                    let key = instance_key.as_deref();
                    match merged_edit(&store, calendar, &id, key, &previous, &input).await {
                        Ok(merged) => merged,
                        Err(err) => return Msg::Failed(store_error_text(err)),
                    }
                }
                None => input,
            };
            match store
                .mutate_undoable(
                    calendar,
                    EventMutation::Update {
                        event_id: id,
                        expected_revision: latest.number,
                        input,
                        scope,
                        instance_key,
                    },
                )
                .await
            {
                Ok((rev, restore)) => Msg::Mutated(Box::new(MutationOutcome::Updated {
                    scope,
                    instance_key: None,
                    previous: Some(Box::new(latest.event)),
                    current: Box::new(rev.event),
                    restore,
                })),
                Err(err) => Msg::Failed(store_error_text(err)),
            }
        });
    }

    fn delete_event(
        &mut self,
        event_id: &str,
        scope: Scope,
        instance_key: Option<&str>,
        _previous: Option<ApiEvent>,
        _ctx: &egui::Context,
    ) {
        let Some(calendar) = self.event_calendar.get(event_id).copied() else {
            return;
        };
        let store = self.store.clone();
        let id = event_id.to_string();
        let instance_key = instance_key.map(str::to_string);
        self.spawn(async move {
            let (_, latest, _) = match store.event(calendar, &id).await {
                Ok(current) => current,
                Err(err) => return Msg::Failed(store_error_text(err)),
            };
            match store
                .mutate_undoable(
                    calendar,
                    EventMutation::Delete {
                        event_id: id.clone(),
                        expected_revision: latest.number,
                        scope,
                        instance_key,
                    },
                )
                .await
            {
                Ok((_, restore)) => Msg::Mutated(Box::new(MutationOutcome::Deleted {
                    scope,
                    event_id: id,
                    // Without a restore point there is no undo: creating the event again would
                    // send someone else's meeting as our own.
                    previous: restore.is_some().then(|| Box::new(latest.event)),
                    restore,
                })),
                Err(err) => Msg::Failed(store_error_text(err)),
            }
        });
    }

    fn undo_restore(&mut self, point: &UndoPoint) {
        let store = self.store.clone();
        let point = point.clone();
        self.spawn(async move {
            match store.undo(&point).await {
                Ok(()) => Msg::Restored,
                Err(err) => Msg::Failed(store_error_text(err)),
            }
        });
    }

    fn take_mutation(&mut self) -> Option<MutationOutcome> {
        self.mutations.pop_front()
    }

    fn all_occurrences(&self) -> &[Occurrence] {
        &self.occurrences
    }

    fn events_cache(&self) -> &HashMap<String, ApiEvent> {
        &self.events_cache
    }

    fn export_ics(&mut self, calendar_id: &str, _ctx: &egui::Context) {
        let Some(calendar) = parse_calendar(calendar_id) else {
            self.ics_export = Some(Err("Chọn một lịch để xuất.".to_string()));
            return;
        };
        let store = self.store.clone();
        let id = calendar_id.to_string();
        self.spawn(async move {
            Msg::Exported(
                store
                    .export_ics(calendar)
                    .await
                    .map(|ics| (id, ics))
                    .map_err(store_error_text),
            )
        });
    }

    fn take_ics_export(&mut self) -> Option<Result<(String, String), String>> {
        self.ics_export.take()
    }

    fn import_ics(&mut self, calendar_id: &str, source: String, _ctx: &egui::Context) {
        let Some(calendar) = parse_calendar(calendar_id) else {
            self.ics_import = Some(Err("Chọn một lịch có thể ghi.".to_string()));
            return;
        };
        let store = self.store.clone();
        self.spawn(async move {
            Msg::Imported(
                store
                    .import_ics(calendar, &source, "Asia/Ho_Chi_Minh")
                    .await
                    .map(|created| ImportResult {
                        created: created as i64,
                        skipped: 0,
                    })
                    .map_err(store_error_text),
            )
        });
    }

    fn take_ics_import(&mut self) -> Option<Result<ImportResult, String>> {
        self.ics_import.take()
    }

    fn import_timetable(
        &mut self,
        calendar_id: &str,
        input: TimetableImportInput,
        _ctx: &egui::Context,
    ) {
        let Some(calendar) = parse_calendar(calendar_id) else {
            self.timetable_import = Some(Err("Chọn một lịch có thể ghi.".to_string()));
            return;
        };
        let store = self.store.clone();
        let dry_run = input.dry_run == Some(true);
        self.spawn(async move {
            Msg::Timetable(
                store
                    .import_timetable(calendar, input)
                    .await
                    .map(|preview| TimetableImportResult {
                        created: if dry_run { 0 } else { preview.valid_count },
                        skipped: preview.invalid_count,
                        valid_count: preview.valid_count,
                        invalid_count: preview.invalid_count,
                        entries: preview
                            .entries
                            .iter()
                            .filter_map(|e| {
                                serde_json::to_value(e)
                                    .ok()
                                    .and_then(|v| serde_json::from_value(v).ok())
                            })
                            .collect(),
                    })
                    .map_err(store_error_text),
            )
        });
    }

    fn take_timetable_import(&mut self) -> Option<Result<TimetableImportResult, String>> {
        self.timetable_import.take()
    }

    fn set_org_session(
        &mut self,
        server: &str,
        user_id: &str,
        client: Option<vietcal_client::Client>,
    ) {
        let session = client.map(|c| {
            (
                StoreOrgSource::VietCalendar {
                    server: server.trim_end_matches('/').to_string(),
                    user_id: user_id.to_string(),
                },
                c,
            )
        });
        self.store.set_org_session(session);
        self.org_follows = self.store.person_calendars().unwrap_or_default();
        self.org_overlays.clear();
        for search in [&mut self.sidebar_directory, &mut self.guest_directory] {
            search.begin("");
            search.groups.clear();
        }
        self.found_guests.clear();
    }

    fn org_follows(&self) -> Option<Vec<FollowedPerson>> {
        Some(
            self.org_follows
                .iter()
                .enumerate()
                .map(|(idx, f)| FollowedPerson {
                    id: f.id.to_string(),
                    name: f.person.name.clone(),
                    email: f.person.email.clone(),
                    department_id: None,
                    color_index: idx % crate::people::MAX_FOLLOWED_PEOPLE,
                    shown: f.visible,
                })
                .collect(),
        )
    }

    fn set_org_follow_visible(&mut self, follow_id: &str, visible: bool) {
        if let Some(id) = parse_calendar(follow_id) {
            let _ = self.store.set_person_calendar_visible(id, visible);
            self.org_follows = self.store.person_calendars().unwrap_or_default();
        }
    }

    fn org_search_people(&mut self, query: &str, _ctx: &egui::Context) {
        self.search_directory(DirectoryTarget::Sidebar, query);
    }

    fn org_search_groups(&self, query: &str) -> Vec<OrgSearchGroup> {
        self.sidebar_directory.groups(query)
    }

    fn search_guest_directory(&mut self, query: &str, _ctx: &egui::Context) {
        self.search_directory(DirectoryTarget::Guests, query);
    }

    fn guest_directory_groups(&self, query: &str) -> Vec<OrgSearchGroup> {
        self.guest_directory.groups(query)
    }

    fn org_add_person(
        &mut self,
        source: &OrgSource,
        person: &OrgPerson,
        _ctx: &egui::Context,
    ) -> Option<AddPersonOutcome> {
        let Some(store_source) = source.to_store() else {
            return Some(AddPersonOutcome::Failed(
                "Nguồn tài khoản chưa sẵn sàng.".to_string(),
            ));
        };
        let store_person = StorePerson {
            opaque_id: person.opaque_id.clone(),
            name: person.name.clone(),
            email: person.email.clone(),
        };
        let src_clone = source.clone();
        let store = self.store.clone();
        self.spawn(async move {
            let result = store
                .add_person_calendar(&store_source, &store_person)
                .await;
            Msg::OrgAdded {
                source: src_clone,
                result,
            }
        });
        Some(AddPersonOutcome::Pending)
    }

    fn take_org_add_result(&mut self) -> Option<AddPersonOutcome> {
        self.org_add_result.take()
    }

    fn org_request_consent(&mut self, source: &OrgSource, _ctx: &egui::Context) {
        let Some(store_source) = source.to_store() else {
            return;
        };
        self.org_consent_pending_query = Some(self.sidebar_directory.query.clone());
        let store = self.store.clone();
        let tx = self.tx.clone();
        let ctx = self.ctx.clone();
        self.rt.spawn(async move {
            let res = match store.begin_org_consent(&store_source).await {
                Ok(ConnectStep::Connected(_) | ConnectStep::NeedsCalendarChoice(_)) => Ok(()),
                Ok(ConnectStep::BrowserOpened(_)) => return,
                Err(err) => Err(store_error_text(err)),
            };
            let _ = tx.send(Msg::OrgConsent(res));
            ctx.request_repaint();
        });
    }

    fn fetch_overlays(
        &mut self,
        people: &[FollowedPerson],
        start: NaiveDate,
        end: NaiveDate,
        _with_busy: bool,
        _ctx: &egui::Context,
    ) {
        self.org_follows = self.store.person_calendars().unwrap_or_default();
        let start_utc = local_naive_to_utc(start.and_hms_opt(0, 0, 0).unwrap());
        let end_utc = local_naive_to_utc(
            (end + chrono::Duration::days(1))
                .and_hms_opt(0, 0, 0)
                .unwrap(),
        );
        let range = UtcRange {
            start: start_utc,
            end: end_utc,
        };
        let tasks: Vec<(FollowedPerson, CalendarId, FollowMode)> = self
            .org_follows
            .iter()
            .enumerate()
            .filter_map(|(idx, f)| {
                let id_str = f.id.to_string();
                let ui_person = people
                    .iter()
                    .find(|p| p.id == id_str || p.email.eq_ignore_ascii_case(&f.person.email))
                    .cloned()
                    .unwrap_or(FollowedPerson {
                        id: id_str,
                        name: f.person.name.clone(),
                        email: f.person.email.clone(),
                        department_id: None,
                        color_index: idx % crate::people::MAX_FOLLOWED_PEOPLE,
                        shown: f.visible,
                    });
                ui_person.shown.then_some((ui_person, f.id, f.mode))
            })
            .collect();
        if tasks.is_empty() {
            self.org_overlays.clear();
            return;
        }
        let store = self.store.clone();
        self.spawn(async move {
            let mut out = Vec::with_capacity(tasks.len());
            for (person, cal_id, fallback_mode) in tasks {
                let overlay = match store.person_calendar_occurrences(cal_id, range).await {
                    Ok(FollowOverlay::Details(items)) => PersonOverlay {
                        person,
                        access: PersonAccess::Details,
                        events: items.into_iter().filter_map(map_occurrence).collect(),
                        busy: Vec::new(),
                    },
                    Ok(FollowOverlay::BusyOnly(ranges)) => PersonOverlay {
                        person,
                        access: PersonAccess::Busy,
                        events: Vec::new(),
                        busy: ranges
                            .into_iter()
                            .map(|r| {
                                (
                                    r.start.with_timezone(&Local).naive_local(),
                                    r.end.with_timezone(&Local).naive_local(),
                                )
                            })
                            .collect(),
                    },
                    Ok(FollowOverlay::Denied) => PersonOverlay {
                        person,
                        access: PersonAccess::None,
                        events: Vec::new(),
                        busy: Vec::new(),
                    },
                    Err(_) => PersonOverlay {
                        person,
                        access: match fallback_mode {
                            FollowMode::Details => PersonAccess::Details,
                            FollowMode::BusyOnly => PersonAccess::Busy,
                        },
                        events: Vec::new(),
                        busy: Vec::new(),
                    },
                };
                out.push(overlay);
            }
            Msg::OrgOverlays(out)
        });
    }

    fn get_overlays(&self) -> &[PersonOverlay] {
        &self.org_overlays
    }

    fn org_free_busy(
        &mut self,
        start: NaiveDateTime,
        end: NaiveDateTime,
        subjects: &[String],
        _ctx: &egui::Context,
    ) {
        let range = UtcRange {
            start: local_naive_to_utc(start),
            end: local_naive_to_utc(end),
        };
        let resolved = self.free_busy_subjects(subjects);
        let store = self.store.clone();
        self.spawn(async move {
            let query_subjects: Vec<Subject> =
                resolved.iter().filter_map(|(_, s)| s.clone()).collect();
            let results = if query_subjects.is_empty() {
                Vec::new()
            } else {
                store.free_busy(range, &query_subjects).await
            };
            let mut iter = results.into_iter();
            let mut map = HashMap::new();
            for (email, subj) in resolved {
                let avail = if subj.is_some() {
                    match iter.next() {
                        Some(Availability::Known(ranges)) => SubjectAvailability::Known(
                            ranges
                                .into_iter()
                                .map(|r| {
                                    (
                                        r.start.with_timezone(&Local).naive_local(),
                                        r.end.with_timezone(&Local).naive_local(),
                                    )
                                })
                                .collect(),
                        ),
                        Some(Availability::Denied) => SubjectAvailability::Denied,
                        Some(Availability::Unavailable) | None => {
                            SubjectAvailability::Unavailable("Không đọc được lịch bận.".to_string())
                        }
                    }
                } else {
                    SubjectAvailability::Unavailable(
                        "Không rõ lịch ngoài danh bạ đã kết nối.".to_string(),
                    )
                };
                map.insert(email, avail);
            }
            Msg::OrgFreeBusy(map)
        });
    }

    fn org_take_free_busy(&mut self) -> Option<HashMap<String, SubjectAvailability>> {
        self.org_free_busy_result.take()
    }

    fn contacts(&self) -> &[Contact] {
        &self.contacts
    }

    fn create_contact(&mut self, input: ContactInput, _ctx: &egui::Context) {
        let result = self.store.save_contact(None, &input);
        self.contacts_changed(result, "Đã lưu liên hệ.");
    }

    fn update_contact(&mut self, id: &str, input: ContactInput, _ctx: &egui::Context) {
        let result = self.store.save_contact(Some(id), &input);
        self.contacts_changed(result, "Đã lưu liên hệ.");
    }

    fn delete_contact(&mut self, id: &str, _ctx: &egui::Context) {
        let result = self.store.delete_contact(id);
        self.contacts_changed(result, "Đã xóa liên hệ.");
    }

    fn take_contact_feedback(&mut self) -> Option<Result<String, String>> {
        self.contact_feedback.pop_front()
    }

    fn working_hours(&self) -> Vec<Window> {
        self.working_hours.clone()
    }

    fn set_working_hours(&mut self, hours: Vec<Window>) {
        let saved = serde_json::to_string(&hours)
            .map_err(StoreError::from)
            .and_then(|value| self.store.set_working_hours(&value));
        match saved {
            Ok(()) => self.working_hours = hours,
            Err(err) => self.error = Some(store_error_text(err)),
        }
    }

    /// Without a server `user_ids` holds the guests' email addresses.
    fn fetch_suggestions(&mut self, input: AvailabilityInput, _ctx: &egui::Context) {
        self.suggestion_seq += 1;
        self.suggestions = None;
        let seq = self.suggestion_seq;
        let parse =
            |s: &str| chrono::DateTime::parse_from_rfc3339(s).map(|t| t.with_timezone(&Utc));
        let (Ok(start), Ok(end)) = (parse(&input.range.start), parse(&input.range.end)) else {
            self.suggestions = Some(Ok(Vec::new()));
            return;
        };
        let guests: Vec<Subject> = self
            .free_busy_subjects(&input.user_ids)
            .into_iter()
            .filter_map(|(_, subject)| subject)
            .collect();
        let calendars: Vec<CalendarId> = self
            .calendars
            .iter()
            .filter_map(|c| parse_calendar(&c.id))
            .collect();
        let hours = self.working_hours.clone();
        let store = self.store.clone();
        self.spawn(async move {
            let local = |t: chrono::DateTime<Utc>| t.with_timezone(&Local).naive_local();
            let mut busy = Vec::new();
            for calendar in calendars {
                let range = Range {
                    start: input.range.start.clone(),
                    end: input.range.end.clone(),
                };
                let items = match store.occurrences(calendar, range).await {
                    Ok(items) => items,
                    Err(err) => return Msg::Suggestions(seq, Err(store_error_text(err))),
                };
                busy.extend(
                    items
                        .into_iter()
                        // A meeting the user declined does not take their time.
                        .filter(|(item, _)| item.busy && item.answer != Some(Answer::No))
                        .filter_map(|(item, _)| map_occurrence(item))
                        .map(|occ| match occ.when {
                            crate::data::When::Timed { start, end } => (start, end),
                            crate::data::When::AllDay {
                                start_date,
                                end_date_exclusive,
                            } => (
                                start_date.and_time(chrono::NaiveTime::MIN),
                                end_date_exclusive.and_time(chrono::NaiveTime::MIN),
                            ),
                        }),
                );
            }
            if !guests.is_empty() {
                for found in store.free_busy(UtcRange { start, end }, &guests).await {
                    if let Availability::Known(ranges) = found {
                        busy.extend(ranges.into_iter().map(|r| (local(r.start), local(r.end))));
                    }
                }
            }
            let slots = crate::hours::free_slots(
                &hours,
                local(start).date(),
                local(end).date(),
                input.duration_minutes,
                &busy,
            );
            Msg::Suggestions(
                seq,
                Ok(slots
                    .into_iter()
                    .filter_map(|(start, end)| crate::hours::zoned_slot(&Local, start, end))
                    .collect()),
            )
        });
    }

    fn take_suggestions(&mut self) -> Option<Result<Vec<Range>, String>> {
        self.suggestions.take()
    }
}

fn local_naive_to_utc(dt: NaiveDateTime) -> chrono::DateTime<Utc> {
    Local
        .from_local_datetime(&dt)
        .earliest()
        .map(|d| d.with_timezone(&Utc))
        .unwrap_or_else(|| Utc.from_utc_datetime(&dt))
}

/// Placeholder before the device store is opened (first frame) or when it cannot be opened.
pub struct EmptySource;

impl CalendarSource for EmptySource {
    fn list_calendars(&self) -> Vec<Calendar> {
        Vec::new()
    }
    fn list_occurrences(&self, _start: NaiveDate, _end: NaiveDate) -> Vec<Occurrence> {
        Vec::new()
    }
}

#[cfg(test)]
mod not_found_tests {
    use super::*;

    fn open_source(tag: &str) -> (DeviceSource, tokio::runtime::Runtime) {
        let rt = tokio::runtime::Builder::new_multi_thread()
            .enable_all()
            .build()
            .unwrap();
        let root = std::env::temp_dir().join(format!("vietcal-local-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let source = DeviceSource::open(root, rt.handle().clone(), &egui::Context::default())
            .expect("open store");
        (source, rt)
    }

    // Retry ("Thử lại") must clear the shown error and reload, not leave the popup stuck.
    #[test]
    fn retry_clears_error() {
        let (mut source, _rt) = open_source("retry");
        source.tx.send(Msg::Failed("lỗi".into())).unwrap();
        source.poll();
        assert_eq!(source.error(), Some("lỗi"));
        source.refresh(&egui::Context::default());
        assert_eq!(source.error(), None);
        assert!(source.requested_range.is_none());
    }

    // An event that vanished from the store (deleted/moved remotely) is dropped silently
    // instead of raising "Không tìm thấy sự kiện".
    #[test]
    fn vanished_event_is_dropped_without_error() {
        let (mut source, _rt) = open_source("gone");
        source
            .event_calendar
            .insert("e1".into(), CalendarId::from_str(&uuid_str()).unwrap());
        source.fetch_event("e1", None, &egui::Context::default());
        for _ in 0..100 {
            source.poll();
            if !source.owns_event("e1") {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        assert!(!source.owns_event("e1"), "stale selection forgotten");
        assert_eq!(source.error(), None);
    }

    #[test]
    fn guest_directory_results_do_not_replace_sidebar_search() {
        let (mut source, _rt) = open_source("directory-results");
        let send_result = |source: &mut DeviceSource, target, query, name: &str| {
            let seq = source.directory_search(target).begin(query);
            source
                .tx
                .send(Msg::OrgSearch {
                    target,
                    seq,
                    groups: vec![PeopleGroup {
                        source: StoreOrgSource::Google(vietcal_store::DEVICE_ACCOUNT),
                        label: "Company directory".into(),
                        status: vietcal_store::GroupStatus::Ready,
                        people: vec![StorePerson {
                            opaque_id: name.into(),
                            name: name.into(),
                            email: format!("{query}@example.com"),
                        }],
                    }],
                })
                .unwrap();
        };

        send_result(&mut source, DirectoryTarget::Sidebar, "an", "An");
        send_result(&mut source, DirectoryTarget::Guests, "binh", "Bình");
        source.poll();

        assert_eq!(source.org_search_groups("an")[0].people[0].name, "An");
        assert_eq!(
            source.guest_directory_groups("binh")[0].people[0].name,
            "Bình"
        );
        assert!(source.org_search_groups("binh").is_empty());
        assert!(source.guest_directory_groups("an").is_empty());

        // A guest picked from an earlier search can still be asked for free/busy.
        send_result(&mut source, DirectoryTarget::Guests, "chi", "Chi");
        source.poll();
        let guests = [
            "Binh@example.com".to_string(),
            "chi@example.com".to_string(),
        ];
        assert!(
            source
                .free_busy_subjects(&guests)
                .iter()
                .all(|(_, subject)| subject.is_some())
        );
    }

    #[test]
    fn a_second_answer_is_sent_after_the_first() {
        use vietcal_client::{Reply, Response};
        let (mut source, _rt) = open_source("reply");
        let calendar = CalendarId::from_str(&uuid_str()).unwrap();
        source.event_calendar.insert("e1".into(), calendar);
        let reply = |answer| Response {
            answer,
            note: String::new(),
        };
        let meeting = ("e1".to_string(), "k".to_string());
        assert!(source.respond_provider_rsvp("e1", "k", reply(Reply::Yes)));
        assert!(source.respond_provider_rsvp("e1", "k", reply(Reply::No)));
        assert_eq!(
            source.pending_meeting_replies[&meeting],
            Some(reply(Reply::No))
        );
        let mut feedback = None;
        for _ in 0..200 {
            source.poll();
            feedback = source.take_rsvp_feedback();
            if feedback.is_some() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        assert!(feedback.is_some());
        assert!(source.pending_meeting_replies.is_empty());
        assert!(
            source.take_rsvp_feedback().is_none(),
            "one result, the last"
        );
    }

    #[test]
    fn a_form_keeps_guests_a_sync_brought_after_it_was_opened() {
        let (source, rt) = open_source("merge");
        let calendar = vietcal_store::DEVICE_CALENDAR;
        let guest = |email: &str| Guest {
            email: email.into(),
            name: None,
        };
        // A sync brought D after the form was opened with A and B; the user swapped B for C.
        let list = |names: &[&str]| names.iter().map(|name| guest(name)).collect::<Vec<_>>();
        assert_eq!(
            merged_guests(
                list(&["A@x.test", "b@x.test", "d@x.test"]),
                &list(&["a@x.test", "b@x.test"]),
                &list(&["a@x.test", "c@x.test"]),
            ),
            list(&["A@x.test", "d@x.test", "c@x.test"])
        );
        // The guest list was not read yet when the form was opened.
        assert_eq!(
            merged_guests(list(&["a@x.test"]), &[], &[]),
            list(&["a@x.test"])
        );
        rt.block_on(async {
            let day = NaiveDate::from_ymd_opt(2026, 12, 13).unwrap();
            let mut quick = crate::widgets::popovers::QuickCreateState::new(
                day,
                540,
                600,
                egui::Rect::NOTHING,
                calendar.to_string(),
            );
            quick.title = "Họp".into();
            let created = source
                .store
                .create_event(calendar, quick.to_event_input("Asia/Ho_Chi_Minh"))
                .await
                .unwrap()
                .event;
            // Opened with B, which the web removed since then; the user adds C.
            let mut opened = created.clone();
            opened.guests = vec![guest("b@example.test")];
            let mut input = event_to_input(&opened);
            input.guests.push(guest("c@example.test"));
            let merged = merged_edit(&source.store, calendar, &created.id, None, &opened, &input)
                .await
                .unwrap();
            assert_eq!(merged.guests, vec![guest("c@example.test")]);
            assert_eq!(merged.title, "Họp");
        });
    }

    fn uuid_str() -> String {
        "00000000-0000-0000-0000-000000000001".to_string()
    }
}

//! Device-first calendar source: the device calendar and every linked read-only account live in the
//! local `vietcal-store`, so the workspace opens without any server or sign-in.

use crate::data::{
    Calendar, CalendarGroup, CalendarSource, EffectiveRole, MutationOutcome, Occurrence,
    map_occurrence,
};
use chrono::{Datelike, NaiveDate, TimeZone};
use std::collections::{HashMap, VecDeque};
use std::path::PathBuf;
use std::str::FromStr;
use std::sync::mpsc;
use tokio::runtime::Handle;
use vietcal_client::{
    Event as ApiEvent, EventInput, ImportResult, Range, Scope, TimetableImportInput,
    TimetableImportResult,
};
use vietcal_store::{
    AccountId, AccountView, CalendarId, ConnectRequest, DEVICE_ACCOUNT, EventMutation, Provider,
    Secret, Store, StoreError, SyncState,
};

pub use vietcal_store::{Provider as AccountProvider, SyncState as AccountSyncState};

/// Calendar colours cycle through the VietCalendar palette (jade, indigo, terracotta, plum, ocean).
const PALETTE: [&str; 5] = ["#0f6e5c", "#4b55b8", "#a8501f", "#8e3f8c", "#1d6a96"];

/// One account with its calendars, as shown in the sidebar and account settings.
#[derive(Debug, Clone)]
pub struct AccountGroup {
    pub id: AccountId,
    pub label: String,
    pub provider: Provider,
    pub state: SyncState,
    pub last_success: Option<String>,
    pub calendar_ids: Vec<String>,
    /// `(calendar id, name, selected for refresh)`; CalDAV accounts let the user choose.
    pub calendars: Vec<(String, String, bool)>,
}

impl AccountGroup {
    pub fn is_device(&self) -> bool {
        self.id == DEVICE_ACCOUNT
    }
}

/// Short Vietnamese provider names used in group headings and the settings list.
pub fn provider_name(provider: Provider) -> &'static str {
    match provider {
        Provider::Device => "Thiết bị này",
        Provider::GoogleFeed => "Google",
        Provider::OutlookFeed => "Outlook",
        Provider::ICloud => "iCloud",
        Provider::CalDav => "CalDAV",
        Provider::Feed => "Lịch .ics",
    }
}

/// Plain-language sync status (never exposes URLs or credentials).
pub fn sync_status_text(group: &AccountGroup) -> String {
    match group.state {
        SyncState::Local => "Lưu trên máy".to_string(),
        SyncState::Idle => match group.last_success.as_deref().and_then(short_time) {
            Some(t) => format!("Chỉ đọc · Đã đồng bộ lúc {t}"),
            None => "Chỉ đọc · Chưa đồng bộ".to_string(),
        },
        SyncState::Refreshing => "Đang làm mới…".to_string(),
        SyncState::Offline => "Không có kết nối · Hiển thị dữ liệu đã lưu".to_string(),
        SyncState::ReauthRequired => "Cần xác thực lại".to_string(),
        SyncState::KeychainLocked => "Kho khóa của hệ điều hành đang bị khóa".to_string(),
        SyncState::Error => "Làm mới lỗi · Hiển thị dữ liệu đã lưu".to_string(),
    }
}

fn short_time(rfc3339: &str) -> Option<String> {
    let dt = chrono::DateTime::parse_from_rfc3339(rfc3339).ok()?;
    Some(
        dt.with_timezone(&chrono::Local)
            .format("%H:%M %d/%m")
            .to_string(),
    )
}

/// User-facing text for a store error (Vietnamese, no secrets).
pub fn store_error_text(err: StoreError) -> String {
    match err {
        StoreError::ReadOnly => "Lịch này chỉ đọc.".to_string(),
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
        StoreError::RetryAfter(_) => "Máy chủ yêu cầu thử lại sau ít phút.".to_string(),
    }
}

/// What the user typed into an account form. Secrets are wrapped as soon as they leave the UI.
pub enum AccountRequest {
    GoogleFeed {
        label: String,
        url: String,
    },
    OutlookFeed {
        label: String,
        url: String,
    },
    Feed {
        label: String,
        url: String,
    },
    ICloud {
        username: String,
        app_password: String,
    },
    CalDav {
        server: String,
        username: String,
        password: String,
    },
}

impl AccountRequest {
    fn into_store(self) -> ConnectRequest {
        match self {
            Self::GoogleFeed { label, url } => ConnectRequest::GoogleFeed {
                label,
                url: Secret::new(url),
            },
            Self::OutlookFeed { label, url } => ConnectRequest::OutlookFeed {
                label,
                url: Secret::new(url),
            },
            Self::Feed { label, url } => ConnectRequest::Feed {
                label,
                url: Secret::new(url),
            },
            Self::ICloud {
                username,
                app_password,
            } => ConnectRequest::ICloud {
                username,
                app_password: Secret::new(app_password),
            },
            Self::CalDav {
                server,
                username,
                password,
            } => ConnectRequest::CalDav {
                server: Secret::new(server),
                username,
                password: Secret::new(password),
            },
        }
    }
}

enum Msg {
    Accounts(Vec<(AccountView, Vec<vietcal_store::CalendarView>)>),
    Occurrences {
        range: (NaiveDate, NaiveDate),
        items: Vec<vietcal_client::Occurrence>,
    },
    Fetched(Box<ApiEvent>),
    Mutated(Box<MutationOutcome>),
    Failed(String),
    Connected(Result<(), String>),
    Removed(Result<(), String>),
    Imported(Result<ImportResult, String>),
    Timetable(Result<TimetableImportResult, String>),
    Refreshed,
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
    events_cache: HashMap<String, ApiEvent>,
    fetched: VecDeque<ApiEvent>,
    mutations: VecDeque<MutationOutcome>,
    error: Option<String>,
    connect_result: Option<Result<(), String>>,
    remove_result: Option<Result<(), String>>,
    ics_import: Option<Result<ImportResult, String>>,
    timetable_import: Option<Result<TimetableImportResult, String>>,
    refreshing: usize,
    sync_task: Option<tokio::task::JoinHandle<()>>,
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
            events_cache: HashMap::new(),
            fetched: VecDeque::new(),
            mutations: VecDeque::new(),
            error: None,
            connect_result: None,
            remove_result: None,
            ics_import: None,
            timetable_import: None,
            refreshing: 0,
            sync_task: None,
        };
        // The device group is available immediately, even before linked accounts load.
        if let Ok(accounts) = source.rt.block_on(load_accounts(&source.store)) {
            source.apply_accounts(accounts);
        }
        source.spawn_change_listener();
        let guard = source.rt.enter();
        source.sync_task = Some(source.store.start_sync());
        drop(guard);
        Ok(source)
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
            while let Ok(_) | Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) =
                changes.recv().await
            {
                // Coalesce bursts, then requery (UI requeries after missed notifications).
                tokio::time::sleep(std::time::Duration::from_millis(150)).await;
                while changes.try_recv().is_ok() {}
                match load_accounts(&store).await {
                    Ok(items) => {
                        let _ = tx.send(Msg::Accounts(items));
                    }
                    Err(err) => {
                        let _ = tx.send(Msg::Failed(store_error_text(err)));
                    }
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
            let mut group = AccountGroup {
                id: account.id,
                label: if is_device {
                    "Thiết bị này".to_string()
                } else {
                    account.label.clone()
                },
                provider: account.provider,
                state: account.sync_state,
                last_success: account.last_success.clone(),
                calendar_ids: Vec::new(),
                calendars: Vec::new(),
            };
            for cal in cals {
                let id = cal.id.to_string();
                let color = PALETTE[calendars.len() % PALETTE.len()].to_string();
                let visible = cal.selected;
                calendars.push(Calendar {
                    id: id.clone(),
                    name: if is_device {
                        "Cá nhân".to_string()
                    } else {
                        cal.label
                    },
                    color,
                    group: CalendarGroup::Mine,
                    visible,
                    effective_role: if cal.writable {
                        EffectiveRole::Edit
                    } else {
                        EffectiveRole::Details
                    },
                    owner_id: account.id.to_string(),
                    resource_id: None,
                });
                ids.insert(id.clone(), cal.id);
                group.calendars.push((
                    id.clone(),
                    calendars[calendars.len() - 1].name.clone(),
                    cal.selected,
                ));
                group.calendar_ids.push(id);
            }
            groups.push(group);
        }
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
    pub fn refresh_all_accounts(&mut self) {
        let ids: Vec<AccountId> = self
            .groups
            .iter()
            .filter(|g| !g.is_device())
            .map(|g| g.id)
            .collect();
        for id in ids {
            CalendarSource::refresh_account(self, id);
        }
    }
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
        let mut calendars_changed = false;
        while let Ok(msg) = self.rx.try_recv() {
            match msg {
                Msg::Accounts(items) => {
                    self.apply_accounts(items);
                    self.loaded_range = None;
                    self.requested_range = None;
                    calendars_changed = true;
                }
                Msg::Occurrences { range, items } => {
                    if self.requested_range == Some(range) {
                        self.loaded_range = Some(range);
                    }
                    for item in &items {
                        if let Some(id) = parse_calendar(&item.calendar_id) {
                            self.event_calendar.insert(item.event_id.clone(), id);
                        }
                    }
                    self.occurrences = items.into_iter().filter_map(map_occurrence).collect();
                }
                Msg::Fetched(event) => {
                    self.events_cache.insert(event.id.clone(), (*event).clone());
                    self.fetched.push_back(*event);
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
                Msg::Failed(err) => self.error = Some(err),
                Msg::Connected(res) => {
                    self.connect_result = Some(res);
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
        self.refresh_all_accounts();
    }

    fn connect_account(&mut self, request: AccountRequest) {
        let store = self.store.clone();
        self.spawn(async move {
            Msg::Connected(
                store
                    .connect(request.into_store())
                    .await
                    .map(|_| ())
                    .map_err(store_error_text),
            )
        });
    }

    fn take_connect_result(&mut self) -> Option<Result<(), String>> {
        self.connect_result.take()
    }

    fn refresh_account(&mut self, account: AccountId) {
        let store = self.store.clone();
        self.refreshing += 1;
        self.spawn(async move {
            let _ = store.refresh(account).await;
            Msg::Refreshed
        });
    }

    fn remove_account(&mut self, account: AccountId) {
        let store = self.store.clone();
        self.spawn(
            async move { Msg::Removed(store.remove(account).await.map_err(store_error_text)) },
        );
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

    fn get_cached_event(&self, event_id: &str) -> Option<ApiEvent> {
        self.events_cache.get(event_id).cloned()
    }

    fn fetch_event(&mut self, event_id: &str, _instance_key: Option<&str>, _ctx: &egui::Context) {
        let Some(calendar) = self.event_calendar.get(event_id).copied() else {
            return;
        };
        let store = self.store.clone();
        let id = event_id.to_string();
        self.spawn(async move {
            match store.history(calendar, &id).await {
                Ok(revs) => match revs.into_iter().next() {
                    Some(rev) => Msg::Fetched(Box::new(rev.event)),
                    None => Msg::Failed("Không tìm thấy sự kiện.".to_string()),
                },
                Err(err) => Msg::Failed(store_error_text(err)),
            }
        });
    }

    fn take_fetched_event(&mut self) -> Option<ApiEvent> {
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
        _previous: Option<ApiEvent>,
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
            let latest = match store.history(calendar, &id).await {
                Ok(revs) => revs.into_iter().next(),
                Err(err) => return Msg::Failed(store_error_text(err)),
            };
            let Some(latest) = latest else {
                return Msg::Failed("Không tìm thấy sự kiện.".to_string());
            };
            match store
                .mutate(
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
                Ok(rev) => Msg::Mutated(Box::new(MutationOutcome::Updated {
                    scope,
                    previous: Some(Box::new(latest.event)),
                    current: Box::new(rev.event),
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
            let latest = match store.history(calendar, &id).await {
                Ok(revs) => revs.into_iter().next(),
                Err(err) => return Msg::Failed(store_error_text(err)),
            };
            let Some(latest) = latest else {
                return Msg::Failed("Không tìm thấy sự kiện.".to_string());
            };
            match store
                .mutate(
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
                Ok(_) => Msg::Mutated(Box::new(MutationOutcome::Deleted {
                    scope,
                    event_id: id,
                    previous: Some(Box::new(latest.event)),
                })),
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

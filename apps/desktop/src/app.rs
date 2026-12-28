use crate::auth::{
    AuthEvent, AuthSession, KeyringTokenStore, TokenStore, default_server_url, has_feco_oidc_env,
    spawn_dev_login, spawn_feco_pkce_login, spawn_launch_code_auth, spawn_startup_auth,
};
use crate::cache::wipe_account_cache;
use crate::data::{
    AttendeeAnswer, BIRTHDAYS_CALENDAR_ID, Calendar, CalendarSource, EffectiveRole,
    InMemoryFixtureSource, MutationOutcome, Occurrence, VietCalClientSource, When,
    birthdays_calendar, event_to_input, format_local_rfc3339,
};
use crate::fonts::{font_bold, font_medium};
use crate::hours::HoursForm;
use crate::icons::paint_vietcalendar_logo;
use crate::local::{
    AccountGroup, DeviceSource, EmptySource, calendar_kind, default_store_root, store_error_text,
};
use crate::lunar::{LunarDisplayMode, load_lunar_mode_from, save_lunar_mode_to};
use crate::notifications::AlarmManager;
use crate::org::{AddPersonOutcome, OrgPerson, OrgSource};
use crate::people::{FollowedPerson, load_followed_people, save_followed_people};
use crate::single_instance::SingleInstancePrimary;
use crate::theme::{ThemeMode, ThemeTokens, apply_theme, ds};
use crate::views::agenda::show_agenda_view;
use crate::views::month::show_month_view;
use crate::views::time_grid::{DraftSlot, TimeGridDragState, TimeGridOptions, show_time_grid};
use crate::views::year::show_year_view;
use crate::views::{CalendarView, monday_of_week, shift_months};
use crate::widgets::accounts::{
    AccountDialogAction, AccountDialogState, AccountScreen, FecoForm, ShareForm,
    show_account_dialog,
};
use crate::widgets::d3::{
    BellPanelAction, ConflictAction, ContactsDialogState, HistoryAction, HistoryDialogState,
    IcsDialogState, SubscriptionDialogState, TimetableDialogState, show_bell_panel,
    show_conflict_dialog, show_contacts_dialog, show_history_dialog, show_ics_dialog,
    show_subscription_dialog, show_timetable_dialog,
};
use crate::widgets::editor::{
    EventEditorAction, EventEditorState, computer_zone, show_event_editor,
};
use crate::widgets::help::{
    ManualState, TourAnchors, TourState, load_tour_seen, save_tour_seen, show_manual_window,
    show_shortcuts_dialog, show_tour_overlay,
};
use crate::widgets::popovers::{
    EventPopoverAction, EventPopoverState, QuickCreateAction, QuickCreateState, ScopeActionKind,
    ScopeDialogResult, ScopeDialogState, show_event_popover, show_quick_create_popover,
    show_scope_dialog,
};
use crate::widgets::vs::{VsButtonVariant, VsTone, vs_button, vs_dialog_frame, vs_message};
use crate::widgets::{HeaderState, SidebarState, show_header, show_sidebar};
use crate::workspace::Workspace;
use chrono::{Datelike, Duration, Local, NaiveDate, NaiveDateTime, NaiveTime, Timelike};
use egui::{Color32, Frame, Key, Margin, Rect, RichText, Stroke, vec2};
use std::collections::{HashMap, HashSet};
use std::sync::{Arc, mpsc};
use tokio::runtime::Runtime;
use vietcal_client::{Event as ApiEvent, EventInput, Scope, Timed as ApiTimed, When as ApiWhen};
use vietcal_store::UndoPoint;

#[cfg(test)]
mod tests;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AuthUiState {
    Fixture,
    /// Device-first workspace: the calendar is open without any server session.
    Local,
    Checking,
    SignIn,
    Submitting,
    SignedIn,
}

#[derive(Debug, Clone)]
enum UndoEntry {
    Created {
        event_id: String,
    },
    Updated {
        event_id: String,
        scope: Scope,
        instance_key: Option<String>,
        previous: ApiEvent,
    },
    Deleted {
        previous: ApiEvent,
    },
    Restore(UndoPoint),
}

#[derive(Debug, Clone)]
enum PendingScopePayload {
    Edit {
        event_id: String,
        instance_key: Option<String>,
        input: Box<EventInput>,
        previous: Option<Box<ApiEvent>>,
    },
    Delete {
        event_id: String,
        instance_key: Option<String>,
        previous: Option<Box<ApiEvent>>,
    },
}

#[derive(Debug, Clone)]
struct PendingScopeAction {
    dialog: ScopeDialogState,
    payload: PendingScopePayload,
}

pub struct VietCalendarApp {
    rt: Option<Runtime>,
    token_store: Arc<dyn TokenStore>,
    auth_state: AuthUiState,
    auth_tx: mpsc::Sender<AuthEvent>,
    auth_rx: mpsc::Receiver<AuthEvent>,
    auth_error: Option<String>,
    auth_status: Option<String>,
    startup_auth_started: bool,
    single_instance: Option<SingleInstancePrimary>,
    single_instance_ctx_set: bool,
    session: Option<AuthSession>,
    pub server_url: String,
    hours_form: HoursForm,
    pub login_email: String,
    pub login_password: String,

    source: Box<dyn CalendarSource>,
    calendars: Vec<Calendar>,

    // Device-first workspace (accounts, contexts)
    device_first: bool,
    device_pending: bool,
    store_root: Option<std::path::PathBuf>,
    prefs_dir: Option<std::path::PathBuf>,
    activate_feco_on_auth: bool,
    account_groups: Vec<AccountGroup>,
    collapsed_groups: HashSet<String>,
    pub account_dialog: AccountDialogState,
    pub theme_mode: ThemeMode,
    pub lunar_mode: LunarDisplayMode,
    pub view: CalendarView,
    pub anchor_date: NaiveDate,
    pub mini_month_date: NaiveDate,
    pub today: NaiveDate,
    pub now_time: NaiveTime,
    pub sidebar_open: bool,
    view_menu_open: bool,
    settings_menu_open: bool,
    help_menu_open: bool,
    create_menu_open: bool,
    auto_scroll_to_now: bool,
    people_query: String,
    my_calendars_open: bool,
    other_calendars_open: bool,
    pub show_birthdays: bool,
    pub status_hint: Option<String>,
    fonts_configured: bool,

    // D2 authoring, drag, undo & help state
    quick_create: Option<QuickCreateState>,
    event_popover: Option<EventPopoverState>,
    pub event_editor: Option<EventEditorState>,
    scope_dialog: Option<PendingScopeAction>,
    /// A drag waiting for the occurrence to be read: occurrence, new start and end.
    pending_drag: Option<(Occurrence, NaiveDateTime, NaiveDateTime)>,
    time_grid_drag: TimeGridDragState,
    undo_stack: Vec<UndoEntry>,
    undo_snackbar: Option<String>,
    suppress_next_undo_push: bool,
    pub shortcuts_open: bool,
    pub manual: ManualState,
    pub tour: TourState,
    tour_anchors: TourAnchors,

    // D3 collaboration, overlays, ICS & native notifications
    pub followed_people: Vec<FollowedPerson>,
    bell_menu_open: bool,
    bell_btn_rect: Rect,
    pub ics_dialog: IcsDialogState,
    pub contacts_dialog: ContactsDialogState,
    pub timetable_dialog: TimetableDialogState,
    pub subscription_dialog: SubscriptionDialogState,
    pub last_opened_meeting_url: Option<String>,
    pub alarm_manager: AlarmManager,
    people_debounce_until: Option<std::time::Instant>,
    last_overlay_key: String,

    // D4 offline history & deep links
    pub history_dialog: HistoryDialogState,
    pub pending_deep_link: Option<DeepLinkTarget>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeepLinkTarget {
    pub event_id: String,
    pub instance_key: Option<String>,
}

pub fn parse_deep_link(uri: &str) -> Option<DeepLinkTarget> {
    let rest = uri.trim().strip_prefix("vietcalendar://")?;
    let (path, query) = rest.split_once('?').unwrap_or((rest, ""));
    let segments: Vec<&str> = path.split('/').filter(|s| !s.is_empty()).collect();
    let event_id = match segments.as_slice() {
        ["event", id] | ["events", id] if !id.is_empty() => (*id).to_string(),
        _ => return None,
    };
    let instance_key = query
        .split('&')
        .filter_map(|kv| kv.split_once('='))
        .find(|(k, _)| *k == "instanceKey" || *k == "instance_key")
        .map(|(_, v)| v.to_string())
        .filter(|v| !v.is_empty());
    Some(DeepLinkTarget {
        event_id,
        instance_key,
    })
}

fn startup_view() -> CalendarView {
    match std::env::var("VIETCALENDAR_INITIAL_VIEW")
        .unwrap_or_default()
        .trim()
        .to_ascii_lowercase()
        .as_str()
    {
        "day" => CalendarView::Day,
        "month" => CalendarView::Month,
        "year" => CalendarView::Year,
        "agenda" => CalendarView::Agenda,
        _ => CalendarView::Week,
    }
}

fn startup_deep_link() -> Option<DeepLinkTarget> {
    if let Ok(raw) = std::env::var("VIETCALENDAR_DEEP_LINK")
        && let Some(target) = parse_deep_link(&raw)
    {
        return Some(target);
    }
    std::env::args()
        .skip(1)
        .find_map(|arg| parse_deep_link(&arg))
}

impl Default for VietCalendarApp {
    fn default() -> Self {
        let now = Local::now();
        Self::device_first(now.date_naive(), now.time())
    }
}

impl VietCalendarApp {
    /// Fixture-backed constructor used by UI snapshot/layout tests.
    pub fn new(today: NaiveDate, now_time: NaiveTime) -> Self {
        let source = Box::new(InMemoryFixtureSource::new(today));
        Self::with_source(today, now_time, source)
    }

    pub fn with_source(
        today: NaiveDate,
        now_time: NaiveTime,
        source: Box<dyn CalendarSource>,
    ) -> Self {
        let calendars = source.list_calendars();
        let account_groups = source.account_groups();
        let (auth_tx, auth_rx) = mpsc::channel();
        Self {
            rt: None,
            token_store: Arc::new(KeyringTokenStore),
            auth_state: AuthUiState::Fixture,
            auth_tx,
            auth_rx,
            auth_error: None,
            auth_status: None,
            startup_auth_started: true,
            single_instance: None,
            single_instance_ctx_set: false,
            session: None,
            server_url: default_server_url(),
            hours_form: HoursForm::default(),
            login_email: String::new(),
            login_password: String::new(),
            source,
            calendars,
            device_first: false,
            device_pending: false,
            store_root: None,
            prefs_dir: None,
            activate_feco_on_auth: false,
            account_groups,
            collapsed_groups: HashSet::new(),
            account_dialog: AccountDialogState::default(),
            theme_mode: ThemeMode::Light,
            lunar_mode: LunarDisplayMode::EveryDay,
            view: CalendarView::Week,
            anchor_date: today,
            mini_month_date: today,
            today,
            now_time,
            sidebar_open: true,
            view_menu_open: false,
            settings_menu_open: false,
            help_menu_open: false,
            create_menu_open: false,
            auto_scroll_to_now: true,
            people_query: String::new(),
            my_calendars_open: true,
            other_calendars_open: true,
            show_birthdays: true,
            status_hint: None,
            fonts_configured: false,
            quick_create: None,
            event_popover: None,
            event_editor: None,
            scope_dialog: None,
            pending_drag: None,
            time_grid_drag: TimeGridDragState::default(),
            undo_stack: Vec::new(),
            undo_snackbar: None,
            suppress_next_undo_push: false,
            shortcuts_open: false,
            manual: ManualState::default(),
            tour: TourState::default(),
            tour_anchors: TourAnchors::default(),
            followed_people: Vec::new(),
            bell_menu_open: false,
            bell_btn_rect: Rect::NOTHING,
            ics_dialog: IcsDialogState::default(),
            contacts_dialog: ContactsDialogState::default(),
            timetable_dialog: TimetableDialogState::default(),
            subscription_dialog: SubscriptionDialogState::default(),
            last_opened_meeting_url: None,
            alarm_manager: AlarmManager::os_default(),
            people_debounce_until: None,
            last_overlay_key: String::new(),
            history_dialog: HistoryDialogState::default(),
            pending_deep_link: None,
        }
    }

    /// Device-first app: opens the local calendar immediately; F-Eco is optional.
    pub fn device_first(today: NaiveDate, now_time: NaiveTime) -> Self {
        Self::device_first_with_options(
            today,
            now_time,
            default_server_url(),
            Arc::new(KeyringTokenStore),
            None,
        )
    }

    pub fn device_first_with_options(
        today: NaiveDate,
        now_time: NaiveTime,
        server_url: String,
        token_store: Arc<dyn TokenStore>,
        store_root: Option<std::path::PathBuf>,
    ) -> Self {
        let mut app = Self::live_with_options(today, now_time, server_url, token_store);
        app.device_first = true;
        app.device_pending = true;
        if let Some(root) = store_root.as_ref() {
            app.prefs_dir = Some(root.clone());
            app.lunar_mode = load_lunar_mode_from(root);
        }
        app.store_root = store_root;
        app.auth_state = AuthUiState::Local;
        app.source = Box::new(EmptySource);
        app.activate_feco_on_auth = app.server_configured()
            && std::env::var("FECO_LAUNCH_CODE")
                .map(|v| !v.trim().is_empty())
                .unwrap_or(false);
        app
    }

    /// Open the device store on the first frame (before any network call) and start its sync.
    fn open_device_source(&mut self, ctx: &egui::Context) {
        self.device_pending = false;
        let Some(rt) = &self.rt else {
            return;
        };
        let root = self.store_root.clone().unwrap_or_else(default_store_root);
        match DeviceSource::open(root, rt.handle().clone(), ctx) {
            Ok(device) => {
                self.alarm_manager
                    .start_local(rt.handle(), device.store(), ctx.clone());
                self.source = Box::new(Workspace::new(device));
                self.calendars = self.source.list_calendars();
                self.account_groups = self.source.account_groups();
                if let Some(follows) = self.source.org_follows() {
                    self.followed_people = follows;
                }
                self.source.org_search_people("", ctx);
            }
            Err(err) => {
                self.status_hint = Some(format!(
                    "Không mở được kho lịch trên máy: {}",
                    store_error_text(err)
                ));
            }
        }
    }

    /// Live `vietcal-client` + F-Eco / OS keychain app constructor.
    pub fn live(today: NaiveDate, now_time: NaiveTime) -> Self {
        Self::live_with_options(
            today,
            now_time,
            default_server_url(),
            Arc::new(KeyringTokenStore),
        )
    }

    pub fn live_with_options(
        today: NaiveDate,
        now_time: NaiveTime,
        server_url: String,
        token_store: Arc<dyn TokenStore>,
    ) -> Self {
        let rt = tokio::runtime::Builder::new_multi_thread()
            .enable_all()
            .build()
            .expect("create tokio runtime");
        let default_prefs_dir = default_store_root();
        let initial_lunar_mode = load_lunar_mode_from(&default_prefs_dir);
        let (auth_tx, auth_rx) = mpsc::channel();
        Self {
            rt: Some(rt),
            token_store,
            auth_state: AuthUiState::Checking,
            auth_tx,
            auth_rx,
            auth_error: None,
            auth_status: None,
            startup_auth_started: false,
            single_instance: None,
            single_instance_ctx_set: false,
            session: None,
            server_url,
            hours_form: HoursForm::default(),
            login_email: String::new(),
            login_password: String::new(),
            source: Box::new(InMemoryFixtureSource::new(today)),
            calendars: Vec::new(),
            device_first: false,
            device_pending: false,
            store_root: None,
            prefs_dir: Some(default_prefs_dir),
            activate_feco_on_auth: false,
            account_groups: Vec::new(),
            collapsed_groups: HashSet::new(),
            account_dialog: AccountDialogState::default(),
            theme_mode: ThemeMode::Light,
            lunar_mode: initial_lunar_mode,
            view: startup_view(),
            anchor_date: today,
            mini_month_date: today,
            today,
            now_time,
            sidebar_open: true,
            view_menu_open: false,
            settings_menu_open: false,
            help_menu_open: false,
            create_menu_open: false,
            auto_scroll_to_now: true,
            people_query: String::new(),
            my_calendars_open: true,
            other_calendars_open: true,
            show_birthdays: true,
            status_hint: None,
            fonts_configured: false,
            quick_create: None,
            event_popover: None,
            event_editor: None,
            scope_dialog: None,
            pending_drag: None,
            time_grid_drag: TimeGridDragState::default(),
            undo_stack: Vec::new(),
            undo_snackbar: None,
            suppress_next_undo_push: false,
            shortcuts_open: false,
            manual: ManualState::default(),
            tour: TourState {
                open: !load_tour_seen(),
                step: 0,
            },
            tour_anchors: TourAnchors::default(),
            followed_people: Vec::new(),
            bell_menu_open: false,
            bell_btn_rect: Rect::NOTHING,
            ics_dialog: IcsDialogState::default(),
            contacts_dialog: ContactsDialogState::default(),
            timetable_dialog: TimetableDialogState::default(),
            subscription_dialog: SubscriptionDialogState::default(),
            last_opened_meeting_url: None,
            alarm_manager: AlarmManager::os_default(),
            people_debounce_until: None,
            last_overlay_key: String::new(),
            history_dialog: HistoryDialogState::default(),
            pending_deep_link: startup_deep_link(),
        }
    }

    pub fn set_single_instance(&mut self, primary: SingleInstancePrimary) {
        self.single_instance = Some(primary);
        self.single_instance_ctx_set = false;
    }

    pub fn open_deep_link(&mut self, uri: &str) -> bool {
        if let Some(target) = parse_deep_link(uri) {
            self.pending_deep_link = Some(target);
            true
        } else {
            false
        }
    }

    pub fn set_offline_simulated(&mut self, offline: bool) {
        self.source.set_offline_simulated(offline);
    }

    pub fn pending_mutations_count(&self) -> usize {
        self.source.pending_mutations_count()
    }

    /// `true` when the calendar workspace (not the sign-in screen) is shown.
    pub fn is_signed_in(&self) -> bool {
        matches!(
            self.auth_state,
            AuthUiState::SignedIn | AuthUiState::Fixture | AuthUiState::Local
        )
    }

    /// Server features are offered only for an explicitly configured server.
    pub fn server_configured(&self) -> bool {
        !self.server_url.trim().is_empty()
    }

    /// `true` when an F-Eco session is active (server collaboration available).
    pub fn has_server_session(&self) -> bool {
        self.session.is_some()
    }

    /// Visibility of a calendar by display name (test and diagnostics helper).
    pub fn calendar_visible(&self, name: &str) -> Option<bool> {
        self.calendars
            .iter()
            .find(|c| c.name == name)
            .map(|c| c.visible)
    }

    pub fn is_device_context(&self) -> bool {
        self.device_first
    }

    pub fn auth_error(&self) -> Option<&str> {
        self.auth_error.as_deref()
    }

    pub fn source_error(&self) -> Option<&str> {
        self.source.error()
    }

    pub fn is_loading(&self) -> bool {
        self.source.is_loading()
    }

    pub fn calendar_count(&self) -> usize {
        self.calendars.len()
    }

    pub fn toggle_lunar(&mut self) {
        self.set_lunar_mode(self.lunar_mode.toggle());
    }

    pub fn set_lunar_mode(&mut self, mode: LunarDisplayMode) {
        self.lunar_mode = mode;
        if let Some(dir) = &self.prefs_dir {
            save_lunar_mode_to(dir, self.lunar_mode);
        }
    }

    /// Configure a directory for persisting UI preferences (used by tests).
    pub fn set_prefs_dir(&mut self, dir: std::path::PathBuf) {
        self.lunar_mode = load_lunar_mode_from(&dir);
        self.prefs_dir = Some(dir);
    }

    pub fn toggle_theme(&mut self) {
        self.theme_mode = self.theme_mode.toggle();
    }

    fn shift_period(&mut self, dir: i32) {
        self.anchor_date = match self.view {
            CalendarView::Day => self.anchor_date + Duration::days(dir as i64),
            CalendarView::Week => self.anchor_date + Duration::days(7 * dir as i64),
            CalendarView::Month => shift_months(self.anchor_date, dir),
            CalendarView::Agenda => self.anchor_date + Duration::days(14 * dir as i64),
            CalendarView::Year => {
                let y = self.anchor_date.year() + dir;
                NaiveDate::from_ymd_opt(y, self.anchor_date.month(), 1).unwrap_or(self.anchor_date)
            }
        };
        self.mini_month_date = self.anchor_date;
    }

    fn visible_range(&self) -> (NaiveDate, NaiveDate) {
        match self.view {
            CalendarView::Day => (self.anchor_date, self.anchor_date),
            CalendarView::Week => {
                let start = monday_of_week(self.anchor_date);
                (start, start + Duration::days(6))
            }
            CalendarView::Month => {
                let first =
                    NaiveDate::from_ymd_opt(self.anchor_date.year(), self.anchor_date.month(), 1)
                        .unwrap();
                let start = monday_of_week(first);
                (start, start + Duration::days(41))
            }
            CalendarView::Agenda => (self.anchor_date, self.anchor_date + Duration::days(30)),
            CalendarView::Year => (
                NaiveDate::from_ymd_opt(self.anchor_date.year(), 1, 1).unwrap(),
                NaiveDate::from_ymd_opt(self.anchor_date.year(), 12, 31).unwrap(),
            ),
        }
    }

    fn visible_occurrences(&self, start: NaiveDate, end: NaiveDate) -> Vec<Occurrence> {
        let mut visible_ids: HashSet<&str> = self
            .calendars
            .iter()
            .filter(|c| c.visible)
            .map(|c| c.id.as_str())
            .collect();
        if self.show_birthdays {
            visible_ids.insert(BIRTHDAYS_CALENDAR_ID);
        }
        self.source
            .list_occurrences(start, end)
            .into_iter()
            .filter(|o| visible_ids.contains(o.calendar_id.as_str()))
            .collect()
    }

    pub fn occurrence_count(&self, start: NaiveDate, end: NaiveDate) -> usize {
        self.source.list_occurrences(start, end).len()
    }

    pub fn undo_count(&self) -> usize {
        self.undo_stack.len()
    }

    pub fn has_quick_create(&self) -> bool {
        self.quick_create.is_some()
    }

    pub fn quick_create_kind(&self) -> Option<vietcal_client::EventKind> {
        self.quick_create.as_ref().map(|qc| qc.kind)
    }

    pub fn has_event_popover(&self) -> bool {
        self.event_popover.is_some()
    }

    pub fn has_event_editor(&self) -> bool {
        self.event_editor.is_some()
    }

    pub fn has_scope_dialog(&self) -> bool {
        self.scope_dialog.is_some()
    }

    /// Last used writable calendar, else the first writable one.
    fn default_writable_calendar_id(&self) -> String {
        let writable = |c: &&Calendar| {
            matches!(
                c.effective_role,
                EffectiveRole::Edit | EffectiveRole::Manage
            )
        };
        if let Some(last) = self.source.last_used_calendar()
            && self.calendars.iter().any(|c| c.id == last && writable(&c))
        {
            return last;
        }
        self.calendars
            .iter()
            .find(writable)
            .or_else(|| self.calendars.first())
            .map(|c| c.id.clone())
            .unwrap_or_else(|| "cal-me".to_string())
    }

    fn open_quick_create_at(
        &mut self,
        day: NaiveDate,
        start_min: i32,
        end_min: i32,
        anchor_rect: Rect,
    ) {
        self.open_quick_create_with_kind(
            day,
            start_min,
            end_min,
            anchor_rect,
            vietcal_client::EventKind::Event,
        );
    }

    fn open_quick_create_with_kind(
        &mut self,
        day: NaiveDate,
        start_min: i32,
        end_min: i32,
        anchor_rect: Rect,
        kind: vietcal_client::EventKind,
    ) {
        self.create_menu_open = false;
        self.event_popover = None;
        let mut qc = QuickCreateState::new(
            day,
            start_min,
            end_min,
            anchor_rect,
            self.default_writable_calendar_id(),
        );
        qc.kind = kind;
        self.quick_create = Some(qc);
    }

    fn open_event_popover(&mut self, occ: Occurrence, anchor_rect: Rect, ctx: &egui::Context) {
        self.quick_create = None;
        self.pending_drag = None;
        // Always read again: a cached series carries its first date, and a cached event may
        // have started repeating since. Edit and Delete wait for the answer.
        self.source
            .fetch_event(&occ.event_id, Some(&occ.instance_key), ctx);
        self.event_popover = Some(EventPopoverState::new(occ, None, anchor_rect));
    }

    /// Move or resize an occurrence once its own fields have been read.
    fn drag_occurrence(
        &mut self,
        occ: Occurrence,
        start: NaiveDateTime,
        end: NaiveDateTime,
        ctx: &egui::Context,
    ) {
        if self
            .source
            .provider_meeting(&occ.event_id, &occ.instance_key)
            .is_some_and(|meeting| !meeting.editable)
        {
            self.status_hint = Some("Bạn là khách mời nên không đổi được giờ họp.".to_string());
            return;
        }
        self.source
            .fetch_event(&occ.event_id, Some(&occ.instance_key), ctx);
        self.pending_drag = Some((occ, start, end));
    }

    fn perform_undo(&mut self, ctx: &egui::Context) {
        let Some(entry) = self.undo_stack.pop() else {
            return;
        };
        // A restored revision reports no outcome, so there is nothing to suppress.
        self.suppress_next_undo_push = !matches!(entry, UndoEntry::Restore(_));
        self.undo_snackbar = None;
        match entry {
            UndoEntry::Created { event_id } => {
                self.source
                    .delete_event(&event_id, Scope::All, None, None, ctx);
            }
            UndoEntry::Updated {
                event_id,
                scope,
                instance_key,
                previous,
            } => {
                self.source.update_event(
                    &event_id,
                    scope,
                    instance_key.as_deref(),
                    event_to_input(&previous),
                    None,
                    ctx,
                );
            }
            UndoEntry::Restore(point) => self.source.undo_restore(&point),
            UndoEntry::Deleted { previous } => {
                self.source.create_event(event_to_input(&previous), ctx);
            }
        }
        self.status_hint = Some("Đã hoàn tác.".to_string());
    }

    fn poll_source_events(&mut self, ctx: &egui::Context) {
        while let Some((ev, key)) = self.source.take_fetched_event() {
            if let Some((occ, start, end)) = self.pending_drag.take_if(|(occ, ..)| {
                occ.event_id == ev.id && key.as_deref() == Some(occ.instance_key.as_str())
            }) {
                let mut input = event_to_input(&ev);
                input.when = ApiWhen::Timed(ApiTimed {
                    start: format_local_rfc3339(start),
                    end: format_local_rfc3339(end),
                    timezone: match &ev.when {
                        ApiWhen::Timed(t) => t.timezone.clone(),
                        ApiWhen::AllDay(a) => a.timezone.clone(),
                    },
                });
                self.source.update_event(
                    &occ.event_id,
                    Scope::This,
                    Some(&occ.instance_key),
                    input,
                    Some(ev.clone()),
                    ctx,
                );
            }
            if let Some(pop) = &mut self.event_popover
                && pop.occ.event_id == ev.id
                && key.as_deref() == Some(pop.occ.instance_key.as_str())
            {
                pop.full_event = Some(ev);
            }
        }

        while let Some(outcome) = self.source.take_mutation() {
            if self.suppress_next_undo_push {
                self.suppress_next_undo_push = false;
                continue;
            }
            match outcome {
                MutationOutcome::Created(ev) => {
                    self.undo_stack.push(UndoEntry::Created { event_id: ev.id });
                    self.undo_snackbar = Some("Đã tạo sự kiện".to_string());
                }
                MutationOutcome::Updated {
                    restore: Some(point),
                    ..
                } => {
                    self.undo_stack.push(UndoEntry::Restore(point));
                    self.undo_snackbar = Some("Đã cập nhật sự kiện".to_string());
                }
                MutationOutcome::Deleted {
                    restore: Some(point),
                    ..
                } => {
                    self.undo_stack.push(UndoEntry::Restore(point));
                    self.undo_snackbar = Some("Đã xóa sự kiện".to_string());
                }
                MutationOutcome::Updated {
                    scope,
                    instance_key,
                    previous,
                    current,
                    ..
                } => {
                    if let Some(prev) = previous {
                        self.undo_stack.push(UndoEntry::Updated {
                            event_id: current.id,
                            scope,
                            instance_key,
                            previous: *prev,
                        });
                        self.undo_snackbar = Some("Đã cập nhật sự kiện".to_string());
                    }
                }
                MutationOutcome::Deleted { previous, .. } => {
                    if let Some(prev) = previous {
                        self.undo_stack.push(UndoEntry::Deleted { previous: *prev });
                        self.undo_snackbar = Some("Đã xóa sự kiện".to_string());
                    }
                }
            }
        }
    }

    fn handle_shortcuts(&mut self, ctx: &egui::Context) {
        if !self.is_signed_in() {
            return;
        }
        let modal_open = self.quick_create.is_some()
            || self.event_popover.is_some()
            || self.event_editor.is_some()
            || self.scope_dialog.is_some()
            || self.manual.open
            || self.shortcuts_open
            || self.tour.open
            || self.bell_menu_open
            || self.ics_dialog.open
            || self.contacts_dialog.open
            || self.timetable_dialog.open
            || self.subscription_dialog.open
            || self.history_dialog.open
            || self.account_dialog.screen != AccountScreen::Closed
            || self.source.active_conflict().is_some();

        if ctx.egui_wants_keyboard_input() || modal_open {
            return;
        }
        if ctx.input(|i| i.modifiers.command && i.key_pressed(Key::Z)) {
            self.perform_undo(ctx);
            return;
        }

        let mut open_qc = false;
        ctx.input(|i| {
            let question_pressed = i.key_pressed(Key::Questionmark)
                || i.events
                    .iter()
                    .any(|e| matches!(e, egui::Event::Text(t) if t == "?"));

            if question_pressed {
                self.shortcuts_open = true;
            } else if i.key_pressed(Key::C) {
                open_qc = true;
            } else if i.key_pressed(Key::L) {
                self.toggle_lunar();
            } else if i.key_pressed(Key::T) {
                self.anchor_date = self.today;
                self.mini_month_date = self.today;
                self.auto_scroll_to_now = true;
            } else if i.key_pressed(Key::D) || i.key_pressed(Key::Num1) {
                self.view = CalendarView::Day;
                self.auto_scroll_to_now = true;
            } else if i.key_pressed(Key::W) || i.key_pressed(Key::Num2) {
                self.view = CalendarView::Week;
                self.auto_scroll_to_now = true;
            } else if i.key_pressed(Key::M) || i.key_pressed(Key::Num3) {
                self.view = CalendarView::Month;
            } else if i.key_pressed(Key::Y) || i.key_pressed(Key::Num4) {
                self.view = CalendarView::Year;
            } else if i.key_pressed(Key::A) || i.key_pressed(Key::Num5) {
                self.view = CalendarView::Agenda;
            } else if i.key_pressed(Key::ArrowLeft)
                || i.key_pressed(Key::K)
                || i.key_pressed(Key::P)
            {
                self.shift_period(-1);
            } else if i.key_pressed(Key::ArrowRight)
                || i.key_pressed(Key::J)
                || i.key_pressed(Key::N)
            {
                self.shift_period(1);
            } else if i.key_pressed(Key::Slash) {
                self.sidebar_open = true;
                self.status_hint =
                    Some("Gõ tên đồng nghiệp vào ô Tìm người ở thanh bên.".to_string());
            } else if i.key_pressed(Key::Escape) {
                self.view_menu_open = false;
                self.settings_menu_open = false;
                self.help_menu_open = false;
                self.status_hint = None;
                self.undo_snackbar = None;
            }
        });

        if open_qc {
            self.open_quick_create_at(
                self.anchor_date,
                9 * 60,
                10 * 60,
                Rect::from_min_size(egui::pos2(300.0, 220.0), vec2(180.0, 48.0)),
            );
        }
    }

    fn poll_handover(&mut self, ctx: &egui::Context) {
        let mut pending = Vec::new();
        if let Some(si) = &self.single_instance {
            if !self.single_instance_ctx_set {
                si.set_egui_ctx(ctx.clone());
                self.single_instance_ctx_set = true;
            }
            while let Ok(handover) = si.rx.try_recv() {
                pending.push(handover);
            }
        }
        if pending.is_empty() {
            return;
        }
        ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
        ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
        ctx.send_viewport_cmd(egui::ViewportCommand::Focus);

        for handover in pending {
            if let Some(uri) = handover.deep_link.as_deref() {
                self.open_deep_link(uri);
            }
            if handover.launch_code.is_some() && !self.has_server_session() {
                if let Some(url) = handover.server_url.as_deref()
                    && !url.trim().is_empty()
                {
                    self.server_url = url.trim().to_string();
                }
                if !self.server_configured() {
                    continue;
                }
                self.auth_error = None;
                self.auth_status = Some("Đang nhận phiên mới từ F-Launcher...".to_string());
                if self.device_first {
                    self.activate_feco_on_auth = true;
                } else {
                    self.auth_state = AuthUiState::Checking;
                }
                if let Some(rt) = &self.rt {
                    spawn_launch_code_auth(
                        rt.handle(),
                        ctx.clone(),
                        self.auth_tx.clone(),
                        self.server_url.clone(),
                        handover,
                        self.token_store.clone(),
                    );
                }
            }
        }
    }

    fn poll_auth(&mut self, ctx: &egui::Context) {
        if !self.startup_auth_started {
            self.startup_auth_started = true;
            if let Some(rt) = &self.rt {
                spawn_startup_auth(
                    rt.handle(),
                    ctx.clone(),
                    self.auth_tx.clone(),
                    self.server_url.clone(),
                    self.token_store.clone(),
                );
            }
        }

        while let Ok(ev) = self.auth_rx.try_recv() {
            match ev {
                AuthEvent::Status(msg) => {
                    self.auth_status = Some(msg);
                }
                AuthEvent::NeedsSignIn => {
                    self.auth_status = None;
                    if !self.device_first {
                        self.auth_state = AuthUiState::SignIn;
                    }
                }
                AuthEvent::Authenticated(session) if self.device_first => {
                    self.auth_error = None;
                    self.auth_status = None;
                    self.attach_feco(session, ctx);
                }
                AuthEvent::Authenticated(session) => {
                    self.auth_error = None;
                    self.auth_status = None;
                    self.auth_state = AuthUiState::SignedIn;
                    self.followed_people = load_followed_people(&session.user.id);
                    self.last_overlay_key.clear();
                    if let Some(rt) = &self.rt {
                        self.alarm_manager.start_live(
                            rt.handle(),
                            session.client.clone(),
                            session.user.id.clone(),
                            ctx.clone(),
                        );
                        self.source = Box::new(VietCalClientSource::new(
                            session.client.clone(),
                            session.user.id.clone(),
                            rt.handle().clone(),
                            ctx,
                        ));
                    }
                    self.calendars = self.source.list_calendars();
                    self.alarm_manager.update_calendars(&self.calendars);
                    eprintln!("[vietcalendar] auth=signed_in user={}", session.user.email);
                    eprintln!("[vietcalendar] calendars_loaded={}", self.calendars.len());
                    self.session = Some(session);
                }
                AuthEvent::Failed(msg) => {
                    eprintln!("[vietcalendar] auth=failed error={msg}");
                    self.auth_status = None;
                    self.auth_error = Some(msg);
                    if self.device_first {
                        // The personal calendar stays open; retry from Thêm tài khoản → F-Eco.
                        self.status_hint = Some(
                            "Không đăng nhập được V-Eco. Lịch trên máy vẫn dùng bình thường; thử lại từ Tệp → Thêm tài khoản."
                                .to_string(),
                        );
                    } else {
                        self.auth_state = AuthUiState::SignIn;
                    }
                }
            }
        }
    }

    fn sign_out(&mut self) {
        if self.source.pending_mutations_count() > 0 {
            self.status_hint = Some(store_error_text(vietcal_store::StoreError::PendingChanges));
            return;
        }
        self.alarm_manager.stop_live();
        if let Some(session) = &self.session {
            wipe_account_cache(None, &session.user.id);
        }
        self.token_store.clear_refresh_token();
        self.session = None;
        self.auth_error = None;
        if self.device_first {
            // F-Eco calendars leave the list; the device and linked calendars stay.
            self.source.detach_feco();
            self.source.set_org_session("", "", None);
            self.followed_people = self.source.org_follows().unwrap_or_default();
            self.last_overlay_key.clear();
            self.refresh_calendars();
            self.account_groups = self.source.account_groups();
            self.status_hint = Some("Đã đăng xuất V-Eco. Lịch trên máy vẫn còn.".to_string());
        } else {
            self.calendars.clear();
            self.auth_state = AuthUiState::SignIn;
        }
    }

    /// Layer the F-Eco session on top of the device workspace: its calendars join the sidebar.
    fn attach_feco(&mut self, session: AuthSession, ctx: &egui::Context) {
        self.last_overlay_key.clear();
        let Some(rt) = &self.rt else {
            return;
        };
        self.alarm_manager.start_live(
            rt.handle(),
            session.client.clone(),
            session.user.id.clone(),
            ctx.clone(),
        );
        let feco: Box<dyn CalendarSource> = Box::new(VietCalClientSource::new(
            session.client.clone(),
            session.user.id.clone(),
            rt.handle().clone(),
            ctx,
        ));
        eprintln!("[vietcalendar] auth=signed_in user={}", session.user.email);
        self.activate_feco_on_auth = false;
        let client_for_store = crate::org::SERVER_DIRECTORY_ENABLED.then(|| session.client.clone());
        let user_id_for_store = session.user.id.clone();
        self.session = Some(session);
        self.source.attach_feco(feco);
        self.source
            .set_org_session(&self.server_url, &user_id_for_store, client_for_store);
        self.followed_people = self
            .source
            .org_follows()
            .unwrap_or_else(|| load_followed_people(&user_id_for_store));
        self.source.org_search_people(&self.people_query, ctx);
        self.refresh_calendars();
        self.account_groups = self.source.account_groups();
        if self.account_dialog.screen == AccountScreen::Feco {
            self.account_dialog.close();
            self.status_hint = Some("Đã kết nối V-Eco.".to_string());
        }
    }

    /// Reload the calendar list from the source. Store calendars keep their own visibility and
    /// colour; F-Eco calendars keep the toggles the user made in this session.
    fn refresh_calendars(&mut self) {
        let old: HashMap<String, bool> = self
            .calendars
            .iter()
            .map(|c| (c.id.clone(), c.visible))
            .collect();
        let stored: HashSet<String> = self
            .source
            .account_groups()
            .iter()
            .filter(|g| g.account.is_some())
            .flat_map(|g| g.calendars.iter().map(|c| c.id.clone()))
            .collect();
        self.calendars = self
            .source
            .list_calendars()
            .into_iter()
            .map(|mut c| {
                if !stored.contains(&c.id)
                    && let Some(v) = old.get(&c.id)
                {
                    c.visible = *v;
                }
                c
            })
            .collect();
        self.alarm_manager.update_calendars(&self.calendars);
    }

    fn open_account_dialog(&mut self, screen: AccountScreen) {
        self.account_dialog.open(screen);
    }

    fn account_of(&self, key: &str) -> Option<vietcal_store::AccountId> {
        self.account_groups
            .iter()
            .find(|g| g.key == key)
            .and_then(|g| g.account)
    }

    fn handle_account_action(&mut self, action: AccountDialogAction, ctx: &egui::Context) {
        match action {
            AccountDialogAction::None => {}
            AccountDialogAction::Connect(request) => self.source.connect_account(request),
            AccountDialogAction::OpenFeco => self.account_dialog.open(AccountScreen::Feco),
            AccountDialogAction::FEcoBrowser => {
                if !has_feco_oidc_env() {
                    self.auth_error = Some(
                        "Thiếu biến môi trường F-Eco (FECO_CLIENT_ID, FECO_ISSUER_URL, FECO_SERVER_URL). Dùng đăng nhập nội bộ bên dưới cho máy chủ cục bộ.".to_string(),
                    );
                    self.account_dialog.show_dev_login = true;
                } else if let Some(rt) = &self.rt {
                    self.auth_error = None;
                    self.auth_status = Some("Đang mở trình duyệt để đăng nhập…".to_string());
                    spawn_feco_pkce_login(
                        rt.handle(),
                        ctx.clone(),
                        self.auth_tx.clone(),
                        self.server_url.clone(),
                        self.token_store.clone(),
                    );
                }
            }
            AccountDialogAction::FEcoDev => {
                if let Some(rt) = &self.rt {
                    self.auth_error = None;
                    self.auth_status = Some("Đang xác thực…".to_string());
                    spawn_dev_login(
                        rt.handle(),
                        ctx.clone(),
                        self.auth_tx.clone(),
                        self.server_url.clone(),
                        self.login_email.clone(),
                        self.login_password.clone(),
                    );
                }
            }
            AccountDialogAction::FEcoSignOut => {
                self.account_dialog.close();
                self.sign_out();
            }
            AccountDialogAction::Refresh(key) => {
                if let Some(id) = self.account_of(&key) {
                    self.source.refresh_account(id);
                }
            }
            AccountDialogAction::SelectCalendars(key, selected) => {
                if let Some(id) = self.account_of(&key) {
                    self.source.select_account_calendars(id, selected);
                }
            }
            AccountDialogAction::Remove(key) => {
                if let Some(id) = self.account_of(&key) {
                    self.source.remove_account(id);
                }
            }
            AccountDialogAction::SetColor(id, hex) => {
                self.source.set_calendar_color(&id, &hex);
                if let Some(c) = self.calendars.iter_mut().find(|c| c.id == id) {
                    c.color = hex;
                }
            }
            AccountDialogAction::PersonQuery(query) => {
                self.people_query = query;
                self.source.search_people(&self.people_query, ctx);
            }
            AccountDialogAction::AddPerson(id) => {
                if self.followed_people.len() < crate::people::MAX_FOLLOWED_PEOPLE
                    && !self.followed_people.iter().any(|p| p.id == id)
                {
                    let people = self
                        .source
                        .searched_people()
                        .unwrap_or_else(|| self.source.directory_people())
                        .to_vec();
                    if let Some(user) = people.iter().find(|u| u.id == id) {
                        let color_index =
                            crate::people::next_free_color_index(&self.followed_people);
                        self.followed_people.push(FollowedPerson {
                            id: user.id.clone(),
                            name: user.name.clone(),
                            email: user.email.clone(),
                            department_id: user.department_id.clone(),
                            color_index,
                            shown: true,
                        });
                        if let Some(session) = &self.session {
                            save_followed_people(&session.user.id, &self.followed_people);
                        }
                        self.last_overlay_key.clear();
                    }
                }
            }
            AccountDialogAction::OpenShareCalendar(cal_id) => {
                self.account_dialog
                    .open(AccountScreen::ShareCalendar(cal_id.clone()));
                self.source.fetch_calendar_grants(&cal_id, ctx);
            }
            AccountDialogAction::SaveCalendarGrants(cal_id, grants) => {
                self.source.update_calendar_grants(&cal_id, grants, ctx);
            }
        }
    }

    fn add_org_person(&mut self, source: OrgSource, person: OrgPerson, ctx: &egui::Context) {
        if self.followed_people.len() >= crate::people::MAX_FOLLOWED_PEOPLE {
            self.status_hint = Some(format!(
                "Chỉ có thể xem tối đa {} người cùng lúc.",
                crate::people::MAX_FOLLOWED_PEOPLE
            ));
            return;
        }
        if self
            .followed_people
            .iter()
            .any(|p| p.id == person.opaque_id || p.email.eq_ignore_ascii_case(&person.email))
        {
            return;
        }
        if let Some(outcome) = self.source.org_add_person(&source, &person, ctx) {
            match outcome {
                AddPersonOutcome::Pending => return,
                AddPersonOutcome::Added { id, person, .. } => {
                    let color_index = crate::people::next_free_color_index(&self.followed_people);
                    self.followed_people.push(FollowedPerson {
                        id,
                        name: person.name,
                        email: person.email,
                        department_id: person.department,
                        color_index,
                        shown: true,
                    });
                }
                AddPersonOutcome::Denied(msg) => {
                    self.status_hint = Some(msg);
                    return;
                }
                AddPersonOutcome::ConsentRequired(src) => {
                    self.source.org_request_consent(&src, ctx);
                    return;
                }
                AddPersonOutcome::Failed(err) => {
                    self.status_hint = Some(err);
                    return;
                }
            }
        } else {
            let color_index = crate::people::next_free_color_index(&self.followed_people);
            self.followed_people.push(FollowedPerson {
                id: person.opaque_id,
                name: person.name,
                email: person.email,
                department_id: person.department,
                color_index,
                shown: true,
            });
        }
        let key = self
            .session
            .as_ref()
            .map(|s| s.user.id.as_str())
            .unwrap_or("local");
        save_followed_people(key, &self.followed_people);
        self.last_overlay_key.clear();
    }

    /// Collect results of account connect/remove operations from the source.
    fn poll_account_results(&mut self) {
        let connected = self.source.take_connect_result();
        let removed = self.source.take_remove_result();
        match connected {
            Some(Ok(())) => {
                self.account_dialog.close();
                self.refresh_calendars();
                self.account_groups = self.source.account_groups();
                if let Some(key) = self.source.take_pending_choice()
                    && let Some(group) = self.account_groups.iter().find(|g| g.key == key).cloned()
                    && group.calendars.len() > 1
                {
                    self.account_dialog.open_checklist(&group);
                }
            }
            Some(Err(err)) => {
                self.account_dialog.busy = false;
                self.account_dialog.error = Some(err);
            }
            None => {}
        }
        match removed {
            Some(Ok(())) => {
                self.status_hint = Some("Đã gỡ tài khoản khỏi máy.".to_string());
            }
            Some(Err(err)) => self.status_hint = Some(err),
            None => {}
        }
    }

    fn show_sign_in_ui(&mut self, ui: &mut egui::Ui, tokens: &ThemeTokens) {
        let ctx = ui.ctx().clone();
        egui::CentralPanel::default()
            .frame(Frame::new().fill(tokens.bg))
            .show(ui, |ui| {
                ui.vertical_centered(|ui| {
                    ui.add_space(56.0);
                    vs_dialog_frame(tokens)
                        .inner_margin(Margin::same(ds::PAD as i8))
                        .show(ui, |ui| {
                            ui.set_width(380.0);

                            // VietCalendar official brand mark (36x36) + title
                            ui.horizontal(|ui| {
                                let (mark_rect, _) =
                                    ui.allocate_exact_size(vec2(36.0, 36.0), egui::Sense::hover());
                                paint_vietcalendar_logo(ui.painter(), mark_rect);
                                ui.add_space(8.0);
                                ui.label(
                                    RichText::new("VietCalendar")
                                        .font(font_bold(ds::TEXT_H2))
                                        .color(tokens.heading),
                                );
                            });

                            ui.add_space(ds::GAP);

                            if self.auth_state == AuthUiState::Checking {
                                let status = self
                                    .auth_status
                                    .as_deref()
                                    .unwrap_or("Đang kiểm tra phiên đăng nhập...");
                                ui.horizontal(|ui| {
                                    ui.spinner();
                                    ui.add(
                                        egui::Label::new(
                                            RichText::new(status)
                                                .font(font_medium(ds::TEXT_SMALL))
                                                .color(tokens.muted_fg),
                                        )
                                        .wrap(),
                                    );
                                });
                                return;
                            }

                            let busy = self.auth_state == AuthUiState::Submitting;
                            if busy {
                                let status = self
                                    .auth_status
                                    .as_deref()
                                    .unwrap_or("Đang xác thực...");
                                ui.horizontal(|ui| {
                                    ui.spinner();
                                    ui.add(
                                        egui::Label::new(
                                            RichText::new(status)
                                                .font(font_medium(ds::TEXT_SMALL))
                                                .color(tokens.muted_fg),
                                        )
                                        .wrap(),
                                    );
                                });
                                ui.add_space(8.0);
                            }

                            if let Some(err) = &self.auth_error {
                                vs_message(ui, tokens, VsTone::Error, err, |_| {});
                                ui.add_space(12.0);
                            }

                            ui.label(
                                RichText::new("Máy chủ")
                                    .font(font_bold(ds::TEXT_SMALL))
                                    .color(tokens.heading),
                            );
                            ui.add_space(4.0);
                            ui.add_enabled(
                                !busy,
                                egui::TextEdit::singleline(&mut self.server_url)
                                    .desired_width(380.0)
                                    .min_size(vec2(380.0, 40.0))
                                    .hint_text("http://127.0.0.1:3000"),
                            );

                            ui.add_space(14.0);

                            // F-Eco browser PKCE login button (Primary CTA, 48px)
                            let feco_clicked = ui
                                .add_enabled_ui(!busy, |ui| {
                                    vs_button(
                                        ui,
                                        tokens,
                                        "Đăng nhập bằng V-Eco",
                                        VsButtonVariant::Primary,
                                        380.0,
                                        false,
                                    )
                                    .clicked()
                                })
                                .inner;

                            if feco_clicked {
                                if has_feco_oidc_env() {
                                    self.auth_error = None;
                                    self.auth_state = AuthUiState::Submitting;
                                    if let Some(rt) = &self.rt {
                                        spawn_feco_pkce_login(
                                            rt.handle(),
                                            ctx.clone(),
                                            self.auth_tx.clone(),
                                            self.server_url.clone(),
                                            self.token_store.clone(),
                                        );
                                    }
                                } else {
                                    self.auth_error = Some(
                                        "Thiếu biến môi trường F-Eco (FECO_CLIENT_ID, FECO_ISSUER_URL, FECO_SERVER_URL). Dùng đăng nhập nội bộ bên dưới cho máy chủ cục bộ.".to_string(),
                                    );
                                }
                            }

                            ui.add_space(ds::GAP);
                            let (sep_rect, _) =
                                ui.allocate_exact_size(vec2(380.0, 1.0), egui::Sense::hover());
                            ui.painter().line_segment(
                                [sep_rect.left_center(), sep_rect.right_center()],
                                Stroke::new(1.0, tokens.border),
                            );
                            ui.add_space(12.0);

                            ui.label(
                                RichText::new("Đăng nhập nội bộ (Dev)")
                                    .font(font_bold(13.0))
                                    .color(tokens.muted_fg),
                            );
                            ui.add_space(8.0);

                            ui.label(
                                RichText::new("Email")
                                    .font(font_bold(13.0))
                                    .color(tokens.heading),
                            );
                            ui.add_space(4.0);
                            ui.add_enabled(
                                !busy,
                                egui::TextEdit::singleline(&mut self.login_email)
                                    .desired_width(380.0)
                                    .min_size(vec2(380.0, 40.0))
                                    .hint_text("admin@vietcalendar.local"),
                            );
                            ui.add_space(10.0);

                            ui.label(
                                RichText::new("Mật khẩu")
                                    .font(font_bold(13.0))
                                    .color(tokens.heading),
                            );
                            ui.add_space(4.0);
                            ui.add_enabled(
                                !busy,
                                egui::TextEdit::singleline(&mut self.login_password)
                                    .password(true)
                                    .hint_text("Mật khẩu")
                                    .desired_width(380.0)
                                    .min_size(vec2(380.0, 40.0)),
                            );
                            ui.add_space(14.0);

                            let submit_pressed = !busy
                                && ui.input(|i| i.key_pressed(Key::Enter))
                                && !self.login_email.trim().is_empty();

                            let dev_clicked = ui
                                .add_enabled_ui(!busy, |ui| {
                                    vs_button(
                                        ui,
                                        tokens,
                                        if busy {
                                            "Đang đăng nhập..."
                                        } else {
                                            "Đăng nhập"
                                        },
                                        VsButtonVariant::Secondary,
                                        380.0,
                                        false,
                                    )
                                    .clicked()
                                })
                                .inner;

                            if (dev_clicked || submit_pressed)
                                && !self.login_email.trim().is_empty()
                            {
                                self.auth_error = None;
                                self.auth_state = AuthUiState::Submitting;
                                if let Some(rt) = &self.rt {
                                    spawn_dev_login(
                                        rt.handle(),
                                        ctx.clone(),
                                        self.auth_tx.clone(),
                                        self.server_url.clone(),
                                        self.login_email.clone(),
                                        self.login_password.clone(),
                                    );
                                }
                            }
                        });
                });
            });
    }
}

fn user_initials(name: &str) -> String {
    let parts: Vec<&str> = name.split_whitespace().collect();
    match parts.len() {
        0 => "VC".to_string(),
        1 => parts[0].chars().take(2).collect::<String>().to_uppercase(),
        _ => {
            let a = parts[0].chars().next().unwrap_or('V');
            let b = parts[parts.len() - 1].chars().next().unwrap_or('C');
            format!("{a}{b}").to_uppercase()
        }
    }
}

fn log_frames_enabled() -> bool {
    static ENABLED: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ENABLED.get_or_init(|| {
        std::env::var("VIETCAL_LOG_FRAMES")
            .map(|v| matches!(v.trim(), "1" | "true" | "TRUE" | "yes" | "YES"))
            .unwrap_or(false)
    })
}

/// Delay until the next minute boundary so the clock/now-line updates at most
/// once per minute when idle instead of repainting continuously.
pub(crate) fn next_clock_repaint_delay(now_time: NaiveTime) -> std::time::Duration {
    let secs_until_next_minute = 60u64.saturating_sub(u64::from(now_time.second().min(59)));
    std::time::Duration::from_secs(secs_until_next_minute.max(1))
        + std::time::Duration::from_millis(50)
}

impl eframe::App for VietCalendarApp {
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if !self.is_signed_in() {
            return;
        }
        // The scheduler runs independently of eframe; UI updates handle activation.
        self.alarm_manager.update_enabled();
        for click in self.alarm_manager.poll_clicks() {
            ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
            ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
            if let Some(occ) = self
                .source
                .all_occurrences()
                .iter()
                .find(|o| o.event_id == click.event_id && o.instance_key == click.instance_key)
                .cloned()
                .or_else(|| self.alarm_manager.find_occurrence(&click))
            {
                let target_date = match &occ.when {
                    When::AllDay { start_date, .. } => *start_date,
                    When::Timed { start, .. } => start.date(),
                };
                self.anchor_date = target_date;
                self.mini_month_date = target_date;
                let center = ctx.content_rect().center();
                self.open_event_popover(occ, Rect::from_center_size(center, vec2(40.0, 24.0)), ctx);
            }
        }
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        if log_frames_enabled() {
            eprintln!(
                "[vietcalendar] frame={} causes={:?}",
                ctx.cumulative_pass_nr(),
                ctx.repaint_causes()
            );
        }
        if !self.fonts_configured {
            crate::fonts::configure_vietnamese_fonts(&ctx);
            self.fonts_configured = true;
        }

        let tokens = ThemeTokens::for_mode(self.theme_mode);
        apply_theme(&ctx, &tokens);

        if self.device_pending {
            self.open_device_source(&ctx);
        }
        if self.auth_state != AuthUiState::Fixture {
            self.poll_handover(&ctx);
            self.poll_auth(&ctx);
        }

        if !self.is_signed_in() {
            self.show_sign_in_ui(ui, &tokens);
            return;
        }

        if self.auth_state != AuthUiState::Fixture {
            let now = Local::now();
            self.today = now.date_naive();
            self.now_time = now.time();
            ctx.request_repaint_after(next_clock_repaint_delay(self.now_time));
        }

        if self.source.poll() {
            self.refresh_calendars();
            self.account_groups = self.source.account_groups();
            eprintln!("[vietcalendar] calendars_loaded={}", self.calendars.len());
            self.last_overlay_key.clear();
        }
        if self.device_first {
            self.poll_account_results();
        }
        self.poll_source_events(&ctx);
        while let Some(res) = self.source.take_rsvp_feedback() {
            match res {
                Ok(msg) => {
                    self.status_hint = Some(msg.clone());
                    if let Some(pop) = &mut self.event_popover {
                        pop.rsvp_feedback = Some(msg);
                        pop.fetched_rsvp_details = false;
                    }
                }
                Err(err) => {
                    self.status_hint = Some(err.clone());
                    if let Some(pop) = &mut self.event_popover {
                        pop.rsvp_feedback = Some(err);
                    }
                }
            }
        }
        let (vis_start, vis_end) = self.visible_range();
        self.source.ensure_range(vis_start, vis_end, &ctx);

        // Replay pending offline mutations FIFO when online
        if !self.source.is_offline() && self.source.pending_mutations_count() > 0 {
            self.source.sync_pending(&ctx);
        }

        // Handle pending vietcalendar:// deep link once signed in
        if let Some(target) = self.pending_deep_link.clone()
            && let Some(occ) = self
                .source
                .all_occurrences()
                .iter()
                .find(|o| {
                    o.event_id == target.event_id
                        && target
                            .instance_key
                            .as_deref()
                            .is_none_or(|k| o.instance_key == k)
                })
                .cloned()
        {
            self.pending_deep_link = None;
            ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
            ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
            let target_date = match &occ.when {
                When::AllDay { start_date, .. } => *start_date,
                When::Timed { start, .. } => start.date(),
            };
            self.anchor_date = target_date;
            self.mini_month_date = target_date;
            let center = ctx.content_rect().center();
            self.open_event_popover(occ, Rect::from_center_size(center, vec2(40.0, 24.0)), &ctx);
        }

        // Debounced directory search for Tìm người
        if let Some(until) = self.people_debounce_until
            && std::time::Instant::now() >= until
        {
            self.people_debounce_until = None;
            self.source.org_search_people(&self.people_query, &ctx);
        }

        // Poll async Store org add_person_calendar result
        if let Some(outcome) = self.source.take_org_add_result() {
            match outcome {
                AddPersonOutcome::Pending => {}
                AddPersonOutcome::Added { .. } => {
                    if let Some(follows) = self.source.org_follows() {
                        self.followed_people = follows;
                    }
                    self.last_overlay_key.clear();
                }
                AddPersonOutcome::Denied(msg) | AddPersonOutcome::Failed(msg) => {
                    self.status_hint = Some(msg);
                }
                AddPersonOutcome::ConsentRequired(src) => {
                    self.source.org_request_consent(&src, &ctx);
                }
            }
        }

        // Poll calendar share (ACL) save feedback
        if let Some(res) = self.source.take_grants_feedback() {
            match res {
                Ok(msg) => self.status_hint = Some(msg),
                Err(err) => self.status_hint = Some(err),
            }
        }

        // Refresh colleague overlays when visible range or followed people change
        let with_busy = !matches!(self.view, CalendarView::Agenda);
        let overlay_key = format!(
            "{vis_start}|{vis_end}|{with_busy}|{}|{:?}",
            self.calendars.len(),
            self.followed_people
                .iter()
                .map(|p| (&p.id, p.shown))
                .collect::<Vec<_>>()
        );
        if overlay_key != self.last_overlay_key {
            self.last_overlay_key = overlay_key;
            self.source
                .fetch_overlays(&self.followed_people, vis_start, vis_end, with_busy, &ctx);
        }

        self.handle_shortcuts(&ctx);

        let initials = self
            .session
            .as_ref()
            .map(|s| user_initials(&s.user.name))
            .unwrap_or_else(|| "AN".to_string());
        let user_name = self.session.as_ref().map(|s| s.user.name.clone());
        let is_authenticated = self.session.is_some();
        let device_mode = self.device_first;
        let context_label = if self.device_first && self.session.is_none() {
            Some("Lưu trên thiết bị")
        } else {
            None
        };

        let working_hours = self.source.working_hours();
        if !self.settings_menu_open {
            self.hours_form = HoursForm::from_windows(&working_hours);
        }

        // Top Header (VietSoft Topbar, 76px)
        egui::Panel::top("header_panel")
            .frame(Frame::new().fill(tokens.card))
            .show(ui, |ui| {
                let action = show_header(
                    ui,
                    &tokens,
                    HeaderState {
                        current_view: self.view,
                        anchor_date: self.anchor_date,
                        lunar_mode: self.lunar_mode,
                        user_initials: &initials,
                        user_name: user_name.as_deref(),
                        server_url: &mut self.server_url,
                        hours_form: &mut self.hours_form,
                        is_authenticated,
                        device_mode,
                        context_label,
                        view_menu_open: &mut self.view_menu_open,
                        settings_menu_open: &mut self.settings_menu_open,
                        help_menu_open: &mut self.help_menu_open,
                        bell_menu_open: &mut self.bell_menu_open,
                        bell_unread_count: self
                            .source
                            .list_invitations()
                            .iter()
                            .filter(|o| o.answer == AttendeeAnswer::Pending)
                            .count()
                            + self.source.list_pending_invitations().len(),
                        desktop_notifications_enabled: &mut self.alarm_manager.enabled,
                        status_hint: &mut self.status_hint,
                    },
                );
                self.tour_anchors.view_btn = action.view_btn_rect;
                self.bell_btn_rect = action.bell_btn_rect;
                if action.toggle_sidebar {
                    self.sidebar_open = !self.sidebar_open;
                }
                if action.go_today {
                    self.anchor_date = self.today;
                    self.mini_month_date = self.today;
                    self.auto_scroll_to_now = true;
                }
                if action.prev_period {
                    self.shift_period(-1);
                }
                if action.next_period {
                    self.shift_period(1);
                }
                if let Some(v) = action.set_view {
                    self.view = v;
                    if matches!(v, CalendarView::Day | CalendarView::Week) {
                        self.auto_scroll_to_now = true;
                    }
                }
                if action.toggle_lunar {
                    self.toggle_lunar();
                }
                if action.toggle_theme {
                    self.toggle_theme();
                }
                if let Some(hours) = action.set_working_hours {
                    self.source.set_working_hours(hours);
                }
                if let Some(m) = action.set_lunar_mode {
                    self.set_lunar_mode(m);
                }
                if action.refresh {
                    self.source.refresh(&ctx);
                }
                if action.sign_out {
                    self.sign_out();
                }
                if let Some(slug) = action.open_manual {
                    self.manual.slug = slug.to_string();
                    self.manual.open = true;
                }
                if action.open_shortcuts {
                    self.shortcuts_open = true;
                }
                if action.start_tour {
                    self.tour.step = 0;
                    self.tour.open = true;
                }
                if action.open_ics_dialog {
                    self.ics_dialog.open_with(&self.calendars);
                }
                if action.open_timetable_dialog {
                    self.timetable_dialog.open_with(&self.calendars);
                }
                if action.open_subscription_dialog {
                    self.subscription_dialog.open_fresh();
                }
                if action.test_notification {
                    self.alarm_manager.send_test(Some(&ctx));
                    self.status_hint = Some("Đã gửi thông báo thử.".to_string());
                }
            });

        if !self.is_signed_in() {
            return;
        }

        // Collapsible Sidebar (256px)
        if self.sidebar_open {
            let mut people_changed = false;
            let mut people_query_changed = false;
            let own_user_id = self
                .session
                .as_ref()
                .map(|s| s.user.id.as_str())
                .unwrap_or("user-me")
                .to_string();
            let org_groups = self.source.org_search_groups(&self.people_query);
            let overlays_snapshot = self.source.get_overlays().to_vec();
            let mut sidebar_actions: Vec<AccountScreen> = Vec::new();
            let mut add_person_req: Option<(OrgSource, OrgPerson)> = None;
            let mut meet_with_req: Option<(OrgSource, OrgPerson)> = None;
            let mut consent_req: Option<OrgSource> = None;
            let mut retry_search = false;
            let mut menu_request: Option<(crate::widgets::accounts::MenuTarget, egui::Pos2)> = None;
            let mut add_anchor: Option<egui::Pos2> = None;
            let visibility_before: Vec<(String, bool)> = self
                .calendars
                .iter()
                .map(|c| (c.id.clone(), c.visible))
                .collect();
            let session_name = self.session.as_ref().map(|s| s.user.name.clone());
            let server_configured = self.server_configured();
            egui::Panel::left("sidebar_panel")
                .resizable(false)
                .exact_size(ds::SIDEBAR_WIDTH)
                .frame(Frame::new().fill(tokens.card))
                .show(ui, |ui| {
                    let side = show_sidebar(
                        ui,
                        &tokens,
                        SidebarState {
                            mini_month_date: &mut self.mini_month_date,
                            selected_date: &mut self.anchor_date,
                            current_view: self.view,
                            today: self.today,
                            lunar_mode: self.lunar_mode,
                            people_query: &mut self.people_query,
                            org_search_groups: &org_groups,
                            followed_people: &mut self.followed_people,
                            overlays: &overlays_snapshot,
                            own_user_id: &own_user_id,
                            people_changed: &mut people_changed,
                            people_query_changed: &mut people_query_changed,
                            my_calendars_open: &mut self.my_calendars_open,
                            other_calendars_open: &mut self.other_calendars_open,
                            show_birthdays: &mut self.show_birthdays,
                            calendars: &mut self.calendars,
                            status_hint: &mut self.status_hint,
                            create_menu_open: &mut self.create_menu_open,
                            account_groups: &self.account_groups,
                            collapsed_groups: &mut self.collapsed_groups,
                            session_name: session_name.as_deref(),
                            server_configured,
                        },
                    );
                    add_anchor = side.add_anchor;
                    menu_request = side.menu.clone();
                    if side.open_feco {
                        sidebar_actions.push(AccountScreen::Feco);
                    }
                    if let Some(req) = side.add_person {
                        add_person_req = Some(req);
                    }
                    if let Some(req) = side.meet_with_person {
                        meet_with_req = Some(req);
                    }
                    if let Some(src) = side.request_org_consent {
                        consent_req = Some(src);
                    }
                    if side.retry_org_search {
                        retry_search = true;
                    }
                    let r = ui.max_rect();
                    ui.painter().line_segment(
                        [r.right_top(), r.right_bottom()],
                        Stroke::new(1.0, tokens.border),
                    );
                    self.tour_anchors.create_btn = side.create_btn_rect;
                    self.tour_anchors.people_box = side.people_box_rect;
                    if let Some(d) = side.picked_date {
                        self.anchor_date = d;
                        self.mini_month_date = d;
                    }
                    if side.open_contacts {
                        self.contacts_dialog.open = true;
                        self.contacts_dialog.status = None;
                        self.contacts_dialog.error = None;
                    }
                    if self.create_menu_open {
                        self.quick_create = None;
                    }
                    if let Some(kind) = side.create_kind {
                        self.open_quick_create_with_kind(
                            self.anchor_date,
                            9 * 60,
                            10 * 60,
                            side.create_btn_rect,
                            kind,
                        );
                    }
                    if side.create_appointment {
                        self.status_hint =
                            Some("Tính năng lịch hẹn đang được hoàn thiện.".to_string());
                    }
                });
            let pass = ctx.cumulative_pass_nr();
            for screen in sidebar_actions {
                self.open_account_dialog(screen);
            }
            if let Some((src, person)) = add_person_req {
                self.add_org_person(src, person, &ctx);
            }
            if let Some((_src, person)) = meet_with_req {
                let mut cal_id = self.default_writable_calendar_id();
                if !calendar_kind(&self.account_groups, &cal_id).supports_guests()
                    && let Some(calendar) = self
                        .account_groups
                        .iter()
                        .filter(|group| group.kind.supports_guests())
                        .flat_map(|group| &group.calendars)
                        .find(|calendar| calendar.writable && calendar.selected)
                {
                    cal_id.clone_from(&calendar.id);
                }
                self.event_editor = Some(EventEditorState::for_meeting_with(
                    &person,
                    self.anchor_date,
                    cal_id,
                ));
            }
            if let Some(src) = consent_req {
                self.source.org_request_consent(&src, &ctx);
                self.status_hint = Some(format!(
                    "Đang mở cấp quyền danh bạ cho {}…",
                    src.provider.display_label()
                ));
            }
            if retry_search {
                self.source.org_search_people(&self.people_query, &ctx);
            }
            if let Some(pos) = add_anchor {
                self.account_dialog.open(AccountScreen::Choose);
                self.account_dialog.anchor = pos;
                self.account_dialog.opened_at = pass;
            }
            if let Some(menu) = menu_request {
                self.account_dialog.menu = Some(menu);
                self.account_dialog.opened_at = pass;
            }
            // Persist visibility toggles made in the sidebar.
            for (id, was) in visibility_before {
                if let Some(c) = self.calendars.iter().find(|c| c.id == id)
                    && c.visible != was
                {
                    self.source.set_calendar_visible(&id, c.visible);
                }
            }
            if people_query_changed {
                self.people_debounce_until =
                    Some(std::time::Instant::now() + std::time::Duration::from_millis(180));
                ctx.request_repaint_after(std::time::Duration::from_millis(190));
            }
            if people_changed {
                if self.source.org_follows().is_some() {
                    for p in &self.followed_people {
                        self.source.set_org_follow_visible(&p.id, p.shown);
                    }
                } else {
                    save_followed_people(&own_user_id, &self.followed_people);
                }
                self.last_overlay_key.clear();
            }
        }

        // Main calendar canvas (`vs-bg` outer surface + `vs-card` calendar container)
        egui::CentralPanel::default()
            .frame(
                Frame::new()
                    .fill(tokens.bg)
                    .inner_margin(Margin::symmetric(10, 6)),
            )
            .show(ui, |ui| {
                // Offline / pending sync banner (VietSoft Message: Warn)
                let pending_count = self.source.pending_mutations_count();
                if self.source.is_offline() || pending_count > 0 {
                    let msg = if self.source.is_offline() && pending_count > 0 {
                        format!("Ngoại tuyến · {pending_count} thay đổi chờ đồng bộ")
                    } else if self.source.is_offline() {
                        "Chế độ ngoại tuyến (đang dùng bộ nhớ đệm cục bộ)".to_string()
                    } else {
                        format!("Đang có {pending_count} thay đổi chờ đồng bộ")
                    };
                    let mut sync_clicked = false;
                    let is_offline = self.source.is_offline();
                    vs_message(ui, &tokens, VsTone::Warn, &msg, |ui| {
                        if !is_offline && ui.button("Đồng bộ ngay").clicked() {
                            sync_clicked = true;
                        }
                    });
                    if sync_clicked {
                        self.source.sync_pending(&ctx);
                    }
                    ui.add_space(8.0);
                }

                // Pending unknown-sender invitations banner (VietSoft Message: Warn)
                let pending_invite_count = self.source.list_pending_invitations().len();
                if pending_invite_count > 0 {
                    let msg = format!(
                        "Có {pending_invite_count} lời mời từ người gửi lạ đang chờ duyệt (chưa thêm vào lịch)"
                    );
                    let mut open_bell = false;
                    vs_message(ui, &tokens, VsTone::Warn, &msg, |ui| {
                        if ui.button("Xem & duyệt").clicked() {
                            open_bell = true;
                        }
                    });
                    if open_bell {
                        self.bell_menu_open = true;
                    }
                    ui.add_space(8.0);
                }

                // Loading / Error states in Vietnamese (VietSoft Message)
                if let Some(err) = self.source.error().map(str::to_string) {
                    let mut retry_clicked = false;
                    vs_message(ui, &tokens, VsTone::Error, &err, |ui| {
                        if ui.button("Thử lại").clicked() {
                            retry_clicked = true;
                        }
                    });
                    if retry_clicked {
                        self.source.refresh(&ctx);
                    }
                    ui.add_space(8.0);
                } else if self.source.is_loading() {
                    vs_message(ui, &tokens, VsTone::Info, "Đang tải lịch...", |ui| {
                        ui.spinner();
                    });
                    ui.add_space(8.0);
                }

                // Empty state: only the device calendar and nothing planned yet
                if self.device_first
                    && self.account_groups.len() == 1
                    && self.session.is_none()
                    && self.source.error().is_none()
                {
                    let (vs, ve) = self.visible_range();
                    if self.source.list_occurrences(vs, ve).is_empty() {
                        vs_message(
                            ui,
                            &tokens,
                            VsTone::Info,
                            "Chưa có sự kiện nào. Bấm Tạo sự kiện để bắt đầu. Lịch lưu ngay trên máy này, không cần đăng nhập.",
                            |_| {},
                        );
                        ui.add_space(8.0);
                    }
                }

                Frame::new()
                    .fill(tokens.card)
                    .stroke(Stroke::new(1.0, tokens.border))
                    .corner_radius(ds::RADIUS)
                    .show(ui, |ui| {
                        let bday_cal = birthdays_calendar();
                        let mut cal_map: HashMap<&str, &Calendar> =
                            self.calendars.iter().map(|c| (c.id.as_str(), c)).collect();
                        cal_map.insert(BIRTHDAYS_CALENDAR_ID, &bday_cal);
                        self.tour_anchors.grid_center = ui.available_rect_before_wrap().center();

                        let draft_slot = self.quick_create.as_ref().map(|qc| {
                            let color = cal_map
                                .get(qc.calendar_id.as_str())
                                .map(|c| tokens.resolve_calendar_color(&c.color))
                                .unwrap_or(tokens.cal_jade);
                            DraftSlot {
                                day: qc.day,
                                start_min: qc.start_min,
                                end_min: qc.end_min,
                                title: qc.title.clone(),
                                color,
                                all_day: qc.all_day,
                            }
                        });

                        match self.view {
                            CalendarView::Day | CalendarView::Week => {
                                let days_count = if self.view == CalendarView::Day { 1 } else { 7 };
                                let start = if days_count == 7 {
                                    monday_of_week(self.anchor_date)
                                } else {
                                    self.anchor_date
                                };
                                let end = start + Duration::days(days_count as i64 - 1);
                                let occs = self.visible_occurrences(start, end);
                                let grid_res = show_time_grid(
                                    ui,
                                    &tokens,
                                    &cal_map,
                                    &occs,
                                    &TimeGridOptions {
                                        days_count,
                                        anchor_date: self.anchor_date,
                                        today: self.today,
                                        now_time: self.now_time,
                                        lunar_mode: self.lunar_mode,
                                        auto_scroll_to_now: self.auto_scroll_to_now,
                                        draft: draft_slot.as_ref(),
                                        overlays: self.source.get_overlays(),
                                        working_hours: &working_hours,
                                    },
                                    &mut self.time_grid_drag,
                                );
                                if grid_res.auto_scroll_consumed {
                                    self.auto_scroll_to_now = false;
                                }
                                if let Some((occ, rect)) = grid_res.clicked_event {
                                    self.open_event_popover(occ, rect, &ctx);
                                }
                                if let Some((day, s, e, rect)) = grid_res.quick_create_slot {
                                    self.open_quick_create_at(day, s, e, rect);
                                }
                                if let Some(mv) = grid_res.move_event {
                                    self.drag_occurrence(mv.occ, mv.new_start, mv.new_end, &ctx);
                                }
                                if let Some(rz) = grid_res.resize_event
                                    && let When::Timed { start, .. } = rz.occ.when
                                {
                                    self.drag_occurrence(rz.occ, start, rz.new_end, &ctx);
                                }
                            }
                            CalendarView::Month => {
                                let grid_start = monday_of_week(
                                    NaiveDate::from_ymd_opt(
                                        self.anchor_date.year(),
                                        self.anchor_date.month(),
                                        1,
                                    )
                                    .unwrap(),
                                );
                                let occs = self.visible_occurrences(
                                    grid_start,
                                    grid_start + Duration::days(41),
                                );
                                let month_res = show_month_view(
                                    ui,
                                    &tokens,
                                    &cal_map,
                                    &occs,
                                    self.source.get_overlays(),
                                    self.anchor_date,
                                    self.today,
                                    self.lunar_mode,
                                );
                                if let Some((occ, rect)) = month_res.clicked_event {
                                    self.open_event_popover(occ, rect, &ctx);
                                } else if let Some(clicked) = month_res.clicked_date {
                                    self.anchor_date = clicked;
                                    self.mini_month_date = clicked;
                                    self.view = CalendarView::Day;
                                    self.auto_scroll_to_now = true;
                                }
                            }
                            CalendarView::Agenda => {
                                let occs = self.visible_occurrences(
                                    self.anchor_date,
                                    self.anchor_date + Duration::days(30),
                                );
                                if let Some((occ, rect)) = show_agenda_view(
                                    ui,
                                    &tokens,
                                    &cal_map,
                                    &occs,
                                    self.anchor_date,
                                    self.today,
                                    self.lunar_mode,
                                ) {
                                    self.open_event_popover(occ, rect, &ctx);
                                }
                            }
                            CalendarView::Year => {
                                if let Some(clicked) = show_year_view(
                                    ui,
                                    &tokens,
                                    self.anchor_date,
                                    self.today,
                                    self.lunar_mode,
                                ) {
                                    self.anchor_date = clicked;
                                    self.mini_month_date = clicked;
                                    self.view = CalendarView::Day;
                                    self.auto_scroll_to_now = true;
                                }
                            }
                        }
                    });
            });

        // Quick-create popover
        if let Some(mut qc) = self.quick_create.take() {
            match show_quick_create_popover(
                &ctx,
                &tokens,
                &self.calendars,
                &self.account_groups,
                &mut qc,
            ) {
                QuickCreateAction::None => {
                    self.quick_create = Some(qc);
                }
                QuickCreateAction::Save => {
                    let day = qc.day.format("%Y-%m-%d").to_string();
                    let input = qc.to_event_input(&computer_zone(&day));
                    self.source.set_last_used_calendar(&input.calendar_id);
                    self.source.create_event(input, &ctx);
                }
                QuickCreateAction::MoreOptions => {
                    self.event_editor = Some(EventEditorState::from_quick_create(&qc));
                }
                QuickCreateAction::Preview => {
                    use vietcal_core::quick_create::{ParseError, parse};

                    let now = if self.auth_state == AuthUiState::Fixture {
                        self.today.and_time(self.now_time)
                    } else {
                        Local::now().naive_local()
                    };
                    match parse(qc.phrase.as_deref().unwrap_or_default(), now, qc.day) {
                        Ok(draft) => {
                            self.event_editor = Some(EventEditorState::from_phrase(&qc, draft))
                        }
                        Err(error) => {
                            qc.phrase_error = Some(match error {
                                ParseError::MissingTitle => "Thêm tên cho sự kiện.",
                                ParseError::MissingDateOrTime => {
                                    "Nhập ngày hoặc giờ, ví dụ: họp 3 giờ chiều thứ Năm."
                                }
                                ParseError::Date => {
                                    "Ngày hoặc thứ không hợp lệ. Hãy sửa câu và thử lại."
                                }
                                ParseError::Time => {
                                    "Giờ hoặc khoảng giờ không hợp lệ. Hãy sửa câu và thử lại."
                                }
                            });
                            self.quick_create = Some(qc);
                        }
                    }
                }
                QuickCreateAction::Cancel => {}
            }
        }

        // Event detail popover (skip closing on the exact click that opened it)
        if let Some(mut pop) = self.event_popover.take() {
            let mut action = show_event_popover(
                &ctx,
                &tokens,
                &self.calendars,
                self.source.as_mut(),
                &mut pop,
            );
            if matches!(
                action,
                EventPopoverAction::Edit | EventPopoverAction::Delete
            ) {
                pop.requested = Some(std::mem::replace(&mut action, EventPopoverAction::None));
            }
            if pop.full_event.is_some()
                && let Some(requested) = pop.requested.take()
            {
                action = requested;
            }
            match action {
                EventPopoverAction::None => {
                    self.event_popover = Some(pop);
                }
                EventPopoverAction::Rsvp(resp) => {
                    let ev_id = pop.occ.event_id.clone();
                    if !self.source.respond_provider_rsvp(
                        &ev_id,
                        &pop.occ.instance_key,
                        resp.clone(),
                    ) {
                        pop.occ.answer = match resp.answer {
                            vietcal_client::Reply::Yes => AttendeeAnswer::Yes,
                            vietcal_client::Reply::No => AttendeeAnswer::No,
                            vietcal_client::Reply::Maybe => AttendeeAnswer::Maybe,
                        };
                        self.source.respond_rsvp(&ev_id, resp, &ctx);
                    }
                    self.event_popover = Some(pop);
                }
                EventPopoverAction::ProposeTime(timed) => {
                    let ev_id = pop.occ.event_id.clone();
                    self.source.propose_time(&ev_id, timed, &ctx);
                    self.event_popover = Some(pop);
                }
                EventPopoverAction::Edit => {
                    if let Some(ev) = pop.full_event {
                        let editor = EventEditorState::from_event(&ev, Some(pop.occ.instance_key));
                        self.event_editor = Some(editor);
                    }
                }
                EventPopoverAction::Delete => {
                    if let Some(ev) = pop.full_event {
                        let date = match &pop.occ.when {
                            When::AllDay { start_date, .. } => *start_date,
                            When::Timed { start, .. } => start.date(),
                        };
                        if ev.repeat.is_some() {
                            self.scope_dialog = Some(PendingScopeAction {
                                dialog: ScopeDialogState {
                                    action: ScopeActionKind::Delete,
                                    date,
                                    selected: Scope::This,
                                },
                                payload: PendingScopePayload::Delete {
                                    event_id: ev.id.clone(),
                                    instance_key: Some(pop.occ.instance_key),
                                    previous: Some(Box::new(ev)),
                                },
                            });
                        } else {
                            let ev_id = ev.id.clone();
                            self.source.delete_event(
                                &ev_id,
                                Scope::All,
                                Some(&pop.occ.instance_key),
                                Some(ev),
                                &ctx,
                            );
                        }
                    }
                }
                EventPopoverAction::History => {
                    self.history_dialog = HistoryDialogState {
                        open: true,
                        event_id: pop.occ.event_id.clone(),
                        event_title: pop.occ.title.clone(),
                    };
                }
                EventPopoverAction::OpenMeetingUrl(url) => {
                    self.last_opened_meeting_url = Some(url.clone());
                    #[cfg(not(test))]
                    {
                        ctx.open_url(egui::OpenUrl::new_tab(&url));
                        self.status_hint = Some("Đang mở liên kết họp...".to_string());
                    }
                    #[cfg(test)]
                    {
                        self.status_hint = Some(format!("Đang mở liên kết họp: {url}"));
                    }
                }
                EventPopoverAction::Close => {}
            }
        }

        // Full event editor
        if let Some(mut ed) = self.event_editor.take() {
            let own_email = self
                .session
                .as_ref()
                .map(|s| s.user.email.as_str())
                .unwrap_or("");
            ed.server_configured = self.server_configured();
            match show_event_editor(
                &ctx,
                &tokens,
                &self.calendars,
                &self.account_groups,
                self.source.as_mut(),
                own_email,
                &mut ed,
            ) {
                EventEditorAction::None => {
                    self.event_editor = Some(ed);
                }
                EventEditorAction::Save(input) => {
                    let input = *input;
                    self.source.set_last_used_calendar(&input.calendar_id);
                    if let Some(event_id) = ed.editing_event_id.clone() {
                        if ed.had_repeat_originally {
                            // The dialog names the occurrence that was opened, not an edited date.
                            let date = ed.opened_date.unwrap_or(self.anchor_date);
                            self.scope_dialog = Some(PendingScopeAction {
                                dialog: ScopeDialogState {
                                    action: ScopeActionKind::Edit,
                                    date,
                                    selected: Scope::This,
                                },
                                payload: PendingScopePayload::Edit {
                                    event_id,
                                    instance_key: ed.instance_key.clone(),
                                    input: Box::new(input),
                                    previous: ed.original_event.clone().map(Box::new),
                                },
                            });
                        } else {
                            self.source.update_event(
                                &event_id,
                                Scope::All,
                                ed.instance_key.as_deref(),
                                input,
                                ed.original_event.clone(),
                                &ctx,
                            );
                        }
                    } else {
                        self.source.create_event(input, &ctx);
                    }
                }
                EventEditorAction::Delete => {
                    if let Some(event_id) = ed.editing_event_id.clone() {
                        if ed.had_repeat_originally {
                            // The dialog names the occurrence that was opened, not an edited date.
                            let date = ed.opened_date.unwrap_or(self.anchor_date);
                            self.scope_dialog = Some(PendingScopeAction {
                                dialog: ScopeDialogState {
                                    action: ScopeActionKind::Delete,
                                    date,
                                    selected: Scope::This,
                                },
                                payload: PendingScopePayload::Delete {
                                    event_id,
                                    instance_key: ed.instance_key.clone(),
                                    previous: ed.original_event.clone().map(Box::new),
                                },
                            });
                        } else {
                            self.source.delete_event(
                                &event_id,
                                Scope::All,
                                ed.instance_key.as_deref(),
                                ed.original_event.clone(),
                                &ctx,
                            );
                        }
                    }
                }
                EventEditorAction::Cancel => {}
            }
        }

        // D4: Local event version history viewer & restore
        if self.history_dialog.open {
            let revisions = self
                .source
                .list_event_history(&self.history_dialog.event_id);
            match show_history_dialog(&ctx, &tokens, &self.history_dialog, &revisions) {
                HistoryAction::None => {}
                HistoryAction::Restore(rev) => {
                    self.source.restore_event_revision(&rev, &ctx);
                    self.history_dialog.open = false;
                    self.status_hint =
                        Some(format!("Đã khôi phục phiên bản \"{}\".", rev.event.title));
                }
                HistoryAction::Close => {
                    self.history_dialog.open = false;
                }
            }
        }

        // D4: 409 Conflict resolution dialog
        if let Some(conflict) = self.source.active_conflict().cloned() {
            match show_conflict_dialog(&ctx, &tokens, &conflict) {
                ConflictAction::None => {}
                ConflictAction::KeepLocal => {
                    self.source.resolve_conflict(true, &ctx);
                }
                ConflictAction::UseServer => {
                    self.source.resolve_conflict(false, &ctx);
                }
                ConflictAction::OpenHistory(ev_id) => {
                    self.history_dialog = HistoryDialogState {
                        open: true,
                        event_id: ev_id,
                        event_title: "Phiên bản cục bộ".to_string(),
                    };
                }
            }
        }

        // Bell invitations & notifications panel
        if self.bell_menu_open {
            let invs = self.source.list_invitations();
            let pending = self.source.list_pending_invitations().to_vec();
            match show_bell_panel(&ctx, &tokens, self.bell_btn_rect, &invs, &pending) {
                BellPanelAction::None => {}
                BellPanelAction::OpenEvent(occ) => {
                    self.bell_menu_open = false;
                    let target_date = match &occ.when {
                        When::AllDay { start_date, .. } => *start_date,
                        When::Timed { start, .. } => start.date(),
                    };
                    self.anchor_date = target_date;
                    self.mini_month_date = target_date;
                    let center = ctx.content_rect().center();
                    self.open_event_popover(
                        occ,
                        Rect::from_center_size(center, vec2(40.0, 24.0)),
                        &ctx,
                    );
                }
                BellPanelAction::Rsvp { event_id, reply } => {
                    self.source.respond_rsvp(
                        &event_id,
                        vietcal_client::Response {
                            answer: reply,
                            note: String::new(),
                        },
                        &ctx,
                    );
                }
                BellPanelAction::ApprovePending {
                    event_id,
                    trust_sender,
                } => {
                    self.source
                        .approve_pending_invitation(&event_id, trust_sender, &ctx);
                }
                BellPanelAction::RejectPending { event_id } => {
                    self.source.reject_pending_invitation(&event_id, &ctx);
                }
                BellPanelAction::Close => {
                    self.bell_menu_open = false;
                }
            }
        }

        // .ics import/export dialog
        if self.ics_dialog.open {
            show_ics_dialog(
                &ctx,
                &tokens,
                &self.calendars,
                self.source.as_mut(),
                &mut self.ics_dialog,
            );
        }

        // Contacts & birthdays dialog
        if self.contacts_dialog.open {
            show_contacts_dialog(
                &ctx,
                &tokens,
                self.source.as_mut(),
                &mut self.contacts_dialog,
            );
        }

        // Academic timetable paste/file import dialog
        if self.timetable_dialog.open {
            show_timetable_dialog(
                &ctx,
                &tokens,
                &self.calendars,
                self.source.as_mut(),
                &mut self.timetable_dialog,
            );
        }

        // Read-only iCalendar feed subscription dialog
        if self.subscription_dialog.open {
            show_subscription_dialog(
                &ctx,
                &tokens,
                self.source.as_mut(),
                &mut self.subscription_dialog,
            );
        }

        // Scope dialog (this / following / all)
        if let Some(mut pending) = self.scope_dialog.take() {
            match show_scope_dialog(&ctx, &tokens, &mut pending.dialog) {
                ScopeDialogResult::Pending => {
                    self.scope_dialog = Some(pending);
                }
                ScopeDialogResult::Confirmed(scope) => match pending.payload {
                    PendingScopePayload::Edit {
                        event_id,
                        instance_key,
                        input,
                        previous,
                    } => {
                        self.source.update_event(
                            &event_id,
                            scope,
                            instance_key.as_deref(),
                            *input,
                            previous.map(|p| *p),
                            &ctx,
                        );
                    }
                    PendingScopePayload::Delete {
                        event_id,
                        instance_key,
                        previous,
                    } => {
                        self.source.delete_event(
                            &event_id,
                            scope,
                            instance_key.as_deref(),
                            previous.map(|p| *p),
                            &ctx,
                        );
                    }
                },
                ScopeDialogResult::Cancelled => {}
            }
        }

        // Add-calendar flow, calendar checklist, … menus, F-Eco and add-a-person dialogs
        if (self.device_first || !self.account_groups.is_empty())
            && (self.account_dialog.is_open() || self.account_dialog.menu.is_some())
        {
            let groups = self.account_groups.clone();
            let signed_in_as = self.session.as_ref().map(|s| s.user.name.clone());
            let busy = self.auth_status.is_some();
            let auth_error = self.auth_error.clone();
            let auth_status = self.auth_status.clone();
            let people: Vec<vietcal_client::User> = self
                .source
                .searched_people()
                .unwrap_or_else(|| self.source.directory_people())
                .to_vec();
            let query = self.account_dialog.person_query.trim().to_lowercase();
            let person_options: Vec<crate::widgets::accounts::PersonOption> = people
                .iter()
                .filter(|u| {
                    query.is_empty()
                        || u.name.to_lowercase().contains(&query)
                        || u.email.to_lowercase().contains(&query)
                })
                .map(|u| crate::widgets::accounts::PersonOption {
                    id: u.id.clone(),
                    name: u.name.clone(),
                    subtitle: u.email.clone(),
                    added: self.followed_people.iter().any(|p| p.id == u.id),
                })
                .collect();
            let share_grants = match &self.account_dialog.screen {
                AccountScreen::ShareCalendar(cal_id) => self.source.get_calendar_grants(cal_id),
                _ => None,
            };
            let dir_groups = self.source.directory_groups();
            let action = show_account_dialog(
                &ctx,
                &tokens,
                &mut self.account_dialog,
                &groups,
                FecoForm {
                    server_url: &mut self.server_url,
                    email: &mut self.login_email,
                    password: &mut self.login_password,
                    busy,
                    signed_in_as: signed_in_as.as_deref(),
                    error: auth_error.as_deref(),
                    status: auth_status.as_deref(),
                },
                crate::widgets::accounts::PersonForm {
                    signed_in: self.session.is_some(),
                    options: &person_options,
                },
                ShareForm {
                    calendars: &self.calendars,
                    people: &people,
                    groups: dir_groups,
                    grants: share_grants,
                },
            );
            self.handle_account_action(action, &ctx);
        }

        // "Chưa đồng bộ" toast with a retry action
        let rejected = self.source.rejected_change();
        let can_discard = rejected.is_some();
        if let Some(message) = rejected.or_else(|| self.source.sync_failure()) {
            let mut retry = false;
            let mut discard = false;
            egui::Area::new(egui::Id::NULL.with("sync_failure_toast"))
                .anchor(egui::Align2::RIGHT_BOTTOM, [-24.0, -24.0])
                .order(egui::Order::Foreground)
                .show(&ctx, |ui| {
                    vs_dialog_frame(&tokens)
                        .inner_margin(Margin::same(14))
                        .show(ui, |ui| {
                            ui.set_width(340.0);
                            ui.label(
                                RichText::new("Chưa đồng bộ")
                                    .font(font_bold(ds::TEXT_SMALL))
                                    .color(tokens.heading),
                            );
                            ui.label(
                                RichText::new(&message)
                                    .font(font_medium(13.0))
                                    .color(tokens.muted_fg),
                            );
                            ui.add_space(6.0);
                            let button = |ui: &mut egui::Ui, label: &str| {
                                ui.add(
                                    egui::Button::new(
                                        RichText::new(label)
                                            .font(font_bold(ds::TEXT_SMALL))
                                            .color(tokens.link_color()),
                                    )
                                    .fill(Color32::TRANSPARENT)
                                    .stroke(Stroke::NONE),
                                )
                                .clicked()
                            };
                            ui.horizontal(|ui| {
                                retry = button(ui, "Thử lại ngay");
                                discard = can_discard && button(ui, "Bỏ thay đổi");
                            });
                        });
                });
            if retry {
                self.source.retry_sync();
            }
            if discard {
                self.source.discard_rejected_change();
            }
        }

        // Shortcuts & Offline Vietnamese Manual & First-run Tour
        show_shortcuts_dialog(&ctx, &tokens, &mut self.shortcuts_open);
        show_manual_window(&ctx, &tokens, &mut self.manual);
        if show_tour_overlay(&ctx, &tokens, &mut self.tour, &self.tour_anchors) {
            save_tour_seen();
        }

        // Undo snackbar ("Hoàn tác")
        if let Some(msg) = self.undo_snackbar.clone() {
            egui::Area::new(ui.scope_id().with("undo_snackbar"))
                .anchor(egui::Align2::LEFT_BOTTOM, [16.0, -16.0])
                .order(egui::Order::Foreground)
                .show(&ctx, |ui| {
                    Frame::new()
                        .fill(tokens.heading)
                        .corner_radius(ds::RADIUS_SM)
                        .inner_margin(Margin::symmetric(14, 10))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.label(
                                    RichText::new(msg)
                                        .font(font_medium(13.5))
                                        .color(tokens.card),
                                );
                                ui.add_space(8.0);
                                let undo_color = match tokens.mode {
                                    ThemeMode::Light => Color32::from_rgb(0xa5, 0xa4, 0xf7),
                                    ThemeMode::Dark => tokens.primary_strong,
                                };
                                if ui
                                    .add(
                                        egui::Button::new(
                                            RichText::new("Hoàn tác")
                                                .font(font_bold(13.5))
                                                .color(undo_color),
                                        )
                                        .fill(Color32::TRANSPARENT)
                                        .stroke(Stroke::NONE),
                                    )
                                    .clicked()
                                {
                                    self.perform_undo(&ctx);
                                }
                                if ui
                                    .add(
                                        egui::Button::new(
                                            RichText::new("×").size(14.0).color(tokens.card),
                                        )
                                        .fill(Color32::TRANSPARENT)
                                        .stroke(Stroke::NONE),
                                    )
                                    .clicked()
                                {
                                    self.undo_snackbar = None;
                                }
                            });
                        });
                });
        }

        // Subtle status toast
        if let Some(hint) = self.status_hint.clone() {
            egui::Area::new(ui.scope_id().with("status_hint_toast"))
                .anchor(egui::Align2::RIGHT_BOTTOM, [-16.0, -16.0])
                .order(egui::Order::Foreground)
                .show(&ctx, |ui| {
                    Frame::new()
                        .fill(tokens.heading)
                        .corner_radius(ds::RADIUS_SM)
                        .inner_margin(Margin::symmetric(14, 8))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.label(
                                    RichText::new(hint)
                                        .font(font_medium(13.0))
                                        .color(tokens.card),
                                );
                                if ui
                                    .add(
                                        egui::Button::new(
                                            RichText::new("×").size(13.0).color(tokens.card),
                                        )
                                        .frame(false),
                                    )
                                    .clicked()
                                {
                                    self.status_hint = None;
                                }
                            });
                        });
                });
        }
    }
}

use crate::auth::{
    AuthEvent, AuthSession, KeyringTokenStore, TokenStore, default_server_url, has_feco_oidc_env,
    spawn_dev_login, spawn_feco_pkce_login, spawn_startup_auth,
};
use crate::data::{
    Calendar, CalendarSource, InMemoryFixtureSource, Occurrence, VietCalClientSource,
};
use crate::lunar::LunarDisplayMode;
use crate::theme::{ThemeMode, ThemeTokens, apply_theme};
use crate::views::agenda::show_agenda_view;
use crate::views::month::show_month_view;
use crate::views::time_grid::{TimeGridOptions, show_time_grid};
use crate::views::year::show_year_view;
use crate::views::{CalendarView, monday_of_week, shift_months};
use crate::widgets::{HeaderState, SidebarState, show_header, show_sidebar};
use chrono::{Datelike, Duration, Local, NaiveDate, NaiveTime};
use egui::{Align2, CornerRadius, FontId, Frame, Key, Margin, RichText, Stroke, vec2};
use std::collections::{HashMap, HashSet};
use std::sync::{Arc, mpsc};
use tokio::runtime::Runtime;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AuthUiState {
    Fixture,
    Checking,
    SignIn,
    Submitting,
    SignedIn,
}

pub struct VietCalendarApp {
    rt: Option<Runtime>,
    token_store: Arc<dyn TokenStore>,
    auth_state: AuthUiState,
    auth_tx: mpsc::Sender<AuthEvent>,
    auth_rx: mpsc::Receiver<AuthEvent>,
    auth_error: Option<String>,
    startup_auth_started: bool,
    session: Option<AuthSession>,
    pub server_url: String,
    pub login_email: String,
    pub login_password: String,

    source: Box<dyn CalendarSource>,
    calendars: Vec<Calendar>,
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
    auto_scroll_to_now: bool,
    people_query: String,
    my_calendars_open: bool,
    other_calendars_open: bool,
    status_hint: Option<String>,
    fonts_configured: bool,
}

impl Default for VietCalendarApp {
    fn default() -> Self {
        let now = Local::now();
        Self::live(now.date_naive(), now.time())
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
        let (auth_tx, auth_rx) = mpsc::channel();
        Self {
            rt: None,
            token_store: Arc::new(KeyringTokenStore),
            auth_state: AuthUiState::Fixture,
            auth_tx,
            auth_rx,
            auth_error: None,
            startup_auth_started: true,
            session: None,
            server_url: default_server_url(),
            login_email: String::new(),
            login_password: String::new(),
            source,
            calendars,
            theme_mode: ThemeMode::Light,
            lunar_mode: LunarDisplayMode::Mung1AndRam,
            view: CalendarView::Week,
            anchor_date: today,
            mini_month_date: today,
            today,
            now_time,
            sidebar_open: true,
            view_menu_open: false,
            settings_menu_open: false,
            auto_scroll_to_now: true,
            people_query: String::new(),
            my_calendars_open: true,
            other_calendars_open: true,
            status_hint: None,
            fonts_configured: false,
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
        let (auth_tx, auth_rx) = mpsc::channel();
        Self {
            rt: Some(rt),
            token_store,
            auth_state: AuthUiState::Checking,
            auth_tx,
            auth_rx,
            auth_error: None,
            startup_auth_started: false,
            session: None,
            server_url,
            login_email: String::new(),
            login_password: String::new(),
            source: Box::new(InMemoryFixtureSource::new(today)),
            calendars: Vec::new(),
            theme_mode: ThemeMode::Light,
            lunar_mode: LunarDisplayMode::Mung1AndRam,
            view: CalendarView::Week,
            anchor_date: today,
            mini_month_date: today,
            today,
            now_time,
            sidebar_open: true,
            view_menu_open: false,
            settings_menu_open: false,
            auto_scroll_to_now: true,
            people_query: String::new(),
            my_calendars_open: true,
            other_calendars_open: true,
            status_hint: None,
            fonts_configured: false,
        }
    }

    pub fn is_signed_in(&self) -> bool {
        matches!(
            self.auth_state,
            AuthUiState::SignedIn | AuthUiState::Fixture
        )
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
        self.lunar_mode = match self.lunar_mode {
            LunarDisplayMode::Hidden => LunarDisplayMode::Mung1AndRam,
            LunarDisplayMode::Mung1AndRam | LunarDisplayMode::EveryDay => LunarDisplayMode::Hidden,
        };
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
        let visible_ids: HashSet<&str> = self
            .calendars
            .iter()
            .filter(|c| c.visible)
            .map(|c| c.id.as_str())
            .collect();
        self.source
            .list_occurrences(start, end)
            .into_iter()
            .filter(|o| visible_ids.contains(o.calendar_id.as_str()))
            .collect()
    }

    fn handle_shortcuts(&mut self, ctx: &egui::Context) {
        if ctx.egui_wants_keyboard_input() || !self.is_signed_in() {
            return;
        }
        ctx.input(|i| {
            if i.key_pressed(Key::L) {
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
            } else if i.key_pressed(Key::ArrowLeft) || i.key_pressed(Key::J) {
                self.shift_period(-1);
            } else if i.key_pressed(Key::ArrowRight) || i.key_pressed(Key::K) {
                self.shift_period(1);
            } else if i.key_pressed(Key::Escape) {
                self.view_menu_open = false;
                self.settings_menu_open = false;
                self.status_hint = None;
            }
        });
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
                AuthEvent::NeedsSignIn => {
                    self.auth_state = AuthUiState::SignIn;
                }
                AuthEvent::Authenticated(session) => {
                    self.auth_error = None;
                    self.auth_state = AuthUiState::SignedIn;
                    if let Some(rt) = &self.rt {
                        self.source = Box::new(VietCalClientSource::new(
                            session.client.clone(),
                            session.user.id.clone(),
                            rt.handle().clone(),
                            ctx,
                        ));
                    }
                    self.calendars.clear();
                    self.session = Some(session);
                }
                AuthEvent::Failed(msg) => {
                    self.auth_error = Some(msg);
                    self.auth_state = AuthUiState::SignIn;
                }
            }
        }
    }

    fn sign_out(&mut self) {
        self.token_store.clear_refresh_token();
        self.session = None;
        self.calendars.clear();
        self.auth_error = None;
        self.auth_state = AuthUiState::SignIn;
    }

    fn show_sign_in_ui(&mut self, ui: &mut egui::Ui, tokens: &ThemeTokens) {
        let ctx = ui.ctx().clone();
        egui::CentralPanel::default()
            .frame(Frame::new().fill(tokens.surface))
            .show(ui, |ui| {
                ui.vertical_centered(|ui| {
                    ui.add_space(64.0);
                    Frame::new()
                        .fill(tokens.surface)
                        .stroke(Stroke::new(1.0, tokens.line))
                        .corner_radius(CornerRadius::same(12))
                        .inner_margin(Margin::same(24))
                        .show(ui, |ui| {
                            ui.set_width(360.0);

                            // Brand
                            ui.horizontal(|ui| {
                                let (mark_rect, _) =
                                    ui.allocate_exact_size(vec2(32.0, 32.0), egui::Sense::hover());
                                ui.painter().rect_filled(
                                    mark_rect,
                                    CornerRadius::same(8),
                                    tokens.accent,
                                );
                                ui.painter().text(
                                    mark_rect.center(),
                                    Align2::CENTER_CENTER,
                                    "V",
                                    FontId::proportional(16.0),
                                    tokens.accent_ink,
                                );
                                ui.add_space(6.0);
                                ui.label(
                                    RichText::new("VietCalendar")
                                        .size(20.0)
                                        .color(tokens.ink),
                                );
                            });

                            ui.add_space(16.0);

                            if self.auth_state == AuthUiState::Checking {
                                ui.horizontal(|ui| {
                                    ui.spinner();
                                    ui.label(
                                        RichText::new("Đang kiểm tra phiên đăng nhập...")
                                            .color(tokens.muted),
                                    );
                                });
                                return;
                            }

                            let busy = self.auth_state == AuthUiState::Submitting;

                            if let Some(err) = &self.auth_error {
                                Frame::new()
                                    .fill(tokens.field)
                                    .stroke(Stroke::new(1.0, tokens.now))
                                    .corner_radius(CornerRadius::same(6))
                                    .inner_margin(Margin::same(10))
                                    .show(ui, |ui| {
                                        ui.label(RichText::new(err).size(12.5).color(tokens.now));
                                    });
                                ui.add_space(10.0);
                            }

                            ui.label(RichText::new("Máy chủ").size(12.5).color(tokens.muted));
                            ui.add_space(4.0);
                            ui.add_enabled(
                                !busy,
                                egui::TextEdit::singleline(&mut self.server_url)
                                    .desired_width(360.0)
                                    .hint_text("http://127.0.0.1:3000"),
                            );

                            ui.add_space(14.0);

                            // F-Eco browser PKCE login button
                            let feco_btn = egui::Button::new(
                                RichText::new("Đăng nhập bằng F-Eco")
                                    .size(14.0)
                                    .color(tokens.accent_ink),
                            )
                            .fill(tokens.accent)
                            .stroke(Stroke::NONE)
                            .corner_radius(CornerRadius::same(18))
                            .min_size(vec2(360.0, 38.0));

                            if ui.add_enabled(!busy, feco_btn).clicked() {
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

                            ui.add_space(16.0);
                            let (sep_rect, _) =
                                ui.allocate_exact_size(vec2(360.0, 1.0), egui::Sense::hover());
                            ui.painter().line_segment(
                                [sep_rect.left_center(), sep_rect.right_center()],
                                Stroke::new(1.0, tokens.line),
                            );
                            ui.add_space(12.0);

                            ui.label(
                                RichText::new("Đăng nhập nội bộ (Dev)")
                                    .size(13.0)
                                    .color(tokens.muted),
                            );
                            ui.add_space(6.0);

                            ui.label(RichText::new("Email").size(12.0).color(tokens.muted));
                            ui.add_enabled(
                                !busy,
                                egui::TextEdit::singleline(&mut self.login_email)
                                    .desired_width(360.0)
                                    .hint_text("admin@vietcalendar.local"),
                            );
                            ui.add_space(8.0);

                            ui.label(RichText::new("Mật khẩu").size(12.0).color(tokens.muted));
                            ui.add_enabled(
                                !busy,
                                egui::TextEdit::singleline(&mut self.login_password)
                                    .password(true)
                                    .hint_text("Mật khẩu")
                                    .desired_width(360.0),
                            );
                            ui.add_space(12.0);

                            let submit_pressed = !busy
                                && ui.input(|i| i.key_pressed(Key::Enter))
                                && !self.login_email.trim().is_empty();

                            let dev_btn = egui::Button::new(
                                RichText::new(if busy {
                                    "Đang đăng nhập..."
                                } else {
                                    "Đăng nhập"
                                })
                                .size(14.0)
                                .color(tokens.ink),
                            )
                            .fill(tokens.field)
                            .stroke(Stroke::new(1.0, tokens.line))
                            .corner_radius(CornerRadius::same(18))
                            .min_size(vec2(360.0, 36.0));

                            if (ui.add_enabled(!busy, dev_btn).clicked() || submit_pressed)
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

impl eframe::App for VietCalendarApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        if !self.fonts_configured {
            crate::fonts::configure_vietnamese_fonts(&ctx);
            self.fonts_configured = true;
        }

        let tokens = ThemeTokens::for_mode(self.theme_mode);
        apply_theme(&ctx, &tokens);

        if self.auth_state != AuthUiState::Fixture {
            self.poll_auth(&ctx);
        }

        if !self.is_signed_in() {
            self.show_sign_in_ui(ui, &tokens);
            return;
        }

        if self.source.poll() {
            self.calendars = self.source.list_calendars();
        }
        let (vis_start, vis_end) = self.visible_range();
        self.source.ensure_range(vis_start, vis_end, &ctx);

        self.handle_shortcuts(&ctx);

        let initials = self
            .session
            .as_ref()
            .map(|s| user_initials(&s.user.name))
            .unwrap_or_else(|| "AN".to_string());
        let user_name = self.session.as_ref().map(|s| s.user.name.clone());
        let is_authenticated = self.auth_state == AuthUiState::SignedIn;

        // Top Header (64px)
        egui::Panel::top("header_panel")
            .frame(Frame::new().fill(tokens.surface))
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
                        is_authenticated,
                        view_menu_open: &mut self.view_menu_open,
                        settings_menu_open: &mut self.settings_menu_open,
                        status_hint: &mut self.status_hint,
                    },
                );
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
                if let Some(m) = action.set_lunar_mode {
                    self.lunar_mode = m;
                }
                if action.refresh {
                    self.source.refresh(&ctx);
                }
                if action.sign_out {
                    self.sign_out();
                }
            });

        if !self.is_signed_in() {
            return;
        }

        // Collapsible Sidebar (256px)
        if self.sidebar_open {
            egui::Panel::left("sidebar_panel")
                .resizable(false)
                .exact_size(256.0)
                .frame(Frame::new().fill(tokens.surface))
                .show(ui, |ui| {
                    let picked = show_sidebar(
                        ui,
                        &tokens,
                        SidebarState {
                            mini_month_date: &mut self.mini_month_date,
                            selected_date: &mut self.anchor_date,
                            today: self.today,
                            lunar_mode: self.lunar_mode,
                            people_query: &mut self.people_query,
                            my_calendars_open: &mut self.my_calendars_open,
                            other_calendars_open: &mut self.other_calendars_open,
                            calendars: &mut self.calendars,
                            status_hint: &mut self.status_hint,
                        },
                    );
                    if let Some(d) = picked {
                        self.anchor_date = d;
                    }
                });
        }

        // Main calendar canvas
        egui::CentralPanel::default()
            .frame(Frame::new().fill(tokens.surface))
            .show(ui, |ui| {
                // Loading / Error states in Vietnamese
                if let Some(err) = self.source.error().map(str::to_string) {
                    Frame::new()
                        .fill(tokens.field)
                        .stroke(Stroke::new(1.0, tokens.now))
                        .inner_margin(Margin::symmetric(12, 6))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.label(RichText::new(err).size(12.5).color(tokens.now));
                                if ui.button("Thử lại").clicked() {
                                    self.source.refresh(&ctx);
                                }
                            });
                        });
                } else if self.source.is_loading() {
                    Frame::new()
                        .fill(tokens.accent_soft)
                        .inner_margin(Margin::symmetric(12, 4))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.spinner();
                                ui.label(
                                    RichText::new("Đang tải lịch...")
                                        .size(12.5)
                                        .color(tokens.accent),
                                );
                            });
                        });
                }

                let cal_map: HashMap<&str, &Calendar> =
                    self.calendars.iter().map(|c| (c.id.as_str(), c)).collect();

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
                        let consumed = show_time_grid(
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
                            },
                        );
                        if consumed {
                            self.auto_scroll_to_now = false;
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
                        let occs =
                            self.visible_occurrences(grid_start, grid_start + Duration::days(41));
                        if let Some(clicked) = show_month_view(
                            ui,
                            &tokens,
                            &cal_map,
                            &occs,
                            self.anchor_date,
                            self.today,
                            self.lunar_mode,
                        ) {
                            self.anchor_date = clicked;
                            self.mini_month_date = clicked;
                        }
                    }
                    CalendarView::Agenda => {
                        let occs = self.visible_occurrences(
                            self.anchor_date,
                            self.anchor_date + Duration::days(30),
                        );
                        show_agenda_view(
                            ui,
                            &tokens,
                            &cal_map,
                            &occs,
                            self.anchor_date,
                            self.today,
                            self.lunar_mode,
                        );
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

        // Subtle status toast for placeholder actions
        if let Some(hint) = self.status_hint.clone() {
            egui::Area::new(ui.scope_id().with("status_hint_toast"))
                .anchor(egui::Align2::RIGHT_BOTTOM, [-16.0, -16.0])
                .order(egui::Order::Foreground)
                .show(&ctx, |ui| {
                    Frame::new()
                        .fill(tokens.ink)
                        .corner_radius(CornerRadius::same(16))
                        .inner_margin(Margin::symmetric(12, 6))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.label(RichText::new(hint).size(12.0).color(tokens.surface));
                                if ui
                                    .add(
                                        egui::Button::new(
                                            RichText::new("×").size(13.0).color(tokens.surface),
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

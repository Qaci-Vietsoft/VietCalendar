use crate::data::{Calendar, CalendarSource, InMemoryFixtureSource, Occurrence};
use crate::lunar::LunarDisplayMode;
use crate::theme::{ThemeMode, ThemeTokens, apply_theme};
use crate::views::agenda::show_agenda_view;
use crate::views::month::show_month_view;
use crate::views::time_grid::{TimeGridOptions, show_time_grid};
use crate::views::year::show_year_view;
use crate::views::{CalendarView, monday_of_week, shift_months};
use crate::widgets::{HeaderState, SidebarState, show_header, show_sidebar};
use chrono::{Datelike, Duration, Local, NaiveDate, NaiveTime};
use egui::{CornerRadius, Frame, Key, Margin, RichText};
use std::collections::{HashMap, HashSet};

pub struct VietCalendarApp {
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
        Self::new(now.date_naive(), now.time())
    }
}

impl VietCalendarApp {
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
        Self {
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
        if ctx.egui_wants_keyboard_input() {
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
        self.handle_shortcuts(&ctx);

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
            });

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

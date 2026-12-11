pub mod d3;
pub mod editor;
pub mod help;
pub mod popovers;

use crate::data::{Calendar, CalendarGroup};
use crate::icons::{Icon, icon_button, paint_icon};
use crate::lunar::{LunarDisplayMode, solar_to_lunar};
use crate::people::{
    FollowedPerson, MAX_FOLLOWED_PEOPLE, PersonOverlay, matches_vi, next_free_color_index,
    person_color,
};
use crate::theme::{ThemeMode, ThemeTokens};
use crate::views::{CalendarView, month_grid_days, shift_months};
use chrono::{Datelike, NaiveDate};
use egui::{
    Align2, Color32, CornerRadius, FontId, Frame, Margin, Rect, RichText, Stroke, pos2, vec2,
};
use vietcal_client::{Department, User};

pub struct HeaderAction {
    pub toggle_sidebar: bool,
    pub go_today: bool,
    pub prev_period: bool,
    pub next_period: bool,
    pub set_view: Option<CalendarView>,
    pub toggle_lunar: bool,
    pub toggle_theme: bool,
    pub set_lunar_mode: Option<LunarDisplayMode>,
    pub sign_out: bool,
    pub refresh: bool,
    pub open_manual: Option<&'static str>,
    pub open_shortcuts: bool,
    pub start_tour: bool,
    pub open_ics_dialog: bool,
    pub open_timetable_dialog: bool,
    pub open_subscription_dialog: bool,
    pub test_notification: bool,
    pub toggle_bell_panel: bool,
    pub bell_btn_rect: Rect,
    pub view_btn_rect: Rect,
}

impl Default for HeaderAction {
    fn default() -> Self {
        Self {
            toggle_sidebar: false,
            go_today: false,
            prev_period: false,
            next_period: false,
            set_view: None,
            toggle_lunar: false,
            toggle_theme: false,
            set_lunar_mode: None,
            sign_out: false,
            refresh: false,
            open_manual: None,
            open_shortcuts: false,
            start_tour: false,
            open_ics_dialog: false,
            open_timetable_dialog: false,
            open_subscription_dialog: false,
            test_notification: false,
            toggle_bell_panel: false,
            bell_btn_rect: Rect::NOTHING,
            view_btn_rect: Rect::NOTHING,
        }
    }
}

pub struct HeaderState<'a> {
    pub current_view: CalendarView,
    pub anchor_date: NaiveDate,
    pub lunar_mode: LunarDisplayMode,
    pub user_initials: &'a str,
    pub user_name: Option<&'a str>,
    pub server_url: &'a mut String,
    pub is_authenticated: bool,
    pub view_menu_open: &'a mut bool,
    pub settings_menu_open: &'a mut bool,
    pub help_menu_open: &'a mut bool,
    pub bell_menu_open: &'a mut bool,
    pub bell_unread_count: usize,
    pub desktop_notifications_enabled: &'a mut bool,
    pub status_hint: &'a mut Option<String>,
}

pub fn show_header(
    ui: &mut egui::Ui,
    tokens: &ThemeTokens,
    state: HeaderState<'_>,
) -> HeaderAction {
    let HeaderState {
        current_view,
        anchor_date,
        lunar_mode,
        user_initials,
        user_name,
        server_url,
        is_authenticated,
        view_menu_open,
        settings_menu_open,
        help_menu_open,
        bell_menu_open,
        bell_unread_count,
        desktop_notifications_enabled,
        status_hint,
    } = state;
    let mut action = HeaderAction::default();
    let mut view_btn_rect = Rect::NOTHING;
    let mut settings_btn_rect = Rect::NOTHING;
    let mut help_btn_rect = Rect::NOTHING;
    let mut bell_btn_rect = Rect::NOTHING;

    Frame::new()
        .fill(tokens.surface)
        .inner_margin(Margin::symmetric(8, 0))
        .show(ui, |ui| {
            ui.set_height(64.0);
            ui.horizontal_centered(|ui| {
                ui.spacing_mut().item_spacing.x = 4.0;

                if icon_button(
                    ui,
                    40.0,
                    Icon::Menu,
                    tokens.muted,
                    tokens.field,
                    "Ẩn/hiện thanh bên",
                )
                .clicked()
                {
                    action.toggle_sidebar = true;
                }

                // Brand mark + title
                ui.add_space(4.0);
                let (mark_rect, _) = ui.allocate_exact_size(vec2(32.0, 32.0), egui::Sense::hover());
                ui.painter()
                    .rect_filled(mark_rect, CornerRadius::same(8), tokens.accent);
                ui.painter().text(
                    mark_rect.center(),
                    Align2::CENTER_CENTER,
                    "V",
                    FontId::proportional(16.0),
                    tokens.accent_ink,
                );
                ui.add_space(4.0);
                ui.add_sized(
                    vec2(142.0, 32.0),
                    egui::Label::new(RichText::new("VietCalendar").size(19.0).color(tokens.muted)),
                );

                // Hôm nay pill
                let today_btn =
                    egui::Button::new(RichText::new("Hôm nay").size(14.0).color(tokens.ink))
                        .fill(tokens.surface)
                        .stroke(Stroke::new(1.0, tokens.line))
                        .corner_radius(CornerRadius::same(18))
                        .min_size(vec2(84.0, 36.0));
                if ui.add(today_btn).on_hover_text("Về hôm nay (T)").clicked() {
                    action.go_today = true;
                }

                ui.add_space(4.0);
                if icon_button(
                    ui,
                    36.0,
                    Icon::ChevronLeft,
                    tokens.muted,
                    tokens.field,
                    "Kỳ trước",
                )
                .clicked()
                {
                    action.prev_period = true;
                }
                if icon_button(
                    ui,
                    36.0,
                    Icon::ChevronRight,
                    tokens.muted,
                    tokens.field,
                    "Kỳ sau",
                )
                .clicked()
                {
                    action.next_period = true;
                }

                ui.add_space(6.0);
                let period_title = format_period_title(current_view, anchor_date);
                ui.label(RichText::new(period_title).size(21.0).color(tokens.ink));

                // Right-side controls
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 4.0;
                    ui.add_space(4.0);

                    // Avatar
                    let (av_rect, av_resp) =
                        ui.allocate_exact_size(vec2(32.0, 32.0), egui::Sense::hover());
                    ui.painter()
                        .circle_filled(av_rect.center(), 16.0, tokens.accent_soft);
                    ui.painter().text(
                        av_rect.center(),
                        Align2::CENTER_CENTER,
                        user_initials,
                        FontId::proportional(12.5),
                        tokens.accent,
                    );
                    if let Some(name) = user_name {
                        av_resp.on_hover_text(name);
                    }

                    ui.add_space(6.0);

                    // View switcher pill (text + vector ChevronDown icon)
                    let view_label = current_view.label();
                    let pill_w = match current_view {
                        CalendarView::Agenda => 114.0,
                        _ => 92.0,
                    };
                    let (view_rect, view_resp) =
                        ui.allocate_exact_size(vec2(pill_w, 36.0), egui::Sense::click());
                    let pill_bg = if view_resp.hovered() {
                        tokens.field
                    } else {
                        tokens.surface
                    };
                    ui.painter()
                        .rect_filled(view_rect, CornerRadius::same(18), pill_bg);
                    ui.painter().rect_stroke(
                        view_rect,
                        CornerRadius::same(18),
                        Stroke::new(1.0, tokens.line),
                        egui::StrokeKind::Inside,
                    );
                    ui.painter().text(
                        pos2(view_rect.left() + 16.0, view_rect.center().y),
                        Align2::LEFT_CENTER,
                        view_label,
                        FontId::proportional(14.0),
                        tokens.ink,
                    );
                    paint_icon(
                        ui.painter(),
                        Rect::from_center_size(
                            pos2(view_rect.right() - 16.0, view_rect.center().y),
                            vec2(14.0, 14.0),
                        ),
                        Icon::ChevronDown,
                        tokens.muted,
                    );
                    view_resp.widget_info(|| {
                        egui::WidgetInfo::labeled(egui::Role::Button, true, view_label)
                    });
                    let view_resp = view_resp.on_hover_text("Chuyển chế độ xem");
                    view_btn_rect = view_resp.rect;
                    if view_resp.clicked() {
                        *view_menu_open = !*view_menu_open;
                        *settings_menu_open = false;
                    }

                    // Settings button (with theme & lunar settings)
                    let settings_resp = icon_button(
                        ui,
                        40.0,
                        Icon::Settings,
                        tokens.muted,
                        tokens.field,
                        "Cài đặt",
                    );
                    settings_btn_rect = settings_resp.rect;
                    if settings_resp.clicked() {
                        *settings_menu_open = !*settings_menu_open;
                        *view_menu_open = false;
                        *help_menu_open = false;
                    }

                    // Help button (? menu)
                    let help_resp = icon_button(
                        ui,
                        40.0,
                        Icon::Help,
                        tokens.muted,
                        tokens.field,
                        "Trợ giúp (?)",
                    );
                    help_btn_rect = help_resp.rect;
                    if help_resp.clicked() {
                        *help_menu_open = !*help_menu_open;
                        *view_menu_open = false;
                        *settings_menu_open = false;
                    }

                    // Bell button with unread red dot when invitations are pending
                    let bell_resp = icon_button(
                        ui,
                        40.0,
                        Icon::Bell,
                        tokens.muted,
                        tokens.field,
                        "Thông báo & Lời mời",
                    );
                    if bell_unread_count > 0 {
                        ui.painter().circle_filled(
                            pos2(bell_resp.rect.right() - 10.0, bell_resp.rect.top() + 10.0),
                            4.0,
                            tokens.now,
                        );
                    }
                    bell_btn_rect = bell_resp.rect;
                    if bell_resp.clicked() {
                        *bell_menu_open = !*bell_menu_open;
                        *view_menu_open = false;
                        *settings_menu_open = false;
                        *help_menu_open = false;
                        action.toggle_bell_panel = true;
                    }

                    // Search button placeholder
                    if icon_button(
                        ui,
                        40.0,
                        Icon::Search,
                        tokens.muted,
                        tokens.field,
                        "Tìm sự kiện (/)",
                    )
                    .clicked()
                    {
                        *status_hint =
                            Some("Tìm kiếm sự kiện sẽ kết nối máy chủ ở bản D1+.".to_string());
                    }

                    // Moon toggle for lunar labels + L shortcut
                    let moon_active = lunar_mode != LunarDisplayMode::Hidden;
                    let moon_color = if moon_active {
                        tokens.accent
                    } else {
                        tokens.muted
                    };
                    let moon_hover = if moon_active {
                        tokens.accent_soft
                    } else {
                        tokens.field
                    };
                    let moon_resp = icon_button(
                        ui,
                        40.0,
                        Icon::Moon,
                        moon_color,
                        moon_hover,
                        "Bật/tắt lịch âm (L)",
                    );
                    if moon_active {
                        ui.painter().circle_stroke(
                            moon_resp.rect.center(),
                            18.0,
                            Stroke::new(1.0, tokens.accent_soft),
                        );
                    }
                    if moon_resp.clicked() {
                        action.toggle_lunar = true;
                    }
                });
            });
        });

    // View dropdown popup
    if *view_menu_open {
        let pos = pos2(view_btn_rect.left(), view_btn_rect.bottom() + 4.0);
        let area_resp = egui::Area::new(ui.scope_id().with("view_dropdown_popup"))
            .order(egui::Order::Foreground)
            .fixed_pos(pos)
            .show(ui.ctx(), |ui| {
                Frame::new()
                    .fill(tokens.surface)
                    .stroke(Stroke::new(1.0, tokens.line))
                    .corner_radius(CornerRadius::same(8))
                    .inner_margin(Margin::symmetric(4, 6))
                    .show(ui, |ui| {
                        ui.set_width(188.0);
                        for view in CalendarView::ALL {
                            let selected = view == current_view;
                            let row = ui.horizontal(|ui| {
                                let btn = egui::Button::new(
                                    RichText::new(view.label()).size(14.0).color(if selected {
                                        tokens.accent
                                    } else {
                                        tokens.ink
                                    }),
                                )
                                .fill(if selected {
                                    tokens.accent_soft
                                } else {
                                    Color32::TRANSPARENT
                                })
                                .stroke(Stroke::NONE)
                                .min_size(vec2(140.0, 32.0));
                                let r = ui.add(btn);
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        ui.add_space(8.0);
                                        ui.label(
                                            RichText::new(view.shortcut_hint())
                                                .size(12.0)
                                                .color(tokens.faint),
                                        );
                                    },
                                );
                                r
                            });
                            if row.inner.clicked() {
                                action.set_view = Some(view);
                                *view_menu_open = false;
                            }
                        }
                    });
            });

        if ui.input(|i| i.pointer.any_click())
            && !area_resp.response.hovered()
            && !view_btn_rect.contains(ui.input(|i| i.pointer.interact_pos().unwrap_or_default()))
        {
            *view_menu_open = false;
        }
    }

    // Settings popup (Theme toggle + Lunar mode)
    if *settings_menu_open {
        let pos = pos2(
            (settings_btn_rect.right() - 230.0).max(8.0),
            settings_btn_rect.bottom() + 4.0,
        );
        let area_resp = egui::Area::new(ui.scope_id().with("settings_dropdown_popup"))
            .order(egui::Order::Foreground)
            .fixed_pos(pos)
            .show(ui.ctx(), |ui| {
                Frame::new()
                    .fill(tokens.surface)
                    .stroke(Stroke::new(1.0, tokens.line))
                    .corner_radius(CornerRadius::same(8))
                    .inner_margin(Margin::symmetric(10, 10))
                    .show(ui, |ui| {
                        ui.set_width(220.0);
                        ui.label(RichText::new("Giao diện").size(12.0).color(tokens.muted));
                        ui.add_space(4.0);
                        let next_theme = tokens.mode.toggle();
                        let theme_label = match tokens.mode {
                            ThemeMode::Light => "Chuyển sang chế độ Tối",
                            ThemeMode::Dark => "Chuyển sang chế độ Sáng",
                        };
                        let theme_btn = egui::Button::new(
                            RichText::new(theme_label).size(13.5).color(tokens.ink),
                        )
                        .fill(tokens.field)
                        .stroke(Stroke::new(1.0, tokens.line))
                        .min_size(vec2(210.0, 32.0));
                        if ui
                            .add(theme_btn)
                            .on_hover_text(format!("Chủ đề: {}", next_theme.label()))
                            .clicked()
                        {
                            action.toggle_theme = true;
                            *settings_menu_open = false;
                        }

                        ui.add_space(10.0);
                        ui.label(RichText::new("Lịch âm").size(12.0).color(tokens.muted));
                        ui.add_space(4.0);
                        for mode in [
                            LunarDisplayMode::Mung1AndRam,
                            LunarDisplayMode::EveryDay,
                            LunarDisplayMode::Hidden,
                        ] {
                            let active = mode == lunar_mode;
                            let btn = egui::Button::new(
                                RichText::new(mode.label()).size(13.0).color(if active {
                                    tokens.accent
                                } else {
                                    tokens.ink
                                }),
                            )
                            .fill(if active {
                                tokens.accent_soft
                            } else {
                                Color32::TRANSPARENT
                            })
                            .stroke(Stroke::NONE)
                            .min_size(vec2(210.0, 28.0));
                            if ui.add(btn).clicked() {
                                action.set_lunar_mode = Some(mode);
                                *settings_menu_open = false;
                            }
                        }

                        ui.add_space(10.0);
                        ui.label(
                            RichText::new("Thông báo & Dữ liệu")
                                .size(12.0)
                                .color(tokens.muted),
                        );
                        ui.add_space(4.0);
                        ui.checkbox(desktop_notifications_enabled, "Thông báo máy tính");
                        ui.horizontal(|ui| {
                            if ui
                                .add(
                                    egui::Button::new(
                                        RichText::new("Thử thông báo").size(12.5).color(tokens.ink),
                                    )
                                    .fill(tokens.field)
                                    .stroke(Stroke::new(1.0, tokens.line)),
                                )
                                .clicked()
                            {
                                action.test_notification = true;
                                *settings_menu_open = false;
                            }
                            if ui
                                .add(
                                    egui::Button::new(
                                        RichText::new("Nhập / xuất .ics")
                                            .size(12.5)
                                            .color(tokens.ink),
                                    )
                                    .fill(tokens.field)
                                    .stroke(Stroke::new(1.0, tokens.line)),
                                )
                                .clicked()
                            {
                                action.open_ics_dialog = true;
                                *settings_menu_open = false;
                            }
                        });
                        ui.add_space(4.0);
                        ui.horizontal(|ui| {
                            if ui
                                .add(
                                    egui::Button::new(
                                        RichText::new("Nhập thời khóa biểu")
                                            .size(12.5)
                                            .color(tokens.ink),
                                    )
                                    .fill(tokens.field)
                                    .stroke(Stroke::new(1.0, tokens.line)),
                                )
                                .clicked()
                            {
                                action.open_timetable_dialog = true;
                                *settings_menu_open = false;
                            }
                            if ui
                                .add(
                                    egui::Button::new(
                                        RichText::new("Đăng ký lịch (.ics)")
                                            .size(12.5)
                                            .color(tokens.ink),
                                    )
                                    .fill(tokens.field)
                                    .stroke(Stroke::new(1.0, tokens.line)),
                                )
                                .clicked()
                            {
                                action.open_subscription_dialog = true;
                                *settings_menu_open = false;
                            }
                        });

                        ui.add_space(10.0);
                        ui.label(RichText::new("Máy chủ").size(12.0).color(tokens.muted));
                        ui.add_space(4.0);
                        ui.add(
                            egui::TextEdit::singleline(server_url)
                                .desired_width(210.0)
                                .hint_text("http://127.0.0.1:3000"),
                        );
                        ui.add_space(6.0);
                        ui.horizontal(|ui| {
                            let refresh_btn = egui::Button::new(
                                RichText::new("Tải lại").size(12.5).color(tokens.ink),
                            )
                            .fill(tokens.field)
                            .stroke(Stroke::new(1.0, tokens.line));
                            if ui.add(refresh_btn).clicked() {
                                action.refresh = true;
                                *settings_menu_open = false;
                            }
                            if is_authenticated {
                                let out_btn = egui::Button::new(
                                    RichText::new("Đăng xuất").size(12.5).color(tokens.now),
                                )
                                .fill(tokens.surface)
                                .stroke(Stroke::new(1.0, tokens.line));
                                if ui.add(out_btn).clicked() {
                                    action.sign_out = true;
                                    *settings_menu_open = false;
                                }
                            }
                        });
                    });
            });

        if ui.input(|i| i.pointer.any_click())
            && !area_resp.response.hovered()
            && !settings_btn_rect
                .contains(ui.input(|i| i.pointer.interact_pos().unwrap_or_default()))
        {
            *settings_menu_open = false;
        }
    }

    action.view_btn_rect = view_btn_rect;
    action.bell_btn_rect = bell_btn_rect;

    // Help dropdown popup (?)
    if *help_menu_open {
        let pos = pos2(
            (help_btn_rect.right() - 220.0).max(8.0),
            help_btn_rect.bottom() + 4.0,
        );
        let area_resp = egui::Area::new(ui.scope_id().with("help_dropdown_popup"))
            .order(egui::Order::Foreground)
            .fixed_pos(pos)
            .show(ui.ctx(), |ui| {
                Frame::new()
                    .fill(tokens.surface)
                    .stroke(Stroke::new(1.0, tokens.line))
                    .corner_radius(CornerRadius::same(8))
                    .inner_margin(Margin::symmetric(4, 6))
                    .show(ui, |ui| {
                        ui.set_width(216.0);
                        let items: &[(&str, &str)] = &[
                            ("Hướng dẫn sử dụng", "manual"),
                            ("Phím tắt (?)", "shortcuts"),
                            ("Có gì mới", "whatsnew"),
                            ("Xem lại giới thiệu", "tour"),
                        ];
                        for (label, id) in items {
                            let btn = egui::Button::new(
                                RichText::new(*label).size(13.5).color(tokens.ink),
                            )
                            .fill(Color32::TRANSPARENT)
                            .stroke(Stroke::NONE)
                            .min_size(vec2(208.0, 30.0));
                            if ui.add(btn).clicked() {
                                match *id {
                                    "manual" => action.open_manual = Some("bat-dau"),
                                    "shortcuts" => action.open_shortcuts = true,
                                    "whatsnew" => action.open_manual = Some("co-gi-moi"),
                                    "tour" => action.start_tour = true,
                                    _ => {}
                                }
                                *help_menu_open = false;
                            }
                        }
                    });
            });

        if ui.input(|i| i.pointer.any_click())
            && !area_resp.response.hovered()
            && !help_btn_rect.contains(ui.input(|i| i.pointer.interact_pos().unwrap_or_default()))
        {
            *help_menu_open = false;
        }
    }

    action
}

fn format_period_title(view: CalendarView, date: NaiveDate) -> String {
    let lunar = solar_to_lunar(date);
    let leap = if lunar.leap { " nhuận" } else { "" };
    match view {
        CalendarView::Year => format!("Năm {}", date.year()),
        CalendarView::Day => format!(
            "{:02}/{:02}/{} · Tháng {}{} âm lịch",
            date.day(),
            date.month(),
            date.year(),
            lunar.month,
            leap
        ),
        _ => format!(
            "Tháng {}, {} · Tháng {}{} âm lịch",
            date.month(),
            date.year(),
            lunar.month,
            leap
        ),
    }
}

pub struct SidebarState<'a> {
    pub mini_month_date: &'a mut NaiveDate,
    pub selected_date: &'a mut NaiveDate,
    pub today: NaiveDate,
    pub lunar_mode: LunarDisplayMode,
    pub people_query: &'a mut String,
    pub directory_people: &'a [User],
    pub directory_departments: &'a [Department],
    pub followed_people: &'a mut Vec<FollowedPerson>,
    pub overlays: &'a [PersonOverlay],
    pub own_user_id: &'a str,
    pub people_changed: &'a mut bool,
    pub people_query_changed: &'a mut bool,
    pub my_calendars_open: &'a mut bool,
    pub other_calendars_open: &'a mut bool,
    pub show_birthdays: &'a mut bool,
    pub calendars: &'a mut [Calendar],
    pub status_hint: &'a mut Option<String>,
}

pub struct SidebarResult {
    pub picked_date: Option<NaiveDate>,
    pub create_clicked: bool,
    pub open_contacts: bool,
    pub create_btn_rect: Rect,
    pub people_box_rect: Rect,
}

impl Default for SidebarResult {
    fn default() -> Self {
        Self {
            picked_date: None,
            create_clicked: false,
            open_contacts: false,
            create_btn_rect: Rect::NOTHING,
            people_box_rect: Rect::NOTHING,
        }
    }
}

pub fn show_sidebar(
    ui: &mut egui::Ui,
    tokens: &ThemeTokens,
    state: SidebarState<'_>,
) -> SidebarResult {
    let mut result = SidebarResult::default();

    Frame::new()
        .fill(tokens.surface)
        .inner_margin(Margin {
            left: 16,
            right: 12,
            top: 4,
            bottom: 12,
        })
        .show(ui, |ui| {
            ui.set_width(228.0);

            // + Tạo placeholder button (48px height, 14px radius)
            let create_rect = ui
                .allocate_exact_size(vec2(126.0, 48.0), egui::Sense::click())
                .0;
            let create_resp = ui.interact(
                create_rect,
                ui.scope_id().with("create_btn"),
                egui::Sense::click(),
            );
            let create_bg = if create_resp.hovered() {
                tokens.field
            } else {
                tokens.surface_elevated
            };
            ui.painter()
                .rect_filled(create_rect, CornerRadius::same(14), create_bg);
            ui.painter().rect_stroke(
                create_rect,
                CornerRadius::same(14),
                Stroke::new(1.0, tokens.line),
                egui::StrokeKind::Inside,
            );
            paint_icon(
                ui.painter(),
                Rect::from_center_size(
                    pos2(create_rect.left() + 24.0, create_rect.center().y),
                    vec2(20.0, 20.0),
                ),
                Icon::Plus,
                tokens.accent,
            );
            ui.painter().text(
                pos2(create_rect.left() + 44.0, create_rect.center().y),
                Align2::LEFT_CENTER,
                "Tạo",
                FontId::proportional(14.5),
                tokens.ink,
            );
            paint_icon(
                ui.painter(),
                Rect::from_center_size(
                    pos2(create_rect.right() - 20.0, create_rect.center().y),
                    vec2(16.0, 16.0),
                ),
                Icon::ChevronDown,
                tokens.muted,
            );
            create_resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "Tạo"));
            result.create_btn_rect = create_rect;
            if create_resp.on_hover_text("Tạo sự kiện nhanh (C)").clicked() {
                result.create_clicked = true;
            }

            ui.add_space(14.0);

            // Mini month header
            ui.horizontal(|ui| {
                ui.add_space(4.0);
                ui.label(
                    RichText::new(format!(
                        "Tháng {}, {}",
                        state.mini_month_date.month(),
                        state.mini_month_date.year()
                    ))
                    .size(13.5)
                    .color(tokens.ink),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if icon_button(
                        ui,
                        26.0,
                        Icon::ChevronRight,
                        tokens.muted,
                        tokens.field,
                        "Tháng sau",
                    )
                    .clicked()
                    {
                        *state.mini_month_date = shift_months(*state.mini_month_date, 1);
                    }
                    if icon_button(
                        ui,
                        26.0,
                        Icon::ChevronLeft,
                        tokens.muted,
                        tokens.field,
                        "Tháng trước",
                    )
                    .clicked()
                    {
                        *state.mini_month_date = shift_months(*state.mini_month_date, -1);
                    }
                });
            });

            // Mini month grid (7 cols, Monday start)
            let mini_w = 224.0;
            let cell_w = mini_w / 7.0;
            let cell_h = 24.0;
            let days = month_grid_days(state.mini_month_date.year(), state.mini_month_date.month());
            let rows = days.len() / 7;
            let (mini_rect, _) = ui.allocate_exact_size(
                vec2(mini_w, cell_h * (rows as f32 + 1.0)),
                egui::Sense::hover(),
            );
            let p = ui.painter_at(mini_rect);

            for (i, wd) in ["T2", "T3", "T4", "T5", "T6", "T7", "CN"]
                .iter()
                .enumerate()
            {
                p.text(
                    pos2(
                        mini_rect.left() + (i as f32 + 0.5) * cell_w,
                        mini_rect.top() + 12.0,
                    ),
                    Align2::CENTER_CENTER,
                    *wd,
                    FontId::proportional(11.0),
                    tokens.muted,
                );
            }

            for (idx, &day) in days.iter().enumerate() {
                let r = idx / 7 + 1;
                let c = idx % 7;
                let center = pos2(
                    mini_rect.left() + (c as f32 + 0.5) * cell_w,
                    mini_rect.top() + (r as f32 + 0.5) * cell_h,
                );
                let is_today = day == state.today;
                let is_selected = day == *state.selected_date && !is_today;
                let in_month = day.month() == state.mini_month_date.month();

                if is_today {
                    p.circle_filled(center, 11.0, tokens.accent);
                } else if is_selected {
                    p.circle_filled(center, 11.0, tokens.accent_soft);
                }

                let color = if is_today {
                    tokens.accent_ink
                } else if is_selected {
                    tokens.accent
                } else if in_month {
                    tokens.ink
                } else {
                    tokens.faint
                };
                p.text(
                    center,
                    Align2::CENTER_CENTER,
                    day.day().to_string(),
                    FontId::proportional(11.0),
                    color,
                );

                // Lunar Option A: dotted underline on mùng 1 & rằm
                if state.lunar_mode != LunarDisplayMode::Hidden {
                    let lunar = solar_to_lunar(day);
                    if lunar.is_mung_1_or_ram() {
                        let y = center.y + 8.5;
                        for dx in [-4.5_f32, -1.5, 1.5, 4.5] {
                            p.circle_filled(pos2(center.x + dx, y), 0.8, tokens.faint);
                        }
                    }
                }

                let day_rect = Rect::from_center_size(center, vec2(cell_w, cell_h));
                let resp = ui
                    .interact(
                        day_rect,
                        ui.scope_id().with(("mini", day)),
                        egui::Sense::click(),
                    )
                    .on_hover_text(solar_to_lunar(day).full_label_with_can_chi());
                if resp.clicked() {
                    *state.selected_date = day;
                    result.picked_date = Some(day);
                }
            }

            ui.add_space(10.0);

            // Tìm người box
            let people_frame = Frame::new()
                .fill(tokens.field)
                .corner_radius(CornerRadius::same(6))
                .inner_margin(Margin::symmetric(10, 6))
                .show(ui, |ui| {
                    ui.set_width(204.0);
                    ui.horizontal(|ui| {
                        let (ir, _) =
                            ui.allocate_exact_size(vec2(18.0, 18.0), egui::Sense::hover());
                        paint_icon(ui.painter(), ir, Icon::People, tokens.muted);
                        let resp = ui.add(
                            egui::TextEdit::singleline(state.people_query)
                                .hint_text("Tìm người")
                                .frame(Frame::NONE)
                                .desired_width(170.0),
                        );
                        resp.widget_info(|| {
                            egui::WidgetInfo::labeled(egui::Role::TextInput, true, "Tìm người")
                        });
                        if resp.changed() {
                            *state.people_query_changed = true;
                        }
                    });
                });
            result.people_box_rect = people_frame.response.rect;

            // Search dropdown for Tìm người
            let pq = state.people_query.trim().to_string();
            if !pq.is_empty() {
                let mut matches: Vec<&User> = state
                    .directory_people
                    .iter()
                    .filter(|u| {
                        u.id != state.own_user_id
                            && !state.followed_people.iter().any(|f| f.id == u.id)
                            && matches_vi(&pq, &[&u.name, &u.email])
                    })
                    .collect();
                matches.sort_by(|a, b| {
                    crate::people::compare_vietnamese_name(&a.name, &b.name)
                        .then_with(|| a.id.cmp(&b.id))
                });
                matches.truncate(6);
                if !matches.is_empty() {
                    ui.add_space(4.0);
                    Frame::new()
                        .fill(tokens.surface)
                        .stroke(Stroke::new(1.0, tokens.line))
                        .corner_radius(CornerRadius::same(6))
                        .inner_margin(Margin::symmetric(6, 4))
                        .show(ui, |ui| {
                            ui.set_width(212.0);
                            for u in matches {
                                let dept = u
                                    .department_id
                                    .as_deref()
                                    .and_then(|did| {
                                        state
                                            .directory_departments
                                            .iter()
                                            .find(|d| d.id == did)
                                            .map(|d| d.name.as_str())
                                    })
                                    .unwrap_or(&u.email);
                                let label = format!("{} · {}", u.name, dept);
                                let btn = egui::Button::new(
                                    RichText::new(label).size(12.0).color(tokens.ink),
                                )
                                .fill(Color32::TRANSPARENT)
                                .stroke(Stroke::NONE)
                                .min_size(vec2(204.0, 32.0));
                                if ui.add(btn).clicked() {
                                    if state.followed_people.len() >= MAX_FOLLOWED_PEOPLE {
                                        *state.status_hint = Some(format!(
                                            "Chỉ có thể xem tối đa {MAX_FOLLOWED_PEOPLE} người cùng lúc."
                                        ));
                                    } else {
                                        let color_index =
                                            next_free_color_index(state.followed_people);
                                        state.followed_people.push(FollowedPerson {
                                            id: u.id.clone(),
                                            name: u.name.clone(),
                                            email: u.email.clone(),
                                            department_id: u.department_id.clone(),
                                            color_index,
                                            shown: true,
                                        });
                                        state.people_query.clear();
                                        *state.people_changed = true;
                                    }
                                }
                            }
                        });
                }
            }

            // Followed people list (up to 5)
            if !state.followed_people.is_empty() {
                ui.add_space(6.0);
                let mut remove_id: Option<String> = None;
                for person in state.followed_people.iter_mut() {
                    let color = person_color(tokens, person.color_index);
                    let access_label = state
                        .overlays
                        .iter()
                        .find(|o| o.person.id == person.id)
                        .map(|o| o.access.label())
                        .unwrap_or("");
                    let (row_rect, _) =
                        ui.allocate_exact_size(vec2(224.0, 26.0), egui::Sense::hover());
                    let cb_rect = Rect::from_min_size(
                        pos2(row_rect.left() + 6.0, row_rect.center().y - 7.0),
                        vec2(14.0, 14.0),
                    );
                    let cb_resp = ui.interact(
                        cb_rect,
                        ui.scope_id().with(("person_cb", &person.id)),
                        egui::Sense::click(),
                    );
                    cb_resp.widget_info(|| {
                        egui::WidgetInfo::labeled(
                            egui::Role::CheckBox,
                            true,
                            format!("Hiện lịch {}", person.name),
                        )
                    });
                    if person.shown {
                        ui.painter()
                            .rect_filled(cb_rect, CornerRadius::same(3), color);
                        paint_icon(
                            ui.painter(),
                            cb_rect.shrink(1.0),
                            Icon::Check,
                            Color32::WHITE,
                        );
                    } else {
                        ui.painter().rect_stroke(
                            cb_rect,
                            CornerRadius::same(3),
                            Stroke::new(2.0, color),
                            egui::StrokeKind::Inside,
                        );
                    }
                    if cb_resp.clicked() {
                        person.shown = !person.shown;
                        *state.people_changed = true;
                    }

                    let rm_rect = Rect::from_min_size(
                        pos2(row_rect.right() - 22.0, row_rect.center().y - 9.0),
                        vec2(18.0, 18.0),
                    );
                    let rm_resp = ui.interact(
                        rm_rect,
                        ui.scope_id().with(("person_rm", &person.id)),
                        egui::Sense::click(),
                    );
                    rm_resp.widget_info(|| {
                        egui::WidgetInfo::labeled(
                            egui::Role::Button,
                            true,
                            format!("Bỏ {}", person.name),
                        )
                    });
                    if rm_resp.hovered() {
                        ui.painter()
                            .rect_filled(rm_rect, CornerRadius::same(4), tokens.field);
                    }
                    paint_icon(
                        ui.painter(),
                        rm_rect.shrink(3.0),
                        Icon::Close,
                        tokens.muted,
                    );
                    if rm_resp.clicked() {
                        remove_id = Some(person.id.clone());
                    }

                    let name_text = if access_label.is_empty() {
                        person.name.clone()
                    } else {
                        format!("{} ({})", person.name, access_label)
                    };
                    ui.painter().text(
                        pos2(cb_rect.right() + 8.0, row_rect.center().y),
                        Align2::LEFT_CENTER,
                        name_text,
                        FontId::proportional(12.5),
                        tokens.ink,
                    );
                }
                if let Some(id) = remove_id {
                    state.followed_people.retain(|p| p.id != id);
                    *state.people_changed = true;
                }
            }

            ui.add_space(10.0);

            // Lịch hẹn section row
            ui.horizontal(|ui| {
                ui.add_space(4.0);
                ui.label(RichText::new("Lịch hẹn").size(13.5).color(tokens.ink));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if icon_button(
                        ui,
                        24.0,
                        Icon::Plus,
                        tokens.muted,
                        tokens.field,
                        "Tạo lịch hẹn (D2+)",
                    )
                    .clicked()
                    {
                        *status_hint_ref(state.status_hint) =
                            Some("Lịch hẹn sẽ khả dụng ở bản D2+.".to_string());
                    }
                });
            });

            ui.add_space(4.0);

            // Lịch của tôi
            show_calendar_group(
                ui,
                tokens,
                "Lịch của tôi",
                state.my_calendars_open,
                state.calendars,
                CalendarGroup::Mine,
            );

            // Sinh nhật overlay toggle + Danh bạ button
            if *state.my_calendars_open {
                let bday_color = tokens.resolve_calendar_color("#db2777");
                ui.horizontal(|ui| {
                    let (row_rect, row_resp) =
                        ui.allocate_exact_size(vec2(154.0, 28.0), egui::Sense::click());
                    if row_resp.hovered() {
                        ui.painter()
                            .rect_filled(row_rect, CornerRadius::same(4), tokens.field);
                    }
                    let cb_rect = Rect::from_min_size(
                        pos2(row_rect.left() + 6.0, row_rect.center().y - 8.0),
                        vec2(16.0, 16.0),
                    );
                    if *state.show_birthdays {
                        ui.painter()
                            .rect_filled(cb_rect, CornerRadius::same(3), bday_color);
                        paint_icon(
                            ui.painter(),
                            cb_rect.shrink(1.0),
                            Icon::Check,
                            Color32::WHITE,
                        );
                    } else {
                        ui.painter().rect_stroke(
                            cb_rect,
                            CornerRadius::same(3),
                            Stroke::new(2.0, tokens.faint),
                            egui::StrokeKind::Inside,
                        );
                    }
                    ui.painter().text(
                        pos2(cb_rect.right() + 10.0, row_rect.center().y),
                        Align2::LEFT_CENTER,
                        "Sinh nhật",
                        FontId::proportional(13.5),
                        tokens.ink,
                    );
                    row_resp.widget_info(|| {
                        egui::WidgetInfo::selected(
                            egui::Role::CheckBox,
                            true,
                            *state.show_birthdays,
                            "Sinh nhật",
                        )
                    });
                    if row_resp.clicked() {
                        *state.show_birthdays = !*state.show_birthdays;
                    }
                    if ui
                        .add(
                            egui::Button::new(
                                RichText::new("Danh bạ").size(11.5).color(tokens.accent),
                            )
                            .fill(tokens.field)
                            .corner_radius(CornerRadius::same(6)),
                        )
                        .on_hover_text("Quản lý danh bạ và sinh nhật (dương lịch / âm lịch)")
                        .clicked()
                    {
                        result.open_contacts = true;
                    }
                });
            }

            ui.add_space(6.0);

            // Lịch khác
            show_calendar_group(
                ui,
                tokens,
                "Lịch khác",
                state.other_calendars_open,
                state.calendars,
                CalendarGroup::Other,
            );
        });

    result
}

fn status_hint_ref(s: &mut Option<String>) -> &mut Option<String> {
    s
}

fn show_calendar_group(
    ui: &mut egui::Ui,
    tokens: &ThemeTokens,
    title: &str,
    is_open: &mut bool,
    calendars: &mut [Calendar],
    group: CalendarGroup,
) {
    let header_resp = ui.horizontal(|ui| {
        ui.add_space(4.0);
        let resp = ui.add(
            egui::Label::new(RichText::new(title).size(13.5).color(tokens.ink))
                .sense(egui::Sense::click()),
        );
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let icon = if *is_open {
                Icon::ChevronUp
            } else {
                Icon::ChevronDown
            };
            let btn = icon_button(ui, 24.0, icon, tokens.muted, tokens.field, title);
            if btn.clicked() {
                *is_open = !*is_open;
            }
        });
        resp
    });
    if header_resp.inner.clicked() {
        *is_open = !*is_open;
    }

    if !*is_open {
        return;
    }

    for cal in calendars.iter_mut().filter(|c| c.group == group) {
        let color = tokens.resolve_calendar_color(&cal.color);
        let (row_rect, row_resp) = ui.allocate_exact_size(vec2(224.0, 28.0), egui::Sense::click());
        if row_resp.hovered() {
            ui.painter()
                .rect_filled(row_rect, CornerRadius::same(4), tokens.field);
        }

        let cb_rect = Rect::from_min_size(
            pos2(row_rect.left() + 6.0, row_rect.center().y - 8.0),
            vec2(16.0, 16.0),
        );
        if cal.visible {
            ui.painter()
                .rect_filled(cb_rect, CornerRadius::same(3), color);
            paint_icon(
                ui.painter(),
                cb_rect.shrink(1.0),
                Icon::Check,
                Color32::WHITE,
            );
        } else {
            ui.painter().rect_stroke(
                cb_rect,
                CornerRadius::same(3),
                Stroke::new(2.0, tokens.faint),
                egui::StrokeKind::Inside,
            );
        }

        ui.painter().text(
            pos2(cb_rect.right() + 10.0, row_rect.center().y),
            Align2::LEFT_CENTER,
            &cal.name,
            FontId::proportional(13.5),
            tokens.ink,
        );

        if row_resp.clicked() {
            cal.visible = !cal.visible;
        }
    }
}

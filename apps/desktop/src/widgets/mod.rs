pub mod accounts;
pub mod brand;
pub mod d3;
pub mod editor;
pub mod help;
pub mod popovers;
pub mod vs;

use crate::data::{Calendar, CalendarGroup};
use crate::fonts::{font_bold, font_medium};
use crate::icons::{Icon, icon_button, paint_icon, paint_vietcalendar_logo};
use crate::local::AccountGroup;
use crate::lunar::{LunarDisplayMode, solar_to_lunar};
use crate::org::{
    OrgPerson, OrgProvider, OrgSearchGroup, OrgSearchStatus, OrgSource, status_explanation,
};
use crate::people::{
    FollowedPerson, MAX_FOLLOWED_PEOPLE, PersonAccess, PersonOverlay, matches_vi,
    next_free_color_index, person_color,
};
use crate::theme::{ThemeMode, ThemeTokens, ds};
use crate::views::{CalendarView, monday_of_week, month_grid_days, shift_months};
use crate::widgets::accounts::MenuTarget;
use crate::widgets::vs::{VsButtonVariant, vs_button, vs_menu_frame};
use chrono::{Datelike, Duration, NaiveDate};
use egui::{
    Align2, Color32, CornerRadius, FontId, Frame, Margin, Rect, RichText, Stroke, pos2, vec2,
};
use std::collections::HashSet;
use vietcal_client::{Department, EventKind as ApiEventKind, User};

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
    /// Device-first workspace: show the storage badge and the File menu, hide the server field.
    pub device_mode: bool,
    pub context_label: Option<&'a str>,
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
        device_mode,
        context_label,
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
        .fill(tokens.card)
        .inner_margin(Margin::symmetric(14, 0))
        .show(ui, |ui| {
            ui.set_height(ds::TOPBAR_HEIGHT);
            ui.horizontal_centered(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;

                if icon_button(
                    ui,
                    ds::TAP_TARGET,
                    Icon::Menu,
                    tokens.muted_fg,
                    tokens.muted_bg,
                    "Ẩn/hiện thanh bên",
                )
                .clicked()
                {
                    action.toggle_sidebar = true;
                }

                // VietCalendar official brand mark (36x36) + title (700, 20px)
                ui.add_space(4.0);
                let (mark_rect, _) = ui.allocate_exact_size(vec2(36.0, 36.0), egui::Sense::hover());
                paint_vietcalendar_logo(ui.painter(), mark_rect);
                ui.add_space(4.0);
                ui.add_sized(
                    vec2(146.0, 36.0),
                    egui::Label::new(
                        RichText::new("VietCalendar")
                            .font(font_bold(20.0))
                            .color(tokens.heading),
                    ),
                );

                // Hôm nay button (r-sm 8px, 40px height)
                let today_btn = egui::Button::new(
                    RichText::new("Hôm nay")
                        .font(font_bold(ds::TEXT_SMALL))
                        .color(tokens.heading),
                )
                .fill(tokens.card)
                .stroke(Stroke::new(1.0, tokens.border))
                .corner_radius(ds::RADIUS_SM)
                .min_size(vec2(88.0, 40.0));
                if ui.add(today_btn).on_hover_text("Về hôm nay (T)").clicked() {
                    action.go_today = true;
                }

                ui.add_space(2.0);
                if icon_button(
                    ui,
                    ds::TAP_TARGET,
                    Icon::ChevronLeft,
                    tokens.muted_fg,
                    tokens.muted_bg,
                    "Kỳ trước",
                )
                .clicked()
                {
                    action.prev_period = true;
                }
                if icon_button(
                    ui,
                    ds::TAP_TARGET,
                    Icon::ChevronRight,
                    tokens.muted_fg,
                    tokens.muted_bg,
                    "Kỳ sau",
                )
                .clicked()
                {
                    action.next_period = true;
                }

                ui.add_space(6.0);
                let mut period_title = format_period_title(current_view, anchor_date, lunar_mode);
                if device_mode {
                    // Keep the right-hand controls clear of the title on narrow windows by
                    // dropping the secondary (lunar) part first.
                    let room = ui.available_width() - 520.0;
                    let full_w = ui
                        .painter()
                        .layout_no_wrap(
                            period_title.clone(),
                            font_bold(ds::TEXT_H3),
                            tokens.heading,
                        )
                        .size()
                        .x;
                    if full_w > room
                        && let Some((first, _)) = period_title.split_once(" · ")
                    {
                        period_title = first.to_string();
                    }
                }
                ui.label(
                    RichText::new(period_title)
                        .font(font_bold(ds::TEXT_H3))
                        .color(tokens.heading),
                );

                // Right-side controls
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 4.0;
                    ui.add_space(2.0);

                    if let Some(label) = context_label {
                        // Storage badge: where the visible calendars are kept.
                        let galley = ui.painter().layout_no_wrap(
                            label.to_string(),
                            font_bold(ds::TEXT_SMALL),
                            tokens.info_fg,
                        );
                        let (pill_rect, pill_resp) = ui.allocate_exact_size(
                            vec2(galley.size().x + 28.0, 32.0),
                            egui::Sense::hover(),
                        );
                        ui.painter()
                            .rect_filled(pill_rect, ds::RADIUS_SM, tokens.info_bg);
                        ui.painter().galley(
                            pos2(
                                pill_rect.left() + 14.0,
                                pill_rect.center().y - galley.size().y / 2.0,
                            ),
                            galley,
                            tokens.info_fg,
                        );
                        if let Some(name) = user_name {
                            pill_resp.on_hover_text(name);
                        }
                    } else {
                        // Avatar (V-Launcher style: rounded 10px, vs-info-bg / vs-info-fg)
                        let (av_rect, av_resp) =
                            ui.allocate_exact_size(vec2(36.0, 36.0), egui::Sense::hover());
                        ui.painter()
                            .rect_filled(av_rect, CornerRadius::same(10), tokens.info_bg);
                        ui.painter().text(
                            av_rect.center(),
                            Align2::CENTER_CENTER,
                            user_initials,
                            font_bold(13.0),
                            tokens.info_fg,
                        );
                        if let Some(name) = user_name {
                            av_resp.on_hover_text(name);
                        }
                    }

                    ui.add_space(6.0);

                    // View switcher chip/button (40px height, r-sm 8px)
                    let view_label = current_view.label();
                    let pill_w = match current_view {
                        CalendarView::Agenda => 122.0,
                        _ => 98.0,
                    };
                    let (view_rect, view_resp) =
                        ui.allocate_exact_size(vec2(pill_w, 40.0), egui::Sense::click());
                    let pill_bg = if view_resp.hovered() {
                        tokens.muted_bg
                    } else {
                        tokens.card
                    };
                    let pill_stroke = if view_resp.hovered() || *view_menu_open {
                        tokens.primary
                    } else {
                        tokens.border
                    };
                    ui.painter().rect_filled(view_rect, ds::RADIUS_SM, pill_bg);
                    ui.painter().rect_stroke(
                        view_rect,
                        ds::RADIUS_SM,
                        Stroke::new(1.0, pill_stroke),
                        egui::StrokeKind::Inside,
                    );
                    ui.painter().text(
                        pos2(view_rect.left() + 14.0, view_rect.center().y),
                        Align2::LEFT_CENTER,
                        view_label,
                        font_bold(ds::TEXT_SMALL),
                        tokens.heading,
                    );
                    paint_icon(
                        ui.painter(),
                        Rect::from_center_size(
                            pos2(view_rect.right() - 16.0, view_rect.center().y),
                            vec2(16.0, 16.0),
                        ),
                        Icon::ChevronDown,
                        tokens.muted_fg,
                    );
                    view_resp.widget_info(|| {
                        egui::WidgetInfo::labeled(egui::Role::Button, true, view_label)
                    });
                    let view_resp = view_resp.on_hover_text("Chuyển chế độ xem");
                    view_btn_rect = view_resp.rect;
                    if view_resp.clicked() {
                        *view_menu_open = !*view_menu_open;
                        *settings_menu_open = false;
                        *help_menu_open = false;
                    }

                    // Settings button (44x44 tap target)
                    let settings_resp = icon_button(
                        ui,
                        ds::TAP_TARGET,
                        Icon::Settings,
                        tokens.muted_fg,
                        tokens.muted_bg,
                        "Cài đặt",
                    );
                    settings_btn_rect = settings_resp.rect;
                    if settings_resp.clicked() {
                        *settings_menu_open = !*settings_menu_open;
                        *view_menu_open = false;
                        *help_menu_open = false;
                    }

                    // Help button (? menu, 44x44 tap target)
                    let help_resp = icon_button(
                        ui,
                        ds::TAP_TARGET,
                        Icon::Help,
                        tokens.muted_fg,
                        tokens.muted_bg,
                        "Trợ giúp (?)",
                    );
                    help_btn_rect = help_resp.rect;
                    if help_resp.clicked() {
                        *help_menu_open = !*help_menu_open;
                        *view_menu_open = false;
                        *settings_menu_open = false;
                    }

                    // Bell button with unread red dot (`vs-danger`)
                    let bell_resp = icon_button(
                        ui,
                        ds::TAP_TARGET,
                        Icon::Bell,
                        tokens.muted_fg,
                        tokens.muted_bg,
                        "Thông báo & Lời mời",
                    );
                    if bell_unread_count > 0 {
                        ui.painter().circle_filled(
                            pos2(bell_resp.rect.right() - 10.0, bell_resp.rect.top() + 10.0),
                            4.5,
                            tokens.danger,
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

                    // Search button
                    if icon_button(
                        ui,
                        ds::TAP_TARGET,
                        Icon::Search,
                        tokens.muted_fg,
                        tokens.muted_bg,
                        "Tìm sự kiện (/)",
                    )
                    .clicked()
                    {
                        *status_hint =
                            Some("Tính năng tìm sự kiện đang được hoàn thiện.".to_string());
                    }

                    // Moon toggle for lunar labels (ON = every day, OFF = hidden) + L shortcut
                    let moon_active = lunar_mode.is_shown();
                    let moon_color = if moon_active {
                        tokens.active_nav_fg()
                    } else {
                        tokens.muted_fg
                    };
                    let moon_hover = if moon_active {
                        tokens.info_bg
                    } else {
                        tokens.muted_bg
                    };
                    let moon_resp = icon_button(
                        ui,
                        ds::TAP_TARGET,
                        Icon::Moon,
                        moon_color,
                        moon_hover,
                        "Bật/tắt lịch âm (L)",
                    );
                    if moon_active {
                        let active_rect = moon_resp.rect.shrink(3.0);
                        ui.painter().rect_filled(
                            active_rect,
                            ds::RADIUS_SM,
                            tokens.info_bg.gamma_multiply(0.55),
                        );
                        paint_icon(
                            ui.painter(),
                            Rect::from_center_size(moon_resp.rect.center(), vec2(20.0, 20.0)),
                            Icon::Moon,
                            moon_color,
                        );
                        ui.painter().rect_stroke(
                            active_rect,
                            ds::RADIUS_SM,
                            Stroke::new(1.5, tokens.active_nav_indicator()),
                            egui::StrokeKind::Inside,
                        );
                    }
                    if moon_resp.clicked() {
                        action.toggle_lunar = true;
                    }
                });
            });
        });

    // Topbar bottom 1px border (`vs-border`)
    let topbar_rect = ui.min_rect();
    ui.painter().line_segment(
        [topbar_rect.left_bottom(), topbar_rect.right_bottom()],
        Stroke::new(1.0, tokens.border),
    );

    // View dropdown popup
    if *view_menu_open {
        let pos = pos2(view_btn_rect.left(), view_btn_rect.bottom() + 4.0);
        let area_resp = egui::Area::new(ui.scope_id().with("view_dropdown_popup"))
            .order(egui::Order::Foreground)
            .fixed_pos(pos)
            .show(ui.ctx(), |ui| {
                vs_menu_frame(tokens).show(ui, |ui| {
                    ui.set_width(196.0);
                    for view in CalendarView::ALL {
                        let selected = view == current_view;
                        let row = ui.horizontal(|ui| {
                            let btn = egui::Button::new(
                                RichText::new(view.label())
                                    .font(if selected {
                                        font_bold(ds::TEXT_SMALL)
                                    } else {
                                        font_medium(ds::TEXT_SMALL)
                                    })
                                    .color(if selected {
                                        tokens.active_nav_fg()
                                    } else {
                                        tokens.fg
                                    }),
                            )
                            .fill(if selected {
                                tokens.muted_bg
                            } else {
                                Color32::TRANSPARENT
                            })
                            .stroke(Stroke::NONE)
                            .corner_radius(ds::RADIUS_SM)
                            .min_size(vec2(148.0, 36.0));
                            let r = ui.add(btn);
                            if selected {
                                let bar = Rect::from_min_max(
                                    r.rect.left_top(),
                                    pos2(r.rect.left() + 3.0, r.rect.bottom()),
                                );
                                ui.painter().rect_filled(
                                    bar,
                                    CornerRadius::same(2),
                                    tokens.active_nav_indicator(),
                                );
                            }
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    ui.add_space(8.0);
                                    ui.label(
                                        RichText::new(view.shortcut_hint())
                                            .size(12.0)
                                            .color(tokens.muted_fg),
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
                vs_menu_frame(tokens)
                    .inner_margin(Margin::same(14))
                    .show(ui, |ui| {
                        ui.set_width(236.0);
                        ui.label(
                            RichText::new("Giao diện")
                                .font(font_bold(12.5))
                                .color(tokens.muted_fg),
                        );
                        ui.add_space(4.0);
                        let next_theme = tokens.mode.toggle();
                        let theme_label = match tokens.mode {
                            ThemeMode::Light => "Chuyển sang chế độ Tối",
                            ThemeMode::Dark => "Chuyển sang chế độ Sáng",
                        };
                        let theme_btn = egui::Button::new(
                            RichText::new(theme_label)
                                .font(font_medium(13.5))
                                .color(tokens.heading),
                        )
                        .fill(tokens.muted_bg)
                        .stroke(Stroke::new(1.0, tokens.border))
                        .corner_radius(ds::RADIUS_SM)
                        .min_size(vec2(228.0, 36.0));
                        if ui
                            .add(theme_btn)
                            .on_hover_text(format!("Chủ đề: {}", next_theme.label()))
                            .clicked()
                        {
                            action.toggle_theme = true;
                            *settings_menu_open = false;
                        }

                        ui.add_space(12.0);
                        ui.label(
                            RichText::new("Lịch âm")
                                .font(font_bold(12.5))
                                .color(tokens.muted_fg),
                        );
                        ui.add_space(4.0);
                        let mut lunar_on = lunar_mode.is_shown();
                        if ui
                            .checkbox(&mut lunar_on, "Hiển thị ngày âm lịch (mọi ngày)")
                            .changed()
                        {
                            action.set_lunar_mode = Some(if lunar_on {
                                LunarDisplayMode::EveryDay
                            } else {
                                LunarDisplayMode::Hidden
                            });
                        }

                        ui.add_space(12.0);
                        ui.label(
                            RichText::new("Thông báo & Dữ liệu")
                                .font(font_bold(12.5))
                                .color(tokens.muted_fg),
                        );
                        ui.add_space(4.0);
                        ui.checkbox(desktop_notifications_enabled, "Thông báo máy tính");
                        ui.add_space(4.0);
                        ui.horizontal(|ui| {
                            if ui
                                .add(
                                    egui::Button::new(
                                        RichText::new("Thử thông báo")
                                            .font(font_medium(12.5))
                                            .color(tokens.heading),
                                    )
                                    .fill(tokens.muted_bg)
                                    .stroke(Stroke::new(1.0, tokens.border))
                                    .corner_radius(ds::RADIUS_SM)
                                    .min_size(vec2(0.0, 34.0)),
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
                                            .font(font_medium(12.5))
                                            .color(tokens.heading),
                                    )
                                    .fill(tokens.muted_bg)
                                    .stroke(Stroke::new(1.0, tokens.border))
                                    .corner_radius(ds::RADIUS_SM)
                                    .min_size(vec2(0.0, 34.0)),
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
                            if !device_mode
                                && ui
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

                        ui.add_space(12.0);
                        if !device_mode {
                            ui.label(
                                RichText::new("Máy chủ")
                                    .font(font_bold(12.5))
                                    .color(tokens.muted_fg),
                            );
                            ui.add_space(4.0);
                            ui.add(
                                egui::TextEdit::singleline(server_url)
                                    .desired_width(228.0)
                                    .hint_text("http://127.0.0.1:3000"),
                            );
                            ui.add_space(8.0);
                        }
                        ui.horizontal(|ui| {
                            let refresh_btn = egui::Button::new(
                                RichText::new("Tải lại")
                                    .font(font_medium(12.5))
                                    .color(tokens.heading),
                            )
                            .fill(tokens.muted_bg)
                            .stroke(Stroke::new(1.0, tokens.border))
                            .corner_radius(ds::RADIUS_SM)
                            .min_size(vec2(0.0, 34.0));
                            if ui.add(refresh_btn).clicked() {
                                action.refresh = true;
                                *settings_menu_open = false;
                            }
                            if is_authenticated {
                                let out_btn = egui::Button::new(
                                    RichText::new("Đăng xuất")
                                        .font(font_bold(12.5))
                                        .color(tokens.danger_fg),
                                )
                                .fill(tokens.card)
                                .stroke(Stroke::new(1.0, tokens.danger))
                                .corner_radius(ds::RADIUS_SM)
                                .min_size(vec2(0.0, 34.0));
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
                vs_menu_frame(tokens).show(ui, |ui| {
                    ui.set_width(220.0);
                    let items: &[(&str, &str)] = &[
                        ("Hướng dẫn sử dụng", "manual"),
                        ("Phím tắt (?)", "shortcuts"),
                        ("Có gì mới", "whatsnew"),
                        ("Xem lại giới thiệu", "tour"),
                    ];
                    for (label, id) in items {
                        let btn = egui::Button::new(
                            RichText::new(*label)
                                .font(font_medium(ds::TEXT_SMALL))
                                .color(tokens.fg),
                        )
                        .fill(Color32::TRANSPARENT)
                        .stroke(Stroke::NONE)
                        .corner_radius(ds::RADIUS_SM)
                        .min_size(vec2(212.0, 36.0));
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

fn format_period_title(
    view: CalendarView,
    date: NaiveDate,
    lunar_mode: LunarDisplayMode,
) -> String {
    let lunar = solar_to_lunar(date);
    let leap = if lunar.leap { " nhuận" } else { "" };
    match view {
        CalendarView::Year => format!("Năm {}", date.year()),
        CalendarView::Day => {
            if lunar_mode.is_shown() {
                format!(
                    "{:02}/{:02}/{} · Tháng {}{} âm lịch",
                    date.day(),
                    date.month(),
                    date.year(),
                    lunar.month,
                    leap
                )
            } else {
                format!("{:02}/{:02}/{}", date.day(), date.month(), date.year())
            }
        }
        _ => {
            if lunar_mode.is_shown() {
                format!(
                    "Tháng {}, {} · Tháng {}{} âm lịch",
                    date.month(),
                    date.year(),
                    lunar.month,
                    leap
                )
            } else {
                format!("Tháng {}, {}", date.month(), date.year())
            }
        }
    }
}

pub struct SidebarState<'a> {
    pub mini_month_date: &'a mut NaiveDate,
    pub selected_date: &'a mut NaiveDate,
    pub current_view: CalendarView,
    pub today: NaiveDate,
    pub lunar_mode: LunarDisplayMode,
    pub people_query: &'a mut String,
    pub org_search_groups: &'a [OrgSearchGroup],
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
    pub create_menu_open: &'a mut bool,
    /// Device-first workspace: calendars grouped by account (empty for legacy server-only mode).
    pub account_groups: &'a [AccountGroup],
    pub collapsed_groups: &'a mut HashSet<String>,
    /// Name of the signed-in F-Eco user, if any.
    pub session_name: Option<&'a str>,
}

pub struct SidebarResult {
    pub picked_date: Option<NaiveDate>,
    pub create_kind: Option<ApiEventKind>,
    pub create_appointment: bool,
    pub open_contacts: bool,
    pub create_btn_rect: Rect,
    pub people_box_rect: Rect,
    /// Anchor under the + of Lịch của tôi when it was clicked.
    pub add_anchor: Option<egui::Pos2>,
    /// A … menu was requested.
    pub menu: Option<(MenuTarget, egui::Pos2)>,
    pub add_person: Option<(OrgSource, OrgPerson)>,
    pub meet_with_person: Option<(OrgSource, OrgPerson)>,
    pub request_org_consent: Option<OrgSource>,
    pub retry_org_search: bool,
    pub open_feco: bool,
}

impl Default for SidebarResult {
    fn default() -> Self {
        Self {
            picked_date: None,
            create_kind: None,
            create_appointment: false,
            open_contacts: false,
            create_btn_rect: Rect::NOTHING,
            people_box_rect: Rect::NOTHING,
            add_anchor: None,
            menu: None,
            add_person: None,
            meet_with_person: None,
            request_org_consent: None,
            retry_org_search: false,
            open_feco: false,
        }
    }
}

pub fn show_sidebar(
    ui: &mut egui::Ui,
    tokens: &ThemeTokens,
    mut state: SidebarState<'_>,
) -> SidebarResult {
    let mut result = SidebarResult::default();

    egui::ScrollArea::vertical()
        .auto_shrink([false, false])
        .show(ui, |ui| {
            show_sidebar_contents(ui, tokens, &mut state, &mut result);
        });
    result
}

fn show_sidebar_contents(
    ui: &mut egui::Ui,
    tokens: &ThemeTokens,
    state: &mut SidebarState<'_>,
    result: &mut SidebarResult,
) {
    Frame::new()
        .fill(tokens.card)
        .inner_margin(Margin {
            left: 16,
            right: 16,
            top: 14,
            bottom: 14,
        })
        .show(ui, |ui| {
            ui.set_width(228.0);

            // Primary split CTA button: "+ Tạo sự kiện | ▾" (48px height, r-sm 8px, vs-cta / vs-on-cta)
            // Allocate space once and bind two non-overlapping interactive regions so widgets never overlap.
            let (_, create_rect) = ui.allocate_space(vec2(228.0, ds::CONTROL_HEIGHT));
            let arrow_w = ds::TAP_TARGET;
            let main_rect = Rect::from_min_max(
                create_rect.min,
                pos2(create_rect.right() - arrow_w, create_rect.bottom()),
            );
            let arrow_rect = Rect::from_min_max(
                pos2(create_rect.right() - arrow_w, create_rect.top()),
                create_rect.max,
            );
            let main_resp = ui.interact(
                main_rect,
                ui.scope_id().with("create_btn"),
                egui::Sense::click(),
            );
            let arrow_resp = ui.interact(
                arrow_rect,
                ui.scope_id().with("create_menu_btn"),
                egui::Sense::click(),
            );

            ui.painter()
                .rect_filled(create_rect, ds::RADIUS_SM, tokens.cta);
            if main_resp.hovered() {
                ui.painter().rect_filled(
                    main_rect,
                    CornerRadius {
                        nw: ds::R_SM,
                        sw: ds::R_SM,
                        ne: 0,
                        se: 0,
                    },
                    tokens.cta_hover,
                );
            }
            if arrow_resp.hovered() || *state.create_menu_open {
                ui.painter().rect_filled(
                    arrow_rect,
                    CornerRadius {
                        nw: 0,
                        sw: 0,
                        ne: ds::R_SM,
                        se: ds::R_SM,
                    },
                    tokens.cta_hover,
                );
            }
            // Subtle 1px divider between primary CTA and dropdown arrow
            ui.painter().line_segment(
                [
                    pos2(arrow_rect.left(), create_rect.top() + 8.0),
                    pos2(arrow_rect.left(), create_rect.bottom() - 8.0),
                ],
                Stroke::new(1.0, tokens.on_cta.gamma_multiply(0.28)),
            );
            if main_resp.has_focus() || arrow_resp.has_focus() {
                ui.painter().rect_stroke(
                    create_rect.expand(2.0),
                    ds::RADIUS_SM,
                    Stroke::new(2.5, tokens.ring),
                    egui::StrokeKind::Outside,
                );
            }
            paint_icon(
                ui.painter(),
                Rect::from_center_size(
                    pos2(main_rect.left() + 26.0, main_rect.center().y),
                    vec2(18.0, 18.0),
                ),
                Icon::Plus,
                tokens.on_cta,
            );
            ui.painter().text(
                pos2(main_rect.left() + 44.0, main_rect.center().y),
                Align2::LEFT_CENTER,
                "Tạo sự kiện",
                font_bold(ds::TEXT_LABEL),
                tokens.on_cta,
            );
            paint_icon(
                ui.painter(),
                Rect::from_center_size(arrow_rect.center(), vec2(16.0, 16.0)),
                Icon::ChevronDown,
                tokens.on_cta,
            );

            main_resp.widget_info(|| {
                egui::WidgetInfo::labeled(egui::Role::Button, true, "Tạo sự kiện")
            });
            arrow_resp.widget_info(|| {
                egui::WidgetInfo::labeled(egui::Role::Button, true, "Chọn loại cần tạo")
            });
            result.create_btn_rect = create_rect;
            if main_resp.on_hover_text("Tạo sự kiện nhanh (C)").clicked() {
                *state.create_menu_open = false;
                result.create_kind = Some(ApiEventKind::Event);
            }
            let arrow_hovered = arrow_resp.hovered();
            if arrow_resp
                .on_hover_text(
                    "Chọn loại mục cần tạo (Sự kiện, Giờ tập trung, Vắng mặt, Lịch hẹn)",
                )
                .clicked()
            {
                *state.create_menu_open = !*state.create_menu_open;
            }

            if *state.create_menu_open {
                let menu_pos = pos2(create_rect.left(), create_rect.bottom() + 4.0);
                let menu_area = egui::Area::new(ui.scope_id().with("create_menu_popup"))
                    .order(egui::Order::Foreground)
                    .fixed_pos(menu_pos)
                    .show(ui.ctx(), |ui| {
                        vs_menu_frame(tokens).show(ui, |ui| {
                            ui.set_width(228.0);
                            let items: [(Icon, &str, &str, Option<ApiEventKind>); 4] = [
                                (
                                    Icon::Plus,
                                    "Sự kiện",
                                    "Cuộc họp, công việc có thời gian",
                                    Some(ApiEventKind::Event),
                                ),
                                (
                                    Icon::Clock,
                                    "Giờ tập trung",
                                    "Chặn lịch để làm việc sâu",
                                    Some(ApiEventKind::Focus),
                                ),
                                (
                                    Icon::Moon,
                                    "Vắng mặt",
                                    "Nghỉ phép hoặc đi công tác",
                                    Some(ApiEventKind::OutOfOffice),
                                ),
                                (
                                    Icon::People,
                                    "Lịch hẹn",
                                    "Trang đặt lịch cho người khác",
                                    None,
                                ),
                            ];
                            for (idx, (icon, title, subtitle, kind)) in items.iter().enumerate() {
                                let (row_rect, row_resp) = ui.allocate_exact_size(
                                    vec2(228.0, 48.0),
                                    egui::Sense::click(),
                                );
                                if row_resp.hovered() {
                                    ui.painter().rect_filled(
                                        row_rect,
                                        ds::RADIUS_SM,
                                        tokens.muted_bg,
                                    );
                                }
                                paint_icon(
                                    ui.painter(),
                                    Rect::from_center_size(
                                        pos2(row_rect.left() + 18.0, row_rect.center().y),
                                        vec2(18.0, 18.0),
                                    ),
                                    *icon,
                                    tokens.primary_strong,
                                );
                                ui.painter().text(
                                    pos2(row_rect.left() + 36.0, row_rect.top() + 16.0),
                                    Align2::LEFT_CENTER,
                                    title,
                                    font_bold(ds::TEXT_SMALL),
                                    tokens.heading,
                                );
                                ui.painter().text(
                                    pos2(row_rect.left() + 36.0, row_rect.top() + 34.0),
                                    Align2::LEFT_CENTER,
                                    subtitle,
                                    font_medium(11.5),
                                    tokens.muted_fg,
                                );
                                row_resp.widget_info(|| {
                                    egui::WidgetInfo::labeled(egui::Role::Button, true, *title)
                                });
                                if row_resp.clicked() {
                                    *state.create_menu_open = false;
                                    match kind {
                                        Some(k) => result.create_kind = Some(*k),
                                        None => result.create_appointment = true,
                                    }
                                }
                                if idx == 2 {
                                    ui.add_space(4.0);
                                    let (sep, _) = ui.allocate_exact_size(
                                        vec2(228.0, 1.0),
                                        egui::Sense::hover(),
                                    );
                                    ui.painter().line_segment(
                                        [sep.left_center(), sep.right_center()],
                                        Stroke::new(1.0, tokens.border),
                                    );
                                    ui.add_space(4.0);
                                }
                            }
                        });
                    });
                let click_outside = ui.ctx().input(|i| i.pointer.any_click())
                    && !menu_area.response.hovered()
                    && !arrow_hovered;
                let esc = ui.ctx().input(|i| i.key_pressed(egui::Key::Escape));
                if click_outside || esc {
                    *state.create_menu_open = false;
                }
            }

            ui.add_space(12.0);

            // Compact mini month calendar between "Tạo sự kiện" and "Lịch của tôi"
            show_mini_calendar(ui, tokens, state, result);

            ui.add_space(10.0);
            let (sep, _) = ui.allocate_exact_size(vec2(ROW_W, 1.0), egui::Sense::hover());
            ui.painter().line_segment(
                [sep.left_center(), sep.right_center()],
                Stroke::new(1.0, tokens.border),
            );
            ui.add_space(10.0);

            if !state.account_groups.is_empty() {
                show_grouped_body(ui, tokens, state, result);
                return;
            }

            let server_features = true;
            if server_features {
            // Tìm người box (VietSoft TextField: vs-bg fill, 1px vs-border, r-sm 8px)
            let people_frame = Frame::new()
                .fill(tokens.bg)
                .stroke(Stroke::new(1.0, tokens.border))
                .corner_radius(ds::RADIUS_SM)
                .inner_margin(Margin::symmetric(10, 8))
                .show(ui, |ui| {
                    ui.set_width(206.0);
                    ui.horizontal(|ui| {
                        let (ir, _) =
                            ui.allocate_exact_size(vec2(18.0, 18.0), egui::Sense::hover());
                        paint_icon(ui.painter(), ir, Icon::People, tokens.muted_fg);
                        let resp = ui.add(
                            egui::TextEdit::singleline(state.people_query)
                                .hint_text("Tìm người")
                                .frame(Frame::NONE)
                                .desired_width(172.0),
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
                ui.label(
                    RichText::new("Lịch hẹn")
                        .font(font_bold(13.5))
                        .color(tokens.heading),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if icon_button(
                        ui,
                        28.0,
                        Icon::Plus,
                        tokens.muted_fg,
                        tokens.muted_bg,
                        "Tạo lịch hẹn",
                    )
                    .clicked()
                    {
                        *status_hint_ref(state.status_hint) =
                            Some("Tính năng lịch hẹn đang được hoàn thiện.".to_string());
                    }
                });
            });

            ui.add_space(4.0);

            }

            {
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
            }

        });
}

fn status_hint_ref(s: &mut Option<String>) -> &mut Option<String> {
    s
}

const ROW_W: f32 = 224.0;

/// Compact VietSoft mini month calendar shown in the left sidebar between
/// "Tạo sự kiện" and "Lịch của tôi".
fn show_mini_calendar(
    ui: &mut egui::Ui,
    tokens: &ThemeTokens,
    state: &mut SidebarState<'_>,
    result: &mut SidebarResult,
) {
    // Month title with ‹ › navigation
    ui.horizontal(|ui| {
        ui.add_space(4.0);
        ui.label(
            RichText::new(format!(
                "Tháng {}, {}",
                state.mini_month_date.month(),
                state.mini_month_date.year()
            ))
            .font(font_bold(13.5))
            .color(tokens.heading),
        );
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = 2.0;
            if icon_button(
                ui,
                26.0,
                Icon::ChevronRight,
                tokens.muted_fg,
                tokens.muted_bg,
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
                tokens.muted_fg,
                tokens.muted_bg,
                "Tháng trước",
            )
            .clicked()
            {
                *state.mini_month_date = shift_months(*state.mini_month_date, -1);
            }
        });
    });

    ui.add_space(4.0);

    let show_lunar = state.lunar_mode.is_shown();
    let mini_w = ROW_W;
    let cell_w = mini_w / 7.0;
    let header_h = 20.0;
    let cell_h = if show_lunar { 30.0 } else { 26.0 };
    let days = month_grid_days(state.mini_month_date.year(), state.mini_month_date.month());
    let rows = days.len() / 7;
    let (mini_rect, _) = ui.allocate_exact_size(
        vec2(mini_w, header_h + cell_h * rows as f32),
        egui::Sense::hover(),
    );

    // Precompute the currently viewed range to highlight
    let viewed_range: (NaiveDate, NaiveDate) = match state.current_view {
        CalendarView::Week => {
            let start = monday_of_week(*state.selected_date);
            (start, start + Duration::days(6))
        }
        CalendarView::Day | CalendarView::Month | CalendarView::Agenda | CalendarView::Year => {
            (*state.selected_date, *state.selected_date)
        }
    };
    let is_range_band = state.current_view == CalendarView::Week;

    // Register interactive day rects first so hover state is available for painting
    let mut responses = Vec::with_capacity(days.len());
    for (idx, &day) in days.iter().enumerate() {
        let r = idx / 7;
        let c = idx % 7;
        let cell_rect = Rect::from_min_size(
            pos2(
                mini_rect.left() + c as f32 * cell_w,
                mini_rect.top() + header_h + r as f32 * cell_h,
            ),
            vec2(cell_w, cell_h),
        );
        let resp = ui.interact(
            cell_rect,
            ui.scope_id().with(("mini", day)),
            egui::Sense::click(),
        );
        resp.widget_info(|| {
            egui::WidgetInfo::labeled(
                egui::Role::Button,
                true,
                format!("Ngày {:02}/{:02}/{}", day.day(), day.month(), day.year()),
            )
        });
        responses.push((day, cell_rect, resp));
    }

    let p = ui.painter_at(mini_rect);

    // Weekday header row (T2..CN)
    for (i, wd) in ["T2", "T3", "T4", "T5", "T6", "T7", "CN"]
        .iter()
        .enumerate()
    {
        p.text(
            pos2(
                mini_rect.left() + (i as f32 + 0.5) * cell_w,
                mini_rect.top() + header_h * 0.5,
            ),
            Align2::CENTER_CENTER,
            *wd,
            font_medium(10.5),
            tokens.muted_fg,
        );
    }

    // Paint week range band first (underneath individual day pills)
    if is_range_band {
        for r in 0..rows {
            let row_start = days[r * 7];
            let row_end = days[r * 7 + 6];
            if row_end >= viewed_range.0 && row_start <= viewed_range.1 {
                let first_col = (0..7)
                    .find(|&c| {
                        let d = days[r * 7 + c];
                        d >= viewed_range.0 && d <= viewed_range.1
                    })
                    .unwrap_or(0);
                let last_col = (0..7)
                    .rev()
                    .find(|&c| {
                        let d = days[r * 7 + c];
                        d >= viewed_range.0 && d <= viewed_range.1
                    })
                    .unwrap_or(6);
                let band_rect = Rect::from_min_max(
                    pos2(
                        mini_rect.left() + first_col as f32 * cell_w + 1.0,
                        mini_rect.top() + header_h + r as f32 * cell_h + 1.5,
                    ),
                    pos2(
                        mini_rect.left() + (last_col + 1) as f32 * cell_w - 1.0,
                        mini_rect.top() + header_h + (r + 1) as f32 * cell_h - 1.5,
                    ),
                );
                p.rect_filled(band_rect, CornerRadius::same(7), tokens.accent_soft);
            }
        }
    }

    // Paint each day cell
    for (day, cell_rect, resp) in responses {
        let center = cell_rect.center();
        let is_today = day == state.today;
        let is_selected = day == *state.selected_date;
        let in_viewed = day >= viewed_range.0 && day <= viewed_range.1;
        let in_month = day.month() == state.mini_month_date.month()
            && day.year() == state.mini_month_date.year();

        let pill_rect = cell_rect.shrink2(vec2(1.5, 1.5));
        if is_today {
            p.rect_filled(pill_rect, CornerRadius::same(7), tokens.accent);
        } else if is_selected && !is_range_band {
            p.rect_filled(pill_rect, CornerRadius::same(7), tokens.accent_soft);
            p.rect_stroke(
                pill_rect,
                CornerRadius::same(7),
                Stroke::new(1.0, tokens.primary.gamma_multiply(0.55)),
                egui::StrokeKind::Inside,
            );
        } else if resp.hovered() {
            p.rect_filled(pill_rect, CornerRadius::same(7), tokens.muted_bg);
        }

        let solar_color = if is_today {
            tokens.accent_ink
        } else if is_selected || (is_range_band && in_viewed && in_month) {
            tokens.info_fg
        } else if in_month {
            tokens.ink
        } else {
            tokens.muted_fg.gamma_multiply(0.5)
        };
        let solar_font = if is_today || is_selected {
            font_bold(11.5)
        } else {
            font_medium(11.0)
        };

        let lunar = solar_to_lunar(day);
        if show_lunar {
            p.text(
                pos2(center.x, center.y - 5.0),
                Align2::CENTER_CENTER,
                day.day().to_string(),
                solar_font,
                solar_color,
            );
            let emphasized = lunar.is_mung_1_or_ram();
            let lun_color = if is_today {
                tokens.accent_ink.gamma_multiply(0.88)
            } else if emphasized {
                if in_month {
                    tokens.accent
                } else {
                    tokens.accent.gamma_multiply(0.55)
                }
            } else if in_month {
                tokens.muted_fg
            } else {
                tokens.muted_fg.gamma_multiply(0.45)
            };
            let lun_font = if emphasized {
                font_bold(8.5)
            } else {
                FontId::proportional(8.5)
            };
            p.text(
                pos2(center.x, center.y + 8.0),
                Align2::CENTER_CENTER,
                lunar.mini_label(),
                lun_font,
                lun_color,
            );
        } else {
            p.text(
                center,
                Align2::CENTER_CENTER,
                day.day().to_string(),
                solar_font,
                solar_color,
            );
        }

        let resp = if show_lunar {
            resp.on_hover_text(lunar.full_label_with_can_chi())
        } else {
            resp
        };
        if resp.clicked() {
            *state.selected_date = day;
            result.picked_date = Some(day);
        }
    }
}

/// Section title ("Lịch của tôi", "Lịch người khác").
fn section_title(ui: &mut egui::Ui, tokens: &ThemeTokens, title: &str) {
    ui.horizontal(|ui| {
        ui.add_space(4.0);
        ui.label(
            RichText::new(title)
                .font(font_bold(13.5))
                .color(tokens.heading),
        );
    });
}

/// Full-width secondary "+ …" button under a sidebar section; returns its rect when clicked.
fn section_add_button(ui: &mut egui::Ui, tokens: &ThemeTokens, label: &str) -> Option<Rect> {
    ui.add_space(4.0);
    let resp = vs_button(ui, tokens, label, VsButtonVariant::Secondary, ROW_W, true);
    resp.clicked().then_some(resp.rect)
}

/// One checkbox row: colour box, name, optional lock, and a keyboard-accessible … button.
fn grouped_calendar_row(
    ui: &mut egui::Ui,
    tokens: &ThemeTokens,
    cal: &mut Calendar,
    indent: f32,
    locked: bool,
    menu: &mut Option<(MenuTarget, egui::Pos2)>,
) {
    let color = tokens.resolve_calendar_color(&cal.color);
    let (_, row_rect) = ui.allocate_space(vec2(ROW_W, 30.0));
    let more_rect = Rect::from_center_size(
        pos2(row_rect.right() - 14.0, row_rect.center().y),
        vec2(24.0, 24.0),
    );
    let main_rect = Rect::from_min_max(
        row_rect.min,
        pos2(more_rect.left() - 2.0, row_rect.bottom()),
    );
    let row_resp = ui.interact(
        main_rect,
        ui.scope_id().with(("cal_row", &cal.id)),
        egui::Sense::click(),
    );
    let more_resp = ui.interact(
        more_rect,
        ui.scope_id().with(("cal_more", &cal.id)),
        egui::Sense::click(),
    );
    let row_hovered = row_resp.hovered() || more_resp.hovered() || more_resp.has_focus();
    if row_hovered {
        ui.painter()
            .rect_filled(row_rect, CornerRadius::same(6), tokens.muted_bg);
    }
    let cb_rect = Rect::from_min_size(
        pos2(row_rect.left() + 6.0 + indent, row_rect.center().y - 8.0),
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
            Stroke::new(2.0, color),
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
    if locked {
        paint_icon(
            ui.painter(),
            Rect::from_center_size(
                pos2(row_rect.right() - 36.0, row_rect.center().y),
                vec2(13.0, 13.0),
            ),
            Icon::Lock,
            tokens.muted_fg,
        );
    }
    if more_resp.has_focus() {
        ui.painter().rect_stroke(
            more_rect,
            CornerRadius::same(4),
            Stroke::new(2.0, tokens.ring),
            egui::StrokeKind::Inside,
        );
    }
    let more_color = if row_hovered {
        tokens.heading
    } else {
        tokens.muted_fg.gamma_multiply(0.55)
    };
    ui.painter().text(
        more_rect.center(),
        Align2::CENTER_CENTER,
        "⋯",
        font_bold(16.0),
        more_color,
    );
    let label = cal.name.clone();
    row_resp.widget_info(|| {
        egui::WidgetInfo::selected(egui::Role::CheckBox, true, cal.visible, label.clone())
    });
    let more_label = format!("Tùy chọn lịch {}", cal.name);
    more_resp
        .widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, more_label.clone()));
    if more_resp.on_hover_text(&more_label).clicked() {
        *menu = Some((
            MenuTarget::Calendar(cal.id.clone()),
            pos2(row_rect.right() - 8.0, row_rect.bottom()),
        ));
    } else if row_resp.clicked() {
        cal.visible = !cal.visible;
    }
}

/// Account header: collapse arrow, provider badge, name, optional unsynced mark, … menu.
fn account_header_row(
    ui: &mut egui::Ui,
    tokens: &ThemeTokens,
    group: &AccountGroup,
    open: bool,
    menu: &mut Option<(MenuTarget, egui::Pos2)>,
) -> bool {
    let (rect, resp) = ui.allocate_exact_size(vec2(ROW_W, 32.0), egui::Sense::click());
    let more_rect =
        Rect::from_center_size(pos2(rect.right() - 14.0, rect.center().y), vec2(24.0, 24.0));
    if resp.hovered() {
        ui.painter()
            .rect_filled(rect, CornerRadius::same(6), tokens.muted_bg);
    }
    paint_icon(
        ui.painter(),
        Rect::from_center_size(pos2(rect.left() + 10.0, rect.center().y), vec2(12.0, 12.0)),
        if open {
            Icon::ChevronDown
        } else {
            Icon::ChevronRight
        },
        tokens.muted_fg,
    );
    let badge = Rect::from_center_size(pos2(rect.left() + 34.0, rect.center().y), vec2(20.0, 20.0));
    if let Some(brand) = crate::widgets::brand::Brand::from_provider(group.kind) {
        crate::widgets::brand::paint_brand(ui.painter(), tokens, badge.shrink(2.0), brand);
    } else {
        let badge_color = if group.kind == crate::local::ProviderKind::FEco {
            tokens.cta
        } else {
            Color32::from_rgb(156, 163, 175)
        };
        ui.painter()
            .rect_filled(badge, CornerRadius::same(5), badge_color);
        ui.painter().text(
            badge.center(),
            Align2::CENTER_CENTER,
            group.kind.badge(),
            font_bold(11.0),
            Color32::WHITE,
        );
    }
    let unsynced = group.unsynced > 0;
    ui.painter().text(
        pos2(rect.left() + 50.0, rect.center().y),
        Align2::LEFT_CENTER,
        &group.label,
        font_bold(13.0),
        tokens.heading,
    );
    let sync_error = matches!(
        group.state,
        vietcal_store::SyncState::ReauthRequired
            | vietcal_store::SyncState::Error
            | vietcal_store::SyncState::KeychainLocked
    );
    if sync_error {
        ui.painter().text(
            pos2(more_rect.left() - 8.0, rect.center().y),
            Align2::CENTER_CENTER,
            "!",
            font_bold(14.0),
            tokens.danger_fg,
        );
    } else if unsynced {
        // Amber dot: this account has changes waiting to be sent (details in the retry toast).
        ui.painter().circle_filled(
            pos2(more_rect.left() - 8.0, rect.center().y),
            4.0,
            tokens.warn_line,
        );
    }
    ui.painter().text(
        more_rect.center(),
        Align2::CENTER_CENTER,
        "⋯",
        font_bold(16.0),
        tokens.muted_fg,
    );
    let label = group.label.clone();
    let label = if sync_error {
        format!("{label} · {}", crate::local::sync_status_text(group))
    } else if unsynced {
        format!("{label} · chưa đồng bộ")
    } else {
        label
    };
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, label.clone()));
    let resp = if sync_error {
        resp.on_hover_text(crate::local::sync_status_text(group))
    } else {
        resp
    };
    let on_more = ui
        .input(|i| i.pointer.hover_pos())
        .is_some_and(|p| more_rect.contains(p));
    if resp.clicked() {
        if on_more {
            *menu = Some((
                MenuTarget::Account(group.key.clone()),
                pos2(rect.right() - 8.0, rect.bottom()),
            ));
            return false;
        }
        return true;
    }
    false
}

/// Google-Calendar-style sidebar body: Lịch của tôi (grouped by account), Lịch người khác, F-Eco.
fn show_grouped_body(
    ui: &mut egui::Ui,
    tokens: &ThemeTokens,
    state: &mut SidebarState<'_>,
    result: &mut SidebarResult,
) {
    section_title(ui, tokens, "Lịch của tôi");
    ui.add_space(2.0);
    let mut grouped_ids: HashSet<String> = HashSet::new();
    for group in state.account_groups {
        for c in &group.calendars {
            grouped_ids.insert(c.id.clone());
        }
        let header = !group.is_device();
        let open = !state.collapsed_groups.contains(&group.key);
        if header && account_header_row(ui, tokens, group, open, &mut result.menu) {
            if open {
                state.collapsed_groups.insert(group.key.clone());
            } else {
                state.collapsed_groups.remove(&group.key);
            }
        }
        if header && !open {
            continue;
        }
        for gc in &group.calendars {
            if let Some(cal) = state.calendars.iter_mut().find(|c| c.id == gc.id) {
                grouped_calendar_row(
                    ui,
                    tokens,
                    cal,
                    if header { 14.0 } else { 0.0 },
                    !gc.writable && !group.is_device(),
                    &mut result.menu,
                );
            }
        }
    }

    if let Some(r) = section_add_button(ui, tokens, "+ Thêm lịch") {
        result.add_anchor = Some(pos2(r.left(), r.bottom() + 4.0));
    }

    // Lịch người khác: ONE "Tìm người" search field with inline grouped results,
    // followed colleagues as checkbox rows, and shared server calendars.
    ui.add_space(10.0);
    section_title(ui, tokens, "Lịch người khác");
    ui.add_space(4.0);

    // Single accessible "Tìm người" search input (no separate "+ Thêm người" button)
    let people_frame = Frame::new()
        .fill(tokens.bg)
        .stroke(Stroke::new(1.0, tokens.border))
        .corner_radius(ds::RADIUS_SM)
        .inner_margin(Margin::symmetric(10, 7))
        .show(ui, |ui| {
            ui.set_width(ROW_W - 22.0);
            ui.horizontal(|ui| {
                let (ir, _) = ui.allocate_exact_size(vec2(16.0, 16.0), egui::Sense::hover());
                paint_icon(ui.painter(), ir, Icon::Search, tokens.muted_fg);
                let resp = ui.add(
                    egui::TextEdit::singleline(state.people_query)
                        .hint_text("Tìm người")
                        .frame(Frame::NONE)
                        .desired_width(ROW_W - 46.0),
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

    // Inline search results panel grouped by source when query is non-empty
    let pq = state.people_query.trim();
    if !pq.is_empty() && !state.org_search_groups.is_empty() {
        ui.add_space(4.0);
        let results_frame = Frame::new()
            .fill(tokens.card)
            .stroke(Stroke::new(1.0, tokens.border))
            .corner_radius(ds::RADIUS_SM)
            .inner_margin(Margin::symmetric(10, 8))
            .show(ui, |ui| {
                ui.set_width(ROW_W - 22.0);
                for (g_idx, grp) in state.org_search_groups.iter().enumerate() {
                    if g_idx > 0 {
                        ui.add_space(6.0);
                        let (sep, _) =
                            ui.allocate_exact_size(vec2(ROW_W - 24.0, 1.0), egui::Sense::hover());
                        ui.painter().line_segment(
                            [sep.left_center(), sep.right_center()],
                            Stroke::new(1.0, tokens.border),
                        );
                        ui.add_space(6.0);
                    }
                    ui.label(
                        RichText::new(&grp.label)
                            .font(font_medium(11.5))
                            .color(tokens.muted_fg),
                    );
                    ui.add_space(2.0);

                    match &grp.status {
                        OrgSearchStatus::Ready => {
                            let visible_people: Vec<&OrgPerson> = grp
                                .people
                                .iter()
                                .filter(|p| p.opaque_id != state.own_user_id)
                                .take(5)
                                .collect();
                            if visible_people.is_empty() {
                                ui.label(
                                    RichText::new("Không tìm thấy kết quả.")
                                        .font(font_medium(11.5))
                                        .color(tokens.muted_fg),
                                );
                            } else {
                                for person in visible_people {
                                    ui.add_space(2.0);
                                    ui.label(
                                        RichText::new(&person.name)
                                            .font(font_bold(13.0))
                                            .color(tokens.heading),
                                    );
                                    let already_added = state.followed_people.iter().any(|f| {
                                        f.id == person.opaque_id
                                            || f.email.eq_ignore_ascii_case(&person.email)
                                    });
                                    ui.horizontal(|ui| {
                                        ui.spacing_mut().item_spacing.x = 12.0;
                                        if already_added {
                                            ui.label(
                                                RichText::new("Đã thêm")
                                                    .font(font_medium(12.0))
                                                    .color(tokens.muted_fg),
                                            );
                                        } else {
                                            let add_btn = ui.add(
                                                egui::Button::new(
                                                    RichText::new("Thêm")
                                                        .font(font_medium(12.5))
                                                        .color(tokens.link_color()),
                                                )
                                                .fill(Color32::TRANSPARENT)
                                                .stroke(Stroke::NONE)
                                                .min_size(vec2(0.0, 22.0)),
                                            );
                                            let add_label = format!("Thêm {}", person.name);
                                            add_btn.widget_info(|| {
                                                egui::WidgetInfo::labeled(
                                                    egui::Role::Button,
                                                    true,
                                                    add_label.clone(),
                                                )
                                            });
                                            if add_btn.clicked() {
                                                result.add_person =
                                                    Some((grp.source.clone(), person.clone()));
                                            }
                                        }
                                        let meet_btn = ui.add(
                                            egui::Button::new(
                                                RichText::new("Họp với…")
                                                    .font(font_medium(12.5))
                                                    .color(tokens.link_color()),
                                            )
                                            .fill(Color32::TRANSPARENT)
                                            .stroke(Stroke::NONE)
                                            .min_size(vec2(0.0, 22.0)),
                                        );
                                        let meet_label = format!("Họp với {}", person.name);
                                        meet_btn.widget_info(|| {
                                            egui::WidgetInfo::labeled(
                                                egui::Role::Button,
                                                true,
                                                meet_label.clone(),
                                            )
                                        });
                                        if meet_btn.clicked() {
                                            result.meet_with_person =
                                                Some((grp.source.clone(), person.clone()));
                                        }
                                    });
                                }
                            }
                        }
                        status => {
                            if let Some(msg) = status_explanation(grp.source.provider, status) {
                                ui.label(
                                    RichText::new(msg)
                                        .font(font_medium(11.5))
                                        .color(tokens.muted_fg),
                                );
                            }
                            match status {
                                OrgSearchStatus::ConsentRequired => {
                                    let btn_text = if grp.source.provider
                                        == OrgProvider::VietCalendar
                                        && state.session_name.is_none()
                                    {
                                        "Đăng nhập F-Eco"
                                    } else {
                                        "Bật tìm người"
                                    };
                                    let btn = ui.add(
                                        egui::Button::new(
                                            RichText::new(btn_text)
                                                .font(font_bold(12.0))
                                                .color(tokens.link_color()),
                                        )
                                        .fill(Color32::TRANSPARENT)
                                        .stroke(Stroke::NONE)
                                        .min_size(vec2(0.0, 22.0)),
                                    );
                                    if btn.clicked() {
                                        if grp.source.provider == OrgProvider::VietCalendar
                                            && state.session_name.is_none()
                                        {
                                            result.open_feco = true;
                                        } else {
                                            result.request_org_consent = Some(grp.source.clone());
                                        }
                                    }
                                }
                                OrgSearchStatus::PersonalUnsupported { .. } => {
                                    let btn = ui.add(
                                        egui::Button::new(
                                            RichText::new("Thêm tài khoản công việc")
                                                .font(font_bold(12.0))
                                                .color(tokens.link_color()),
                                        )
                                        .fill(Color32::TRANSPARENT)
                                        .stroke(Stroke::NONE)
                                        .min_size(vec2(0.0, 22.0)),
                                    );
                                    if btn.clicked() {
                                        result.add_anchor = Some(pos2(
                                            people_frame.response.rect.left(),
                                            people_frame.response.rect.bottom() + 4.0,
                                        ));
                                    }
                                }
                                OrgSearchStatus::Failed(_) => {
                                    let btn = ui.add(
                                        egui::Button::new(
                                            RichText::new("Thử lại")
                                                .font(font_bold(12.0))
                                                .color(tokens.link_color()),
                                        )
                                        .fill(Color32::TRANSPARENT)
                                        .stroke(Stroke::NONE)
                                        .min_size(vec2(0.0, 22.0)),
                                    );
                                    if btn.clicked() {
                                        result.retry_org_search = true;
                                    }
                                }
                                _ => {}
                            }
                        }
                    }
                }
            });
        if *state.people_query_changed {
            ui.scroll_to_rect(results_frame.response.rect, Some(egui::Align::BOTTOM));
        }
    }

    // Shared server calendars in "Lịch người khác"
    for cal in state
        .calendars
        .iter_mut()
        .filter(|c| c.group == CalendarGroup::Other && !grouped_ids.contains(&c.id))
    {
        let locked = cal.effective_role != crate::data::EffectiveRole::Edit
            && cal.effective_role != crate::data::EffectiveRole::Manage;
        grouped_calendar_row(ui, tokens, cal, 0.0, locked, &mut result.menu);
    }

    // Followed people as checkbox rows
    if !state.followed_people.is_empty() {
        ui.add_space(4.0);
    }
    let mut removed: Option<String> = None;
    for person in state.followed_people.iter_mut() {
        let access = state
            .overlays
            .iter()
            .find(|o| o.person.id == person.id)
            .map(|o| o.access);
        let color = if access == Some(PersonAccess::Busy) {
            Color32::from_rgb(0x64, 0x74, 0x8b)
        } else {
            person_color(tokens, person.color_index)
        };
        let (row, resp) = ui.allocate_exact_size(vec2(ROW_W, 30.0), egui::Sense::click());
        if resp.hovered() {
            ui.painter()
                .rect_filled(row, CornerRadius::same(6), tokens.muted_bg);
        }
        let cb = Rect::from_min_size(
            pos2(row.left() + 6.0, row.center().y - 8.0),
            vec2(16.0, 16.0),
        );
        if person.shown {
            ui.painter().rect_filled(cb, CornerRadius::same(3), color);
            paint_icon(ui.painter(), cb.shrink(1.0), Icon::Check, Color32::WHITE);
        } else {
            ui.painter().rect_stroke(
                cb,
                CornerRadius::same(3),
                Stroke::new(2.0, color),
                egui::StrokeKind::Inside,
            );
        }
        let display_name = match access {
            Some(PersonAccess::Busy) => format!("{} · Chỉ xem bận", person.name),
            Some(PersonAccess::None) => format!("{} · Không xem được lịch", person.name),
            _ => person.name.clone(),
        };
        ui.painter().text(
            pos2(cb.right() + 10.0, row.center().y),
            Align2::LEFT_CENTER,
            &display_name,
            FontId::proportional(13.0),
            tokens.ink,
        );
        let name = display_name.clone();
        resp.widget_info(|| {
            egui::WidgetInfo::selected(egui::Role::CheckBox, true, person.shown, name.clone())
        });
        let x_rect =
            Rect::from_center_size(pos2(row.right() - 14.0, row.center().y), vec2(22.0, 22.0));
        let on_x = ui
            .input(|i| i.pointer.hover_pos())
            .is_some_and(|p| x_rect.contains(p));
        if resp.hovered() {
            paint_icon(
                ui.painter(),
                x_rect.shrink(5.0),
                Icon::Close,
                tokens.muted_fg,
            );
        }
        if resp.clicked() {
            if on_x {
                removed = Some(person.id.clone());
            } else {
                person.shown = !person.shown;
                *state.people_changed = true;
            }
        }
    }
    if let Some(id) = removed {
        state.followed_people.retain(|p| p.id != id);
        *state.people_changed = true;
    }

    // F-Eco entry: small, at the end of the list.
    ui.add_space(16.0);
    let (line, _) = ui.allocate_exact_size(vec2(ROW_W, 1.0), egui::Sense::hover());
    ui.painter().line_segment(
        [line.left_center(), line.right_center()],
        Stroke::new(1.0, tokens.border),
    );
    ui.add_space(8.0);
    let (rect, resp) = ui.allocate_exact_size(vec2(ROW_W, 46.0), egui::Sense::click());
    if resp.hovered() {
        ui.painter()
            .rect_filled(rect, CornerRadius::same(8), tokens.muted_bg);
    }
    let av = Rect::from_center_size(pos2(rect.left() + 20.0, rect.center().y), vec2(32.0, 32.0));
    ui.painter()
        .rect_filled(av, CornerRadius::same(10), tokens.info_bg);
    let (initials, title, sub) = match state.session_name {
        Some(name) => (
            name.split_whitespace()
                .filter_map(|w| w.chars().next())
                .take(2)
                .collect::<String>()
                .to_uppercase(),
            name.to_string(),
            "F-Eco · đã kết nối".to_string(),
        ),
        None => (
            String::new(),
            "Đăng nhập F-Eco".to_string(),
            "VietMail, VietMeet và tổ chức".to_string(),
        ),
    };
    if initials.is_empty() {
        paint_icon(ui.painter(), av.shrink(7.0), Icon::People, tokens.info_fg);
    } else {
        ui.painter().text(
            av.center(),
            Align2::CENTER_CENTER,
            initials,
            font_bold(12.0),
            tokens.info_fg,
        );
    }
    ui.painter().text(
        pos2(av.right() + 10.0, rect.center().y - 8.0),
        Align2::LEFT_CENTER,
        &title,
        font_bold(13.0),
        tokens.heading,
    );
    ui.painter().text(
        pos2(av.right() + 10.0, rect.center().y + 9.0),
        Align2::LEFT_CENTER,
        &sub,
        font_medium(11.0),
        tokens.muted_fg,
    );
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, title.clone()));
    if resp.clicked() {
        result.open_feco = true;
    }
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
            egui::Label::new(
                RichText::new(title)
                    .font(font_bold(13.5))
                    .color(tokens.heading),
            )
            .sense(egui::Sense::click()),
        );
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let icon = if *is_open {
                Icon::ChevronUp
            } else {
                Icon::ChevronDown
            };
            let btn = icon_button(ui, 28.0, icon, tokens.muted_fg, tokens.muted_bg, title);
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
        show_calendar_row(ui, tokens, cal);
    }
}

fn show_calendar_row(ui: &mut egui::Ui, tokens: &ThemeTokens, cal: &mut Calendar) {
    {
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

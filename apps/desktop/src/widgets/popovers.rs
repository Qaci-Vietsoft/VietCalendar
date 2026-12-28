use crate::data::{
    AttendeeAnswer, Calendar, CalendarSource, EffectiveRole, Occurrence, When, format_local_rfc3339,
};
use crate::fonts::font_bold;
use crate::icons::{Icon, icon_button, paint_icon};
use crate::local::{GUEST_CALENDAR_REQUIRED, GUEST_EMAIL_INVALID, add_typed_guest, calendar_kind};
use crate::lunar::solar_to_lunar;
use crate::theme::{ThemeTokens, anim_duration, ds};
use crate::views::{format_dd_mm_yyyy, weekday_full_vi};
use crate::widgets::vs::{VsButtonVariant, vs_button, vs_chip, vs_dialog_frame};
use chrono::{Datelike, Duration, NaiveDate, NaiveDateTime, NaiveTime, Timelike};
use egui::{Align2, Color32, CornerRadius, Key, Margin, Pos2, Rect, RichText, Stroke, pos2, vec2};
use vietcal_client::{
    AllDay as ApiAllDay, Answer, Event as ApiEvent, EventInput, EventKind as ApiEventKind, Guest,
    Repeat, Reply, Response, Scope, Timed as ApiTimed, When as ApiWhen,
};

#[derive(Debug, Clone)]
pub struct QuickCreateState {
    pub anchor_rect: Rect,
    pub day: NaiveDate,
    pub start_min: i32,
    pub end_min: i32,
    pub all_day: bool,
    pub title: String,
    pub location: String,
    pub guests: Vec<Guest>,
    pub guest_input: String,
    pub guest_invalid: bool,
    pub open_find_time: bool,
    pub calendar_id: String,
    pub kind: ApiEventKind,
    pub focus_requested: bool,
    pub just_opened: bool,
    pub phrase: Option<String>,
    pub phrase_error: Option<&'static str>,
}

impl QuickCreateState {
    pub fn new(
        day: NaiveDate,
        start_min: i32,
        end_min: i32,
        anchor_rect: Rect,
        default_calendar_id: String,
    ) -> Self {
        Self {
            anchor_rect,
            day,
            start_min,
            end_min,
            all_day: false,
            title: String::new(),
            location: String::new(),
            guests: Vec::new(),
            guest_input: String::new(),
            guest_invalid: false,
            open_find_time: false,
            calendar_id: default_calendar_id,
            kind: ApiEventKind::Event,
            focus_requested: false,
            just_opened: true,
            phrase: None,
            phrase_error: None,
        }
    }

    pub fn to_event_input(&self, timezone: &str) -> EventInput {
        let title = if self.title.trim().is_empty() {
            "(Chưa có tiêu đề)".to_string()
        } else {
            self.title.trim().to_string()
        };
        let when = if self.all_day {
            ApiWhen::AllDay(ApiAllDay {
                start_date: self.day.format("%Y-%m-%d").to_string(),
                end_date: (self.day + Duration::days(1))
                    .format("%Y-%m-%d")
                    .to_string(),
                timezone: timezone.to_string(),
            })
        } else {
            let start_dt = min_to_dt(self.day, self.start_min);
            let end_dt = min_to_dt(self.day, self.end_min.max(self.start_min + 15));
            ApiWhen::Timed(ApiTimed {
                start: format_local_rfc3339(start_dt),
                end: format_local_rfc3339(end_dt),
                timezone: timezone.to_string(),
            })
        };
        let location = {
            let trimmed = self.location.trim();
            if trimmed.is_empty() {
                None
            } else {
                Some(trimmed.to_string())
            }
        };
        EventInput {
            calendar_id: self.calendar_id.clone(),
            title,
            when,
            kind: self.kind,
            busy: true,
            guests: self.guests.clone(),
            resource_ids: Vec::new(),
            reminders: Vec::new(),
            repeat: None,
            description: None,
            location,
            meeting_url: None,
        }
    }
}

pub enum QuickCreateAction {
    None,
    Save,
    MoreOptions,
    Preview,
    Cancel,
}

pub fn show_quick_create_popover(
    ctx: &egui::Context,
    tokens: &ThemeTokens,
    calendars: &[Calendar],
    groups: &[crate::local::AccountGroup],
    state: &mut QuickCreateState,
) -> QuickCreateAction {
    let mut action = QuickCreateAction::None;
    let _anim = ctx.animate_bool_with_time(
        egui::Id::NULL.with("quick_create_anim"),
        true,
        anim_duration(ctx, ds::DUR_FAST),
    );
    let screen = ctx.content_rect();
    let pop_w = 408.0;
    let pop_h = 330.0;
    let pos = clamp_popover_pos(state.anchor_rect, pop_w, pop_h, screen);

    let area_resp = egui::Area::new(egui::Id::NULL.with("quick_create_popover"))
        .order(egui::Order::Foreground)
        .fixed_pos(pos)
        .show(ctx, |ui| {
            vs_dialog_frame(tokens)
                .inner_margin(Margin::symmetric(20, 16))
                .show(ui, |ui| {
                    ui.set_width(pop_w - 40.0);

                    // Top right close button
                    ui.horizontal(|ui| {
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if icon_button(
                                ui,
                                32.0,
                                Icon::Close,
                                tokens.muted,
                                tokens.field,
                                "Đóng",
                            )
                            .clicked()
                            {
                                action = QuickCreateAction::Cancel;
                            }
                        });
                    });

                    ui.horizontal(|ui| {
                        if ui
                            .selectable_label(state.phrase.is_none(), "Nhập thủ công")
                            .clicked()
                        {
                            state.phrase = None;
                            state.focus_requested = false;
                        }
                        if ui
                            .selectable_label(state.phrase.is_some(), "Nhập theo câu")
                            .clicked()
                            && state.phrase.is_none()
                        {
                            state.phrase = Some(String::new());
                            state.focus_requested = false;
                        }
                    });

                    if let Some(phrase) = &mut state.phrase {
                        let response = ui.add(
                            egui::TextEdit::singleline(phrase)
                                .hint_text("VD: họp nhóm 3 giờ chiều thứ Năm phòng 204")
                                .char_limit(512)
                                .desired_width(pop_w - 36.0),
                        );
                        if !state.focus_requested {
                            response.request_focus();
                            state.focus_requested = true;
                        }
                        if response.changed() {
                            state.phrase_error = None;
                        }
                        if let Some(error) = state.phrase_error {
                            ui.label(RichText::new(error).color(ui.visuals().error_fg_color));
                        }
                        if ui.button("Xem trước").clicked() {
                            action = QuickCreateAction::Preview;
                        }
                        return;
                    }

                    // Title input (auto-focused once on open)
                    let title_resp = ui.add(
                        egui::TextEdit::singleline(&mut state.title)
                            .hint_text("Thêm tiêu đề")
                            .desired_width(pop_w - 36.0)
                            .font(egui::FontId::proportional(18.0)),
                    );
                    if !state.focus_requested {
                        title_resp.request_focus();
                        state.focus_requested = true;
                    }

                    ui.add_space(8.0);

                    // Type chips (VietSoft Chip: r-pill)
                    ui.horizontal(|ui| {
                        for (kind, label) in [
                            (ApiEventKind::Event, "Sự kiện"),
                            (ApiEventKind::Focus, "Tập trung"),
                            (ApiEventKind::OutOfOffice, "Vắng mặt"),
                        ] {
                            let active = state.kind == kind;
                            if vs_chip(ui, tokens, label, active, true).clicked() {
                                state.kind = kind;
                            }
                        }
                    });

                    ui.add_space(10.0);

                    // Time row
                    ui.horizontal(|ui| {
                        let (ir, _) =
                            ui.allocate_exact_size(vec2(18.0, 18.0), egui::Sense::hover());
                        paint_icon(ui.painter(), ir, Icon::Clock, tokens.muted);
                        ui.add_space(6.0);
                        ui.vertical(|ui| {
                            let summary = if state.all_day {
                                format!(
                                    "{}, {} · Cả ngày",
                                    weekday_full_vi(state.day.weekday()),
                                    format_dd_mm_yyyy(state.day)
                                )
                            } else {
                                format!(
                                    "{}, {} · {:02}:{:02} – {:02}:{:02}",
                                    weekday_full_vi(state.day.weekday()),
                                    format_dd_mm_yyyy(state.day),
                                    state.start_min / 60,
                                    state.start_min % 60,
                                    state.end_min / 60,
                                    state.end_min % 60,
                                )
                            };
                            ui.label(RichText::new(summary).size(13.0).color(tokens.ink));
                            ui.checkbox(&mut state.all_day, "Cả ngày");
                        });
                    });

                    ui.add_space(8.0);

                    // Guests row (quick invite + jump to Tìm giờ chung)
                    let can_invite = calendar_kind(groups, &state.calendar_id).supports_guests();
                    if !can_invite {
                        ui.label(
                            RichText::new(GUEST_CALENDAR_REQUIRED)
                                .size(12.5)
                                .color(tokens.muted),
                        );
                    }
                    ui.horizontal(|ui| {
                        if !can_invite && state.guest_input.is_empty() {
                            return;
                        }
                        let (ir, _) =
                            ui.allocate_exact_size(vec2(18.0, 18.0), egui::Sense::hover());
                        paint_icon(ui.painter(), ir, Icon::People, tokens.muted);
                        ui.add_space(6.0);
                        let resp = ui.add(
                            egui::TextEdit::singleline(&mut state.guest_input)
                                .hint_text("Thêm khách mời (email)")
                                .desired_width(pop_w - 156.0),
                        );
                        resp.widget_info(|| {
                            egui::WidgetInfo::labeled(egui::Role::TextInput, true, "Khách mời")
                        });
                        let can_add = can_invite && state.guest_input.trim().contains('@');
                        if resp.changed() {
                            state.guest_invalid = false;
                        }
                        if can_add && ui.button("Thêm").clicked() {
                            state.guest_invalid =
                                !add_typed_guest(&mut state.guests, &mut state.guest_input);
                        } else if can_invite
                            && ui
                                .add(
                                    egui::Button::new(
                                        RichText::new("Tìm giờ chung")
                                            .size(12.0)
                                            .color(tokens.link_color()),
                                    )
                                    .fill(Color32::TRANSPARENT)
                                    .stroke(Stroke::NONE),
                                )
                                .clicked()
                        {
                            state.open_find_time = true;
                            action = QuickCreateAction::MoreOptions;
                        }
                    });
                    if state.guest_invalid && can_invite {
                        ui.label(
                            RichText::new(GUEST_EMAIL_INVALID)
                                .size(12.5)
                                .color(ui.visuals().error_fg_color),
                        );
                    }
                    if !state.guests.is_empty() {
                        ui.horizontal_wrapped(|ui| {
                            ui.add_space(24.0);
                            let mut rm: Option<String> = None;
                            for g in &state.guests {
                                let label = g.name.as_deref().unwrap_or(&g.email);
                                if ui.small_button(format!("{label} ×")).clicked() {
                                    rm = Some(g.email.clone());
                                }
                            }
                            if let Some(email) = rm {
                                state
                                    .guests
                                    .retain(|g| !g.email.eq_ignore_ascii_case(&email));
                            }
                        });
                    }

                    ui.add_space(8.0);

                    // Location row (separate from room booking)
                    ui.horizontal(|ui| {
                        let (ir, _) =
                            ui.allocate_exact_size(vec2(18.0, 18.0), egui::Sense::hover());
                        paint_icon(ui.painter(), ir, Icon::Location, tokens.muted);
                        ui.add_space(6.0);
                        ui.add(
                            egui::TextEdit::singleline(&mut state.location)
                                .hint_text("Thêm địa điểm (tùy chọn)")
                                .desired_width(pop_w - 72.0),
                        );
                    });

                    ui.add_space(8.0);

                    // Calendar selector (grouped by account)
                    if let Some(cal) = calendars.iter().find(|c| c.id == state.calendar_id) {
                        let cal_color = tokens.resolve_calendar_color(&cal.color);
                        ui.horizontal(|ui| {
                            let (sq, _) =
                                ui.allocate_exact_size(vec2(14.0, 14.0), egui::Sense::hover());
                            ui.painter()
                                .rect_filled(sq, CornerRadius::same(4), cal_color);
                            ui.add_space(6.0);
                            let cb = crate::widgets::accounts::calendar_picker(
                                ui,
                                tokens,
                                "qc_calendar_combo",
                                groups,
                                calendars,
                                &mut state.calendar_id,
                                pop_w - 72.0,
                            );
                            cb.widget_info(|| {
                                egui::WidgetInfo::labeled(egui::Role::ComboBox, true, "Chọn lịch")
                            });
                        });
                    }

                    ui.add_space(14.0);

                    // Footer: Thêm tùy chọn + Lưu / Lưu và gửi lời mời
                    ui.horizontal(|ui| {
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            let can_invite =
                                calendar_kind(groups, &state.calendar_id).supports_guests();
                            let has_guest_draft =
                                !state.guests.is_empty() || !state.guest_input.trim().is_empty();
                            let can_save = can_invite || !has_guest_draft;
                            let save_label = if !can_invite || state.guests.is_empty() {
                                "Lưu"
                            } else {
                                "Lưu và gửi lời mời"
                            };
                            if ui
                                .add_enabled_ui(can_save, |ui| {
                                    vs_button(
                                        ui,
                                        tokens,
                                        save_label,
                                        VsButtonVariant::Primary,
                                        if save_label == "Lưu" { 84.0 } else { 156.0 },
                                        true,
                                    )
                                })
                                .inner
                                .clicked()
                            {
                                action = QuickCreateAction::Save;
                            }

                            ui.add_space(6.0);

                            let more_btn = egui::Button::new(
                                RichText::new("Thêm tùy chọn")
                                    .font(font_bold(ds::TEXT_SMALL))
                                    .color(tokens.link_color()),
                            )
                            .fill(Color32::TRANSPARENT)
                            .stroke(Stroke::NONE)
                            .corner_radius(ds::RADIUS_SM)
                            .min_size(vec2(116.0, 36.0));
                            if ui.add(more_btn).clicked() {
                                action = QuickCreateAction::MoreOptions;
                            }
                        });
                    });
                });
        });

    let was_just_opened = state.just_opened;
    state.just_opened = false;

    if matches!(action, QuickCreateAction::None) {
        if ctx.input(|i| i.key_pressed(Key::Escape)) {
            action = QuickCreateAction::Cancel;
        } else if ctx.input(|i| i.key_pressed(Key::Enter)) {
            action = if state.phrase.is_some() {
                QuickCreateAction::Preview
            } else if calendar_kind(groups, &state.calendar_id).supports_guests()
                || (state.guests.is_empty() && state.guest_input.trim().is_empty())
            {
                QuickCreateAction::Save
            } else {
                QuickCreateAction::None
            };
        } else if !was_just_opened
            && ctx.input(|i| i.pointer.any_click())
            && !area_resp.response.hovered()
            && !ctx.egui_is_using_pointer()
        {
            // Close only if click happened outside the popover and outside any ComboBox popup
            let pos_click = ctx.input(|i| i.pointer.interact_pos()).unwrap_or_default();
            if !area_resp.response.rect.contains(pos_click)
                && !state.anchor_rect.contains(pos_click)
            {
                action = QuickCreateAction::Cancel;
            }
        }
    }

    if matches!(action, QuickCreateAction::Save)
        && calendar_kind(groups, &state.calendar_id).supports_guests()
        && !add_typed_guest(&mut state.guests, &mut state.guest_input)
    {
        state.guest_invalid = true;
        action = QuickCreateAction::None;
    }
    action
}

#[derive(Debug, Clone)]
pub struct EventPopoverState {
    pub occ: Occurrence,
    pub full_event: Option<ApiEvent>,
    /// Edit or Delete pressed before `full_event` was read; run once it arrives.
    pub requested: Option<EventPopoverAction>,
    pub anchor_rect: Rect,
    pub rsvp_note: String,
    pub rsvp_note_loaded: bool,
    pub propose_open: bool,
    pub propose_date: String,
    pub propose_start: String,
    pub propose_end: String,
    pub rsvp_feedback: Option<String>,
    pub fetched_rsvp_details: bool,
}

impl EventPopoverState {
    pub fn new(occ: Occurrence, full_event: Option<ApiEvent>, anchor_rect: Rect) -> Self {
        let (p_date, p_start, p_end) = match &occ.when {
            When::AllDay { start_date, .. } => (
                start_date.format("%d/%m/%Y").to_string(),
                "09:00".to_string(),
                "10:00".to_string(),
            ),
            When::Timed { start, end } => (
                start.date().format("%d/%m/%Y").to_string(),
                start.format("%H:%M").to_string(),
                end.format("%H:%M").to_string(),
            ),
        };
        Self {
            occ,
            full_event,
            requested: None,
            anchor_rect,
            rsvp_note: String::new(),
            rsvp_note_loaded: false,
            propose_open: false,
            propose_date: p_date,
            propose_start: p_start,
            propose_end: p_end,
            rsvp_feedback: None,
            fetched_rsvp_details: false,
        }
    }
}

#[derive(Debug, Clone)]
pub enum EventPopoverAction {
    None,
    Edit,
    Delete,
    History,
    OpenMeetingUrl(String),
    Close,
    Rsvp(Response),
    ProposeTime(ApiTimed),
}

pub fn show_event_popover(
    ctx: &egui::Context,
    tokens: &ThemeTokens,
    calendars: &[Calendar],
    source: &mut dyn CalendarSource,
    state: &mut EventPopoverState,
) -> EventPopoverAction {
    let mut action = EventPopoverAction::None;
    let _anim = ctx.animate_bool_with_time(egui::Id::NULL.with("event_popover_anim"), true, 0.16);
    let screen = ctx.content_rect();
    let pop_w = 400.0;
    let pop_h = if state.propose_open { 440.0 } else { 320.0 };
    let pos = clamp_popover_pos(state.anchor_rect, pop_w, pop_h, screen);

    if !state.fetched_rsvp_details {
        state.fetched_rsvp_details = true;
        if state.occ.is_invited {
            source.fetch_rsvp(&state.occ.event_id, ctx);
        }
        source.fetch_attendees(&state.occ.event_id, ctx);
    }
    let meeting = source.provider_meeting(&state.occ.event_id, &state.occ.instance_key);
    let inv = meeting
        .as_ref()
        .and_then(|m| m.invitation.as_ref())
        .or_else(|| source.get_rsvp(&state.occ.event_id));
    if !state.rsvp_note_loaded
        && let Some(inv) = inv
    {
        state.rsvp_note = inv.note.clone();
        state.rsvp_note_loaded = true;
    }

    let cal = calendars.iter().find(|c| c.id == state.occ.calendar_id);
    // A guest may still remove the meeting from their calendar or change its reminders.
    let editable = cal.is_some_and(|c| {
        matches!(
            c.effective_role,
            EffectiveRole::Edit | EffectiveRole::Manage
        )
    });
    let cal_color = if state.occ.calendar_id == crate::data::BIRTHDAYS_CALENDAR_ID {
        tokens.resolve_calendar_color("#db2777")
    } else {
        cal.map(|c| tokens.resolve_calendar_color(&c.color))
            .unwrap_or(tokens.cal_jade)
    };
    let attendees = meeting
        .as_ref()
        .map(|m| m.attendees.as_slice())
        .or_else(|| source.get_attendees(&state.occ.event_id))
        .unwrap_or(&[]);
    let guests = meeting
        .as_ref()
        .map(|m| m.guests.as_slice())
        .or_else(|| {
            state
                .full_event
                .as_ref()
                .map(|event| event.guests.as_slice())
        })
        .unwrap_or(&[]);

    let area_resp = egui::Area::new(egui::Id::NULL.with("event_detail_popover"))
        .order(egui::Order::Foreground)
        .fixed_pos(pos)
        .show(ctx, |ui| {
            vs_dialog_frame(tokens)
                .inner_margin(Margin::symmetric(20, 14))
                .show(ui, |ui| {
                    ui.set_width(pop_w - 40.0);

                    // Tools row: Edit, Delete, Close
                    ui.horizontal(|ui| {
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if icon_button(
                                ui,
                                32.0,
                                Icon::Close,
                                tokens.muted,
                                tokens.field,
                                "Đóng",
                            )
                            .clicked()
                            {
                                action = EventPopoverAction::Close;
                            }
                            let is_birthday =
                                state.occ.calendar_id == crate::data::BIRTHDAYS_CALENDAR_ID;
                            if editable && !is_birthday {
                                if icon_button(
                                    ui,
                                    32.0,
                                    Icon::Trash,
                                    tokens.muted,
                                    tokens.field,
                                    "Xóa",
                                )
                                .clicked()
                                {
                                    action = EventPopoverAction::Delete;
                                }
                                if icon_button(
                                    ui,
                                    32.0,
                                    Icon::Edit,
                                    tokens.muted,
                                    tokens.field,
                                    "Sửa",
                                )
                                .clicked()
                                {
                                    action = EventPopoverAction::Edit;
                                }
                            }
                            if !is_birthday
                                && ui
                                    .add(
                                        egui::Button::new(
                                            RichText::new("Lịch sử").size(12.0).color(tokens.muted),
                                        )
                                        .fill(Color32::TRANSPARENT)
                                        .stroke(Stroke::NONE),
                                    )
                                    .clicked()
                            {
                                action = EventPopoverAction::History;
                            }
                        });
                    });

                    // Title + date/time + lunar
                    ui.horizontal(|ui| {
                        let (sq, _) =
                            ui.allocate_exact_size(vec2(14.0, 14.0), egui::Sense::hover());
                        ui.painter()
                            .rect_filled(sq, CornerRadius::same(4), cal_color);
                        ui.add_space(8.0);
                        ui.vertical(|ui| {
                            ui.label(RichText::new(&state.occ.title).size(18.0).color(tokens.ink));
                            let (when_line, lunar_date) = format_occ_when(&state.occ.when);
                            ui.label(RichText::new(when_line).size(13.0).color(tokens.muted));
                            let lunar = solar_to_lunar(lunar_date);
                            ui.label(
                                RichText::new(lunar.full_label_with_can_chi())
                                    .size(12.0)
                                    .color(tokens.faint),
                            );
                        });
                    });

                    let loc = state
                        .full_event
                        .as_ref()
                        .and_then(|e| e.location.as_deref())
                        .or(state.occ.location.as_deref());
                    if let Some(loc) = loc
                        && !loc.is_empty()
                    {
                        ui.add_space(10.0);
                        ui.horizontal(|ui| {
                            let (ir, _) =
                                ui.allocate_exact_size(vec2(18.0, 18.0), egui::Sense::hover());
                            paint_icon(ui.painter(), ir, Icon::Location, tokens.muted);
                            ui.add_space(6.0);
                            ui.label(RichText::new(loc).size(13.0).color(tokens.ink));
                        });
                    }

                    if let Some(repeat) = state.full_event.as_ref().and_then(|e| e.repeat.as_ref())
                    {
                        ui.add_space(8.0);
                        ui.horizontal(|ui| {
                            let (ir, _) =
                                ui.allocate_exact_size(vec2(18.0, 18.0), egui::Sense::hover());
                            paint_icon(ui.painter(), ir, Icon::Repeat, tokens.muted);
                            ui.add_space(6.0);
                            ui.label(
                                RichText::new(describe_repeat(repeat))
                                    .size(12.5)
                                    .color(tokens.muted),
                            );
                        });
                    }

                    if let Some(url) = state
                        .full_event
                        .as_ref()
                        .and_then(|e| e.meeting_url.as_deref())
                        .map(str::trim)
                        .filter(|u| !u.is_empty())
                        && let Some(provider) = vietcal_core::meeting::detect_provider(url)
                    {
                        ui.add_space(10.0);
                        ui.horizontal(|ui| {
                            let join_btn = egui::Button::new(
                                RichText::new("Tham gia").size(13.0).color(Color32::WHITE),
                            )
                            .fill(tokens.accent)
                            .stroke(Stroke::NONE)
                            .corner_radius(CornerRadius::same(16))
                            .min_size(vec2(92.0, 30.0));
                            if ui.add(join_btn).clicked() {
                                action = EventPopoverAction::OpenMeetingUrl(url.to_string());
                            }
                            ui.add_space(6.0);
                            ui.label(RichText::new(provider.label()).size(12.5).color(tokens.ink));
                        });
                    }

                    if let Some(desc) = state
                        .full_event
                        .as_ref()
                        .and_then(|e| e.description.as_deref())
                        && !desc.is_empty()
                    {
                        ui.add_space(8.0);
                        ui.horizontal(|ui| {
                            let (ir, _) =
                                ui.allocate_exact_size(vec2(18.0, 18.0), egui::Sense::hover());
                            paint_icon(ui.painter(), ir, Icon::AlignLeft, tokens.muted);
                            ui.add_space(6.0);
                            ui.label(RichText::new(desc).size(13.0).color(tokens.ink));
                        });
                    }

                    if !guests.is_empty() || !attendees.is_empty() {
                        ui.add_space(8.0);
                        ui.horizontal(|ui| {
                            let (ir, _) =
                                ui.allocate_exact_size(vec2(18.0, 18.0), egui::Sense::hover());
                            paint_icon(ui.painter(), ir, Icon::People, tokens.muted);
                            ui.add_space(6.0);
                            ui.vertical(|ui| {
                                let total = guests.len().max(attendees.len());
                                let yes_count =
                                    attendees.iter().filter(|a| a.answer == Answer::Yes).count();
                                let header = if attendees.is_empty() {
                                    format!("{total} khách")
                                } else {
                                    format!("{total} khách · {yes_count} đồng ý")
                                };
                                ui.label(RichText::new(header).size(12.5).color(tokens.ink));

                                if !attendees.is_empty() {
                                    for a in attendees {
                                        let name = guests
                                            .iter()
                                            .find(|g| g.email.eq_ignore_ascii_case(&a.email))
                                            .and_then(|g| g.name.as_deref())
                                            .unwrap_or(&a.email);
                                        let mark = match a.answer {
                                            Answer::Yes => "✓",
                                            Answer::No => "✕",
                                            Answer::Maybe => "?",
                                            Answer::Pending => "·",
                                        };
                                        let mut line = format!("{name} {mark}");
                                        if !a.note.is_empty() {
                                            line.push_str(&format!(" — \"{}\"", a.note));
                                        }
                                        if let Some(prop) = &a.proposal {
                                            line.push_str(&format!(
                                                " (Đề xuất: {} – {})",
                                                short_time(&prop.start),
                                                short_time(&prop.end)
                                            ));
                                        }
                                        ui.label(
                                            RichText::new(line).size(12.0).color(tokens.muted),
                                        );
                                    }
                                } else {
                                    let names: Vec<&str> = guests
                                        .iter()
                                        .map(|g| g.name.as_deref().unwrap_or(&g.email))
                                        .collect();
                                    ui.label(
                                        RichText::new(names.join(" · "))
                                            .size(12.0)
                                            .color(tokens.muted),
                                    );
                                }
                            });
                        });
                    }

                    if let Some(c) = cal {
                        ui.add_space(8.0);
                        ui.label(RichText::new(&c.name).size(12.0).color(tokens.faint));
                    }

                    if inv.is_some() || (meeting.is_none() && state.occ.is_invited) {
                        ui.add_space(10.0);
                        ui.separator();
                        ui.add_space(8.0);
                        let current_answer = inv
                            .map(|i| match i.answer {
                                Answer::Yes => AttendeeAnswer::Yes,
                                Answer::No => AttendeeAnswer::No,
                                Answer::Maybe => AttendeeAnswer::Maybe,
                                Answer::Pending => AttendeeAnswer::Pending,
                            })
                            .unwrap_or(state.occ.answer);
                        ui.horizontal(|ui| {
                            ui.label(RichText::new("Bạn tham gia?").size(12.5).color(tokens.ink));
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    for (reply, ans_match, label) in [
                                        (Reply::Maybe, AttendeeAnswer::Maybe, "Có thể"),
                                        (Reply::No, AttendeeAnswer::No, "Không"),
                                        (Reply::Yes, AttendeeAnswer::Yes, "Có"),
                                    ] {
                                        let active = current_answer == ans_match;
                                        let btn = egui::Button::new(
                                            RichText::new(label).size(12.5).color(if active {
                                                tokens.accent_ink
                                            } else {
                                                tokens.ink
                                            }),
                                        )
                                        .fill(if active {
                                            tokens.accent
                                        } else {
                                            tokens.surface
                                        })
                                        .stroke(Stroke::new(
                                            1.0,
                                            if active { tokens.accent } else { tokens.line },
                                        ))
                                        .corner_radius(CornerRadius::same(14))
                                        .min_size(vec2(56.0, 28.0));
                                        if ui.add(btn).clicked() {
                                            action = EventPopoverAction::Rsvp(Response {
                                                answer: reply,
                                                note: state.rsvp_note.trim().to_string(),
                                            });
                                        }
                                    }
                                },
                            );
                        });

                        ui.add_space(6.0);
                        ui.horizontal(|ui| {
                            let note_resp = ui.add(
                                egui::TextEdit::singleline(&mut state.rsvp_note)
                                    .hint_text("Ghi chú trả lời (tùy chọn)…")
                                    .desired_width(220.0),
                            );
                            note_resp.widget_info(|| {
                                egui::WidgetInfo::labeled(
                                    egui::Role::TextInput,
                                    true,
                                    "Ghi chú trả lời",
                                )
                            });
                            let prop_label = if state.propose_open {
                                "Đóng đề xuất"
                            } else {
                                "Đề xuất giờ khác"
                            };
                            if meeting.is_none()
                                && ui
                                    .add(
                                        egui::Button::new(
                                            RichText::new(prop_label)
                                                .font(font_bold(12.5))
                                                .color(tokens.link_color()),
                                        )
                                        .fill(Color32::TRANSPARENT)
                                        .stroke(Stroke::NONE),
                                    )
                                    .clicked()
                            {
                                state.propose_open = !state.propose_open;
                            }
                        });

                        if state.propose_open {
                            ui.add_space(6.0);
                            ui.horizontal(|ui| {
                                ui.add(
                                    egui::TextEdit::singleline(&mut state.propose_date)
                                        .desired_width(94.0)
                                        .hint_text("dd/mm/yyyy"),
                                )
                                .widget_info(|| {
                                    egui::WidgetInfo::labeled(
                                        egui::Role::TextInput,
                                        true,
                                        "Ngày đề xuất",
                                    )
                                });
                                ui.add(
                                    egui::TextEdit::singleline(&mut state.propose_start)
                                        .desired_width(54.0)
                                        .hint_text("HH:MM"),
                                )
                                .widget_info(|| {
                                    egui::WidgetInfo::labeled(
                                        egui::Role::TextInput,
                                        true,
                                        "Giờ bắt đầu đề xuất",
                                    )
                                });
                                ui.label("–");
                                ui.add(
                                    egui::TextEdit::singleline(&mut state.propose_end)
                                        .desired_width(54.0)
                                        .hint_text("HH:MM"),
                                )
                                .widget_info(|| {
                                    egui::WidgetInfo::labeled(
                                        egui::Role::TextInput,
                                        true,
                                        "Giờ kết thúc đề xuất",
                                    )
                                });
                                if vs_button(
                                    ui,
                                    tokens,
                                    "Gửi",
                                    VsButtonVariant::Primary,
                                    56.0,
                                    true,
                                )
                                .clicked()
                                {
                                    if let Some(timed) = build_proposal_timed(
                                        &state.propose_date,
                                        &state.propose_start,
                                        &state.propose_end,
                                    ) {
                                        action = EventPopoverAction::ProposeTime(timed);
                                        state.propose_open = false;
                                    } else {
                                        state.rsvp_feedback = Some(
                                            "Ngày/giờ đề xuất không hợp lệ (dd/mm/yyyy, HH:MM)."
                                                .to_string(),
                                        );
                                    }
                                }
                            });
                        }

                        if let Some(fb) = &state.rsvp_feedback {
                            ui.add_space(4.0);
                            ui.label(RichText::new(fb).size(12.0).color(tokens.accent));
                        }
                    }
                });
        });

    if matches!(action, EventPopoverAction::None) {
        if ctx.input(|i| i.key_pressed(Key::Escape)) {
            action = EventPopoverAction::Close;
        } else if ctx.input(|i| i.pointer.any_click()) {
            let pos_click = ctx.input(|i| i.pointer.interact_pos()).unwrap_or_default();
            if !area_resp.response.rect.contains(pos_click)
                && !state.anchor_rect.contains(pos_click)
            {
                action = EventPopoverAction::Close;
            }
        }
    }

    action
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScopeActionKind {
    Edit,
    Delete,
}

#[derive(Debug, Clone)]
pub struct ScopeDialogState {
    pub action: ScopeActionKind,
    pub date: NaiveDate,
    pub selected: Scope,
}

pub enum ScopeDialogResult {
    Pending,
    Confirmed(Scope),
    Cancelled,
}

pub fn show_scope_dialog(
    ctx: &egui::Context,
    tokens: &ThemeTokens,
    state: &mut ScopeDialogState,
) -> ScopeDialogResult {
    let mut result = ScopeDialogResult::Pending;
    let title = match state.action {
        ScopeActionKind::Edit => "Áp dụng thay đổi cho",
        ScopeActionKind::Delete => "Xóa sự kiện lặp lại",
    };

    egui::Window::new(title)
        .collapsible(false)
        .resizable(false)
        .anchor(Align2::CENTER_CENTER, [0.0, 0.0])
        .frame(vs_dialog_frame(tokens))
        .show(ctx, |ui| {
            ui.set_width(356.0);
            for (scope, label) in [
                (Scope::This, "Chỉ sự kiện này"),
                (Scope::Following, "Sự kiện này và các sự kiện sau"),
                (Scope::All, "Tất cả sự kiện trong chuỗi"),
            ] {
                ui.radio_value(&mut state.selected, scope, label);
            }
            ui.add_space(8.0);
            let date_str = format_dd_mm_yyyy(state.date);
            let preview = match state.selected {
                Scope::This => format!("Chỉ lần ngày {date_str} thay đổi."),
                Scope::Following => format!("Từ ngày {date_str} trở đi; các lần trước giữ nguyên."),
                Scope::All => "Toàn bộ chuỗi, kể cả các lần đã qua.".to_string(),
            };
            ui.label(RichText::new(preview).size(12.5).color(tokens.muted_fg));
            ui.add_space(16.0);
            ui.horizontal(|ui| {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if vs_button(
                        ui,
                        tokens,
                        "Xác nhận",
                        VsButtonVariant::Primary,
                        100.0,
                        true,
                    )
                    .clicked()
                    {
                        result = ScopeDialogResult::Confirmed(state.selected);
                    }
                    ui.add_space(8.0);
                    if vs_button(ui, tokens, "Hủy", VsButtonVariant::Secondary, 76.0, true)
                        .clicked()
                    {
                        result = ScopeDialogResult::Cancelled;
                    }
                });
            });
        });

    if matches!(result, ScopeDialogResult::Pending) && ctx.input(|i| i.key_pressed(Key::Escape)) {
        result = ScopeDialogResult::Cancelled;
    }

    result
}

pub fn describe_repeat(repeat: &Repeat) -> String {
    match repeat {
        Repeat::LunarRule(l) => {
            let base = match l.frequency {
                vietcal_client::LunarFrequency::Monthly => {
                    format!("Hằng tháng âm lịch (ngày {})", l.day)
                }
                vietcal_client::LunarFrequency::Yearly => {
                    format!("Hằng năm âm lịch ({}/{})", l.day, l.month.unwrap_or(1))
                }
            };
            if l.short_month == Some(vietcal_client::ShortMonth::ClampLastDay) {
                format!("{base} · tháng thiếu sang ngày 29")
            } else {
                base
            }
        }
        Repeat::SolarRule(s) => match s.rrule.as_str() {
            "FREQ=DAILY" => "Hằng ngày".to_string(),
            "FREQ=WEEKLY" => "Hằng tuần".to_string(),
            "FREQ=WEEKLY;BYDAY=MO,TU,WE,TH,FR" => "Ngày làm việc (T2–T6)".to_string(),
            "FREQ=MONTHLY" => "Hằng tháng".to_string(),
            "FREQ=YEARLY" => "Hằng năm".to_string(),
            other => format!("Lặp lại: {other}"),
        },
    }
}

fn format_occ_when(when: &When) -> (String, NaiveDate) {
    match when {
        When::AllDay { start_date, .. } => (
            format!(
                "{}, {} · Cả ngày",
                weekday_full_vi(start_date.weekday()),
                format_dd_mm_yyyy(*start_date)
            ),
            *start_date,
        ),
        When::Timed { start, end } => (
            format!(
                "{}, {} · {:02}:{:02} – {:02}:{:02}",
                weekday_full_vi(start.weekday()),
                format_dd_mm_yyyy(start.date()),
                start.hour(),
                start.minute(),
                end.hour(),
                end.minute()
            ),
            start.date(),
        ),
    }
}

fn min_to_dt(day: NaiveDate, minutes: i32) -> NaiveDateTime {
    let clamped = minutes.clamp(0, 24 * 60);
    let extra = clamped / (24 * 60);
    let rem = clamped % (24 * 60);
    let d = day + Duration::days(extra as i64);
    let t = NaiveTime::from_hms_opt((rem / 60) as u32, (rem % 60) as u32, 0).unwrap();
    NaiveDateTime::new(d, t)
}

fn clamp_popover_pos(anchor: Rect, w: f32, h: f32, screen: Rect) -> Pos2 {
    let min_x = screen.left() + 8.0;
    let max_x = (screen.right() - w - 8.0).max(min_x);
    let min_y = screen.top() + 8.0;
    let max_y = (screen.bottom() - h - 8.0).max(min_y);

    if !anchor.is_finite() {
        let cx = (screen.center().x - w * 0.5).clamp(min_x, max_x);
        let cy = (screen.center().y - h * 0.5).clamp(min_y, max_y);
        return pos2(cx, cy);
    }

    let x = if anchor.right() + 10.0 + w <= screen.right() - 8.0 {
        anchor.right() + 10.0
    } else if anchor.left() - 10.0 - w >= screen.left() + 8.0 {
        anchor.left() - 10.0 - w
    } else {
        screen.center().x - w * 0.5
    }
    .clamp(min_x, max_x);
    let y = anchor.top().clamp(min_y, max_y);
    pos2(x, y)
}

fn short_time(raw: &str) -> String {
    if let Ok(dt) = chrono::DateTime::parse_from_rfc3339(raw) {
        return dt
            .with_timezone(&chrono::Local)
            .format("%d/%m %H:%M")
            .to_string();
    }
    raw.to_string()
}

fn build_proposal_timed(date_str: &str, start_str: &str, end_str: &str) -> Option<ApiTimed> {
    let date = NaiveDate::parse_from_str(date_str.trim(), "%d/%m/%Y")
        .or_else(|_| NaiveDate::parse_from_str(date_str.trim(), "%Y-%m-%d"))
        .ok()?;
    let st = NaiveTime::parse_from_str(start_str.trim(), "%H:%M").ok()?;
    let et = NaiveTime::parse_from_str(end_str.trim(), "%H:%M").ok()?;
    let s_dt = NaiveDateTime::new(date, st);
    let e_dt = NaiveDateTime::new(date, et);
    if e_dt <= s_dt {
        return None;
    }
    Some(ApiTimed {
        start: format_local_rfc3339(s_dt),
        end: format_local_rfc3339(e_dt),
        timezone: "Asia/Ho_Chi_Minh".to_string(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clamp_popover_pos_handles_compact_offset_screen_and_nothing_anchor() {
        let compact_offset = Rect::from_min_size(pos2(24.0, 64.0), vec2(320.0, 260.0));
        let anchor = Rect::from_min_size(pos2(40.0, 80.0), vec2(228.0, 48.0));
        let pos = clamp_popover_pos(anchor, 408.0, 330.0, compact_offset);
        assert!(
            pos.x.is_finite() && pos.y.is_finite(),
            "non-finite pos: {pos:?}"
        );

        let screen = Rect::from_min_size(pos2(0.0, 0.0), vec2(1280.0, 800.0));
        let nothing_pos = clamp_popover_pos(Rect::NOTHING, 408.0, 330.0, screen);
        assert!(
            nothing_pos.x.is_finite() && nothing_pos.y.is_finite(),
            "Rect::NOTHING produced non-finite pos: {nothing_pos:?}"
        );
        assert!(screen.contains(nothing_pos));
    }
}

use crate::data::{Calendar, CalendarSource, EffectiveRole, format_local_rfc3339};
use crate::lunar::solar_to_lunar;
use crate::people::matches_vi;
use crate::theme::ThemeTokens;
use crate::views::format_dd_mm_yyyy;
use crate::widgets::popovers::QuickCreateState;
use chrono::{DateTime, Duration, Local, NaiveDate, NaiveDateTime, NaiveTime, Timelike};
use egui::{Align2, Color32, CornerRadius, Frame, Key, Margin, RichText, ScrollArea, Stroke, vec2};
use std::collections::HashMap;
use vietcal_client::{
    AllDay as ApiAllDay, AvailabilityInput, Event as ApiEvent, EventInput,
    EventKind as ApiEventKind, Guest, LeapMonth, LunarFrequency, LunarRule, Range, Reminder,
    ReminderChannel, Repeat, Resource, ShortMonth, SolarRule, Timed as ApiTimed, User,
    When as ApiWhen,
};

const TIMEZONES: &[&str] = &[
    "Asia/Ho_Chi_Minh",
    "Asia/Bangkok",
    "Asia/Singapore",
    "Asia/Tokyo",
    "Asia/Seoul",
    "UTC",
    "Europe/London",
    "Europe/Paris",
    "America/New_York",
    "America/Los_Angeles",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RepeatPreset {
    None,
    Daily,
    Weekly,
    Weekdays,
    Monthly,
    Yearly,
    LunarMonthly,
    LunarYearly,
    Custom,
}

impl RepeatPreset {
    pub const ALL: [Self; 9] = [
        Self::None,
        Self::Daily,
        Self::Weekly,
        Self::Weekdays,
        Self::Monthly,
        Self::Yearly,
        Self::LunarMonthly,
        Self::LunarYearly,
        Self::Custom,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::None => "Không lặp lại",
            Self::Daily => "Hằng ngày",
            Self::Weekly => "Hằng tuần",
            Self::Weekdays => "Ngày làm việc (T2–T6)",
            Self::Monthly => "Hằng tháng",
            Self::Yearly => "Hằng năm",
            Self::LunarMonthly => "Hằng tháng âm lịch (rằm, mùng 1…)",
            Self::LunarYearly => "Hằng năm âm lịch (giỗ, sinh nhật…)",
            Self::Custom => "Tùy chỉnh (RRULE)",
        }
    }
}

#[derive(Debug, Clone)]
pub struct RepeatForm {
    pub preset: RepeatPreset,
    pub interval: u32,
    pub until: String,
    pub rrule: String,
    pub lunar_day: i64,
    pub lunar_month: i64,
    pub leap_month: LeapMonth,
    pub short_month: ShortMonth,
}

impl RepeatForm {
    pub fn from_repeat(repeat: Option<&Repeat>, start_date: NaiveDate) -> Self {
        let lunar = solar_to_lunar(start_date);
        let mut form = Self {
            preset: RepeatPreset::None,
            interval: 1,
            until: String::new(),
            rrule: "FREQ=WEEKLY;BYDAY=MO".to_string(),
            lunar_day: lunar.day as i64,
            lunar_month: lunar.month as i64,
            leap_month: LeapMonth::Regular,
            short_month: ShortMonth::Skip,
        };
        let Some(rep) = repeat else {
            return form;
        };
        match rep {
            Repeat::LunarRule(l) => {
                form.preset = match l.frequency {
                    LunarFrequency::Monthly => RepeatPreset::LunarMonthly,
                    LunarFrequency::Yearly => RepeatPreset::LunarYearly,
                };
                form.lunar_day = l.day;
                form.lunar_month = l.month.unwrap_or(lunar.month as i64);
                form.leap_month = l.leap_month;
                form.short_month = l.short_month.unwrap_or(ShortMonth::Skip);
                form.until = l.until.clone().unwrap_or_default();
            }
            Repeat::SolarRule(s) => {
                form.rrule = s.rrule.clone();
                if s.rrule == "FREQ=WEEKLY;BYDAY=MO,TU,WE,TH,FR" {
                    form.preset = RepeatPreset::Weekdays;
                } else {
                    let parts: Vec<&str> = s.rrule.split(';').collect();
                    let freq = parts.first().copied().unwrap_or("");
                    form.preset = match freq {
                        "FREQ=DAILY" => RepeatPreset::Daily,
                        "FREQ=WEEKLY" => RepeatPreset::Weekly,
                        "FREQ=MONTHLY" => RepeatPreset::Monthly,
                        "FREQ=YEARLY" => RepeatPreset::Yearly,
                        _ => RepeatPreset::Custom,
                    };
                    for p in parts.iter().skip(1) {
                        if let Some(val) = p.strip_prefix("INTERVAL=")
                            && let Ok(n) = val.parse::<u32>()
                        {
                            form.interval = n.max(1);
                        } else if let Some(val) = p.strip_prefix("UNTIL=")
                            && val.len() >= 8
                        {
                            form.until = format!("{}/{}/{}", &val[6..8], &val[4..6], &val[0..4]);
                        }
                    }
                }
            }
        }
        form
    }

    pub fn to_repeat(&self, all_day: bool) -> Result<Option<Repeat>, String> {
        match self.preset {
            RepeatPreset::None => Ok(None),
            RepeatPreset::LunarMonthly | RepeatPreset::LunarYearly => {
                if !(1..=30).contains(&self.lunar_day) {
                    return Err("Ngày âm lịch phải từ 1 đến 30.".to_string());
                }
                if self.preset == RepeatPreset::LunarYearly && !(1..=12).contains(&self.lunar_month)
                {
                    return Err("Tháng âm lịch phải từ 1 đến 12.".to_string());
                }
                let until = if self.until.trim().is_empty() {
                    None
                } else {
                    let d = parse_date_flexible(self.until.trim())
                        .ok_or_else(|| "Ngày kết thúc lặp lại không hợp lệ.".to_string())?;
                    Some(d.format("%Y-%m-%d").to_string())
                };
                Ok(Some(Repeat::LunarRule(LunarRule {
                    frequency: if self.preset == RepeatPreset::LunarMonthly {
                        LunarFrequency::Monthly
                    } else {
                        LunarFrequency::Yearly
                    },
                    day: self.lunar_day,
                    month: if self.preset == RepeatPreset::LunarYearly {
                        Some(self.lunar_month)
                    } else {
                        None
                    },
                    until,
                    leap_month: self.leap_month,
                    short_month: Some(self.short_month),
                })))
            }
            RepeatPreset::Custom => {
                let rule = self.rrule.trim();
                if rule.is_empty() {
                    return Err("Vui lòng nhập chuỗi RRULE.".to_string());
                }
                Ok(Some(Repeat::SolarRule(SolarRule {
                    rrule: rule.to_string(),
                })))
            }
            RepeatPreset::Weekdays => Ok(Some(Repeat::SolarRule(SolarRule {
                rrule: "FREQ=WEEKLY;BYDAY=MO,TU,WE,TH,FR".to_string(),
            }))),
            RepeatPreset::Daily
            | RepeatPreset::Weekly
            | RepeatPreset::Monthly
            | RepeatPreset::Yearly => {
                let freq = match self.preset {
                    RepeatPreset::Daily => "DAILY",
                    RepeatPreset::Weekly => "WEEKLY",
                    RepeatPreset::Monthly => "MONTHLY",
                    RepeatPreset::Yearly => "YEARLY",
                    _ => unreachable!(),
                };
                let mut rrule = format!("FREQ={freq}");
                if self.interval > 1 {
                    rrule.push_str(&format!(";INTERVAL={}", self.interval));
                }
                if !self.until.trim().is_empty() {
                    let d = parse_date_flexible(self.until.trim())
                        .ok_or_else(|| "Ngày kết thúc lặp lại không hợp lệ.".to_string())?;
                    rrule.push_str(&format!(
                        ";UNTIL={}{}",
                        d.format("%Y%m%d"),
                        if all_day { "" } else { "T235959Z" }
                    ));
                }
                Ok(Some(Repeat::SolarRule(SolarRule { rrule })))
            }
        }
    }
}

#[derive(Debug, Clone)]
pub struct EventEditorState {
    pub phrase_preview: bool,
    pub editing_event_id: Option<String>,
    pub instance_key: Option<String>,
    pub had_repeat_originally: bool,
    pub original_event: Option<ApiEvent>,

    pub title: String,
    pub all_day: bool,
    pub start_date: String,
    pub start_time: String,
    pub end_date: String,
    pub end_time: String,
    pub timezone: String,
    pub calendar_id: String,
    pub kind: ApiEventKind,
    pub busy: bool,
    pub location: String,
    pub meeting_url: String,
    pub description: String,
    pub guests: Vec<Guest>,
    pub guest_query: String,
    pub resource_ids: Vec<String>,
    pub room_picker_open: bool,
    pub room_filter: String,
    pub room_conflicts: HashMap<String, String>,
    pub room_check_key: String,
    pub suggestions_open: bool,
    pub suggestions: Vec<Range>,
    pub suggestions_loading: bool,
    pub suggestions_error: Option<String>,
    pub reminders: Vec<Reminder>,
    pub repeat: RepeatForm,
    pub error: Option<String>,
    pub focus_requested: bool,
}

impl EventEditorState {
    pub fn from_quick_create(qc: &QuickCreateState) -> Self {
        let start_date_val = qc.day;
        let end_date_val = if qc.end_min >= 24 * 60 {
            qc.day + Duration::days(1)
        } else {
            qc.day
        };
        let end_rem = qc.end_min % (24 * 60);
        Self {
            phrase_preview: false,
            editing_event_id: None,
            instance_key: None,
            had_repeat_originally: false,
            original_event: None,
            title: qc.title.clone(),
            all_day: qc.all_day,
            start_date: start_date_val.format("%d/%m/%Y").to_string(),
            start_time: format!("{:02}:{:02}", qc.start_min / 60, qc.start_min % 60),
            end_date: end_date_val.format("%d/%m/%Y").to_string(),
            end_time: format!("{:02}:{:02}", end_rem / 60, end_rem % 60),
            timezone: "Asia/Ho_Chi_Minh".to_string(),
            calendar_id: qc.calendar_id.clone(),
            kind: qc.kind,
            busy: true,
            location: qc.location.clone(),
            meeting_url: String::new(),
            description: String::new(),
            guests: Vec::new(),
            guest_query: String::new(),
            resource_ids: Vec::new(),
            room_picker_open: false,
            room_filter: String::new(),
            room_conflicts: HashMap::new(),
            room_check_key: String::new(),
            suggestions_open: false,
            suggestions: Vec::new(),
            suggestions_loading: false,
            suggestions_error: None,
            reminders: vec![Reminder {
                channel: ReminderChannel::InApp,
                minutes_before: 10,
            }],
            repeat: RepeatForm::from_repeat(None, start_date_val),
            error: None,
            focus_requested: false,
        }
    }

    pub fn from_phrase(qc: &QuickCreateState, draft: vietcal_core::quick_create::Draft) -> Self {
        use vietcal_core::quick_create::DraftRepeat;

        let mut editor = Self::from_quick_create(qc);
        editor.phrase_preview = true;
        editor.title = draft.title;
        editor.location = draft.location.unwrap_or_default();
        editor.start_date = draft.date.format("%d/%m/%Y").to_string();
        editor.end_date.clone_from(&editor.start_date);
        editor.all_day = draft.time.is_none();
        if let Some((start, end)) = draft.time {
            editor.start_time = start.format("%H:%M").to_string();
            editor.end_time = end.format("%H:%M").to_string();
            if end <= start {
                editor.end_date = (draft.date + Duration::days(1))
                    .format("%d/%m/%Y")
                    .to_string();
            }
        }
        match draft.repeat {
            Some(DraftRepeat::Weekly(days)) => {
                let names = ["MO", "TU", "WE", "TH", "FR", "SA", "SU"];
                let days: Vec<_> = days
                    .iter()
                    .map(|day| names[day.num_days_from_monday() as usize])
                    .collect();
                editor.repeat.preset = RepeatPreset::Custom;
                editor.repeat.rrule = format!("FREQ=WEEKLY;BYDAY={}", days.join(","));
            }
            Some(DraftRepeat::LunarYearly { day, month }) => {
                editor.repeat.preset = RepeatPreset::LunarYearly;
                editor.repeat.lunar_day = day;
                editor.repeat.lunar_month = month;
            }
            None => {}
        }
        editor
    }

    pub fn from_event(ev: &ApiEvent, instance_key: Option<String>) -> Self {
        let (all_day, s_date, s_time, e_date, e_time, tz) = match &ev.when {
            ApiWhen::AllDay(a) => {
                let sd = NaiveDate::parse_from_str(&a.start_date, "%Y-%m-%d")
                    .unwrap_or_else(|_| Local::now().date_naive());
                let ed_excl = NaiveDate::parse_from_str(&a.end_date, "%Y-%m-%d")
                    .unwrap_or_else(|_| sd + Duration::days(1));
                let ed_incl = (ed_excl - Duration::days(1)).max(sd);
                (
                    true,
                    sd,
                    "09:00".to_string(),
                    ed_incl,
                    "10:00".to_string(),
                    a.timezone.clone(),
                )
            }
            ApiWhen::Timed(t) => {
                let s_dt = parse_rfc3339_or_naive(&t.start);
                let e_dt = parse_rfc3339_or_naive(&t.end);
                (
                    false,
                    s_dt.date(),
                    s_dt.format("%H:%M").to_string(),
                    e_dt.date(),
                    e_dt.format("%H:%M").to_string(),
                    t.timezone.clone(),
                )
            }
        };
        Self {
            phrase_preview: false,
            editing_event_id: Some(ev.id.clone()),
            instance_key,
            had_repeat_originally: ev.repeat.is_some(),
            original_event: Some(ev.clone()),
            title: ev.title.clone(),
            all_day,
            start_date: s_date.format("%d/%m/%Y").to_string(),
            start_time: s_time,
            end_date: e_date.format("%d/%m/%Y").to_string(),
            end_time: e_time,
            timezone: tz,
            calendar_id: ev.calendar_id.clone(),
            kind: ev.kind,
            busy: ev.busy,
            location: ev.location.clone().unwrap_or_default(),
            meeting_url: ev.meeting_url.clone().unwrap_or_default(),
            description: ev.description.clone().unwrap_or_default(),
            guests: ev.guests.clone(),
            guest_query: String::new(),
            resource_ids: ev.resource_ids.clone(),
            room_picker_open: false,
            room_filter: String::new(),
            room_conflicts: HashMap::new(),
            room_check_key: String::new(),
            suggestions_open: false,
            suggestions: Vec::new(),
            suggestions_loading: false,
            suggestions_error: None,
            reminders: ev.reminders.clone(),
            repeat: RepeatForm::from_repeat(ev.repeat.as_ref(), s_date),
            error: None,
            focus_requested: false,
        }
    }

    pub fn build_event_input(&self) -> Result<EventInput, String> {
        let title = if self.title.trim().is_empty() {
            "(Chưa có tiêu đề)".to_string()
        } else {
            self.title.trim().to_string()
        };
        let s_date = parse_date_flexible(self.start_date.trim())
            .ok_or_else(|| "Ngày bắt đầu không hợp lệ (dùng dd/mm/yyyy).".to_string())?;
        let e_date = parse_date_flexible(self.end_date.trim())
            .ok_or_else(|| "Ngày kết thúc không hợp lệ (dùng dd/mm/yyyy).".to_string())?;

        let when = if self.all_day {
            if e_date < s_date {
                return Err("Ngày kết thúc phải sau hoặc bằng ngày bắt đầu.".to_string());
            }
            ApiWhen::AllDay(ApiAllDay {
                start_date: s_date.format("%Y-%m-%d").to_string(),
                end_date: (e_date + Duration::days(1)).format("%Y-%m-%d").to_string(),
                timezone: self.timezone.clone(),
            })
        } else {
            let s_time = NaiveTime::parse_from_str(self.start_time.trim(), "%H:%M")
                .map_err(|_| "Giờ bắt đầu không hợp lệ (dùng HH:MM).".to_string())?;
            let e_time = NaiveTime::parse_from_str(self.end_time.trim(), "%H:%M")
                .map_err(|_| "Giờ kết thúc không hợp lệ (dùng HH:MM).".to_string())?;
            let s_dt = NaiveDateTime::new(s_date, s_time);
            let e_dt = NaiveDateTime::new(e_date, e_time);
            if e_dt <= s_dt {
                return Err("Thời gian kết thúc phải sau thời gian bắt đầu.".to_string());
            }
            ApiWhen::Timed(ApiTimed {
                start: format_local_rfc3339(s_dt),
                end: format_local_rfc3339(e_dt),
                timezone: self.timezone.clone(),
            })
        };

        let repeat = self.repeat.to_repeat(self.all_day)?;
        let location = non_empty(&self.location);
        let description = non_empty(&self.description);
        let meeting_url =
            match non_empty(&self.meeting_url) {
                Some(raw) => Some(vietcal_core::meeting::validate_meeting_url(&raw).map_err(
                    |_| "Liên kết họp phải là đường dẫn http:// hoặc https:// hợp lệ.".to_string(),
                )?),
                None => None,
            };

        Ok(EventInput {
            calendar_id: self.calendar_id.clone(),
            title,
            when,
            kind: self.kind,
            busy: self.busy,
            guests: self.guests.clone(),
            resource_ids: self.resource_ids.clone(),
            reminders: self.reminders.clone(),
            repeat,
            description,
            location,
            meeting_url,
        })
    }
}

pub enum EventEditorAction {
    None,
    Save(Box<EventInput>),
    Delete,
    Cancel,
}

pub fn show_event_editor(
    ctx: &egui::Context,
    tokens: &ThemeTokens,
    calendars: &[Calendar],
    source: &mut dyn CalendarSource,
    own_email: &str,
    state: &mut EventEditorState,
) -> EventEditorAction {
    let mut action = EventEditorAction::None;
    let window_title = if state.editing_event_id.is_some() {
        "Chỉnh sửa sự kiện"
    } else if state.phrase_preview {
        "Xem trước sự kiện"
    } else {
        "Tạo sự kiện mới"
    };

    egui::Window::new(window_title)
        .collapsible(false)
        .resizable(true)
        .default_size(vec2(520.0, 620.0))
        .max_height(680.0)
        .anchor(Align2::CENTER_CENTER, [0.0, 0.0])
        .frame(
            Frame::new()
                .fill(tokens.surface)
                .stroke(Stroke::new(1.0, tokens.line))
                .corner_radius(CornerRadius::same(10))
                .inner_margin(Margin::same(18)),
        )
        .show(ctx, |ui| {
            ScrollArea::vertical()
                .id_salt("event_editor_scroll")
                .auto_shrink([false, false])
                .max_height(540.0)
                .show(ui, |ui| {
                    ui.set_width(484.0);

                    if let Some(err) = &state.error {
                        Frame::new()
                            .fill(tokens.field)
                            .stroke(Stroke::new(1.0, tokens.now))
                            .corner_radius(CornerRadius::same(6))
                            .inner_margin(Margin::same(8))
                            .show(ui, |ui| {
                                ui.label(RichText::new(err).size(12.5).color(tokens.now));
                            });
                        ui.add_space(8.0);
                    }

                    // Title
                    let title_resp = ui.add(
                        egui::TextEdit::singleline(&mut state.title)
                            .hint_text("Thêm tiêu đề")
                            .desired_width(480.0)
                            .font(egui::FontId::proportional(18.0)),
                    );
                    if !state.focus_requested {
                        title_resp.request_focus();
                        state.focus_requested = true;
                    }

                    ui.add_space(10.0);

                    // All-day & Kind
                    ui.horizontal(|ui| {
                        ui.checkbox(&mut state.all_day, "Cả ngày");
                        ui.add_space(12.0);
                        ui.checkbox(&mut state.busy, "Hiển thị là Bận");
                        ui.add_space(12.0);
                        let kind_cb = egui::ComboBox::from_id_salt("ed_kind_combo")
                            .selected_text(match state.kind {
                                ApiEventKind::Event => "Sự kiện",
                                ApiEventKind::Focus => "Thời gian tập trung",
                                ApiEventKind::OutOfOffice => "Vắng mặt",
                            })
                            .show_ui(ui, |ui| {
                                ui.selectable_value(
                                    &mut state.kind,
                                    ApiEventKind::Event,
                                    "Sự kiện",
                                );
                                ui.selectable_value(
                                    &mut state.kind,
                                    ApiEventKind::Focus,
                                    "Thời gian tập trung",
                                );
                                ui.selectable_value(
                                    &mut state.kind,
                                    ApiEventKind::OutOfOffice,
                                    "Vắng mặt",
                                );
                            });
                        kind_cb.response.widget_info(|| {
                            egui::WidgetInfo::labeled(egui::Role::ComboBox, true, "Loại sự kiện")
                        });
                    });

                    ui.add_space(8.0);

                    // Start / End date & time
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("Bắt đầu:").size(13.0).color(tokens.muted));
                        ui.add(
                            egui::TextEdit::singleline(&mut state.start_date)
                                .desired_width(100.0)
                                .hint_text("dd/mm/yyyy"),
                        );
                        if !state.all_day {
                            ui.add(
                                egui::TextEdit::singleline(&mut state.start_time)
                                    .desired_width(64.0)
                                    .hint_text("HH:MM"),
                            );
                        }
                        ui.add_space(8.0);
                        ui.label(RichText::new("Kết thúc:").size(13.0).color(tokens.muted));
                        ui.add(
                            egui::TextEdit::singleline(&mut state.end_date)
                                .desired_width(100.0)
                                .hint_text("dd/mm/yyyy"),
                        );
                        if !state.all_day {
                            ui.add(
                                egui::TextEdit::singleline(&mut state.end_time)
                                    .desired_width(64.0)
                                    .hint_text("HH:MM"),
                            );
                        }
                    });

                    ui.add_space(8.0);

                    // Per-event timezone
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("Múi giờ:").size(13.0).color(tokens.muted));
                        let tz_cb = egui::ComboBox::from_id_salt("ed_tz_combo")
                            .selected_text(&state.timezone)
                            .width(220.0)
                            .show_ui(ui, |ui| {
                                for tz in TIMEZONES {
                                    ui.selectable_value(
                                        &mut state.timezone,
                                        (*tz).to_string(),
                                        *tz,
                                    );
                                }
                            });
                        tz_cb.response.widget_info(|| {
                            egui::WidgetInfo::labeled(egui::Role::ComboBox, true, "Múi giờ")
                        });
                    });

                    ui.add_space(8.0);

                    // Calendar
                    let writable: Vec<&Calendar> = calendars
                        .iter()
                        .filter(|c| {
                            matches!(
                                c.effective_role,
                                EffectiveRole::Edit | EffectiveRole::Manage
                            )
                        })
                        .collect();
                    let cal_name = writable
                        .iter()
                        .find(|c| c.id == state.calendar_id)
                        .map(|c| c.name.as_str())
                        .unwrap_or("Chọn lịch");
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("Lịch:").size(13.0).color(tokens.muted));
                        let cal_cb = egui::ComboBox::from_id_salt("ed_cal_combo")
                            .selected_text(cal_name)
                            .width(220.0)
                            .show_ui(ui, |ui| {
                                for c in &writable {
                                    ui.selectable_value(
                                        &mut state.calendar_id,
                                        c.id.clone(),
                                        &c.name,
                                    );
                                }
                            });
                        cal_cb.response.widget_info(|| {
                            egui::WidgetInfo::labeled(egui::Role::ComboBox, true, "Lịch")
                        });
                    });

                    ui.add_space(8.0);

                    // Meeting link (paste / replace / remove)
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("Liên kết họp").size(12.5).color(tokens.muted));
                        if let Some(provider) =
                            vietcal_core::meeting::detect_provider(&state.meeting_url)
                        {
                            ui.label(
                                RichText::new(format!("· {}", provider.label()))
                                    .size(11.5)
                                    .color(tokens.accent),
                            );
                        }
                    });
                    ui.horizontal(|ui| {
                        let resp = ui.add(
                            egui::TextEdit::singleline(&mut state.meeting_url)
                                .hint_text("Dán link VietMeet, Teams, Google Meet, Zoom...")
                                .desired_width(420.0),
                        );
                        resp.widget_info(|| {
                            egui::WidgetInfo::labeled(
                                egui::Role::TextInput,
                                true,
                                "Đường dẫn liên kết họp",
                            )
                        });
                        if !state.meeting_url.trim().is_empty() && ui.button("Xóa link").clicked()
                        {
                            state.meeting_url.clear();
                        }
                    });

                    ui.add_space(8.0);

                    // Guests (directory autocomplete + Vietnamese-name-aware matching)
                    show_guest_picker(ui, tokens, source, own_email, state);

                    ui.add_space(8.0);

                    // Scheduling assistant ("Tìm giờ chung")
                    show_slot_suggestions(ctx, ui, tokens, source, state);

                    ui.add_space(8.0);

                    // Rooms / resources with conflict check
                    show_room_picker(ctx, ui, tokens, source, state);

                    ui.add_space(8.0);

                    // Recurrence
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("Lặp lại:").size(13.0).color(tokens.muted));
                        let rep_cb = egui::ComboBox::from_id_salt("ed_repeat_combo")
                            .selected_text(state.repeat.preset.label())
                            .width(280.0)
                            .show_ui(ui, |ui| {
                                for preset in RepeatPreset::ALL {
                                    ui.selectable_value(
                                        &mut state.repeat.preset,
                                        preset,
                                        preset.label(),
                                    );
                                }
                            });
                        rep_cb.response.widget_info(|| {
                            egui::WidgetInfo::labeled(egui::Role::ComboBox, true, "Lặp lại")
                        });
                    });

                    match state.repeat.preset {
                        RepeatPreset::None => {}
                        RepeatPreset::LunarMonthly | RepeatPreset::LunarYearly => {
                            ui.add_space(6.0);
                            ui.horizontal(|ui| {
                                let d_lbl = ui.label("Ngày âm lịch:");
                                ui.add(
                                    egui::DragValue::new(&mut state.repeat.lunar_day).range(1..=30),
                                )
                                .labelled_by(d_lbl.id);
                                if state.repeat.preset == RepeatPreset::LunarYearly {
                                    let m_lbl = ui.label("Tháng âm lịch:");
                                    ui.add(
                                        egui::DragValue::new(&mut state.repeat.lunar_month)
                                            .range(1..=12),
                                    )
                                    .labelled_by(m_lbl.id);
                                }
                                let leap_cb = egui::ComboBox::from_id_salt("ed_leap_combo")
                                    .selected_text(match state.repeat.leap_month {
                                        LeapMonth::Regular => "Tháng thường",
                                        LeapMonth::Leap => "Tháng nhuận",
                                        LeapMonth::Both => "Cả hai",
                                    })
                                    .show_ui(ui, |ui| {
                                        ui.selectable_value(
                                            &mut state.repeat.leap_month,
                                            LeapMonth::Regular,
                                            "Tháng thường",
                                        );
                                        ui.selectable_value(
                                            &mut state.repeat.leap_month,
                                            LeapMonth::Leap,
                                            "Tháng nhuận",
                                        );
                                        ui.selectable_value(
                                            &mut state.repeat.leap_month,
                                            LeapMonth::Both,
                                            "Cả hai",
                                        );
                                    });
                                leap_cb.response.widget_info(|| {
                                    egui::WidgetInfo::labeled(
                                        egui::Role::ComboBox,
                                        true,
                                        "Tháng nhuận",
                                    )
                                });
                            });
                            ui.horizontal(|ui| {
                                ui.label(
                                    RichText::new("Tháng thiếu (29 ngày):")
                                        .size(12.5)
                                        .color(tokens.muted),
                                );
                                let short_cb = egui::ComboBox::from_id_salt("ed_short_month_combo")
                                    .selected_text(match state.repeat.short_month {
                                        ShortMonth::Skip => "Bỏ qua tháng thiếu",
                                        ShortMonth::ClampLastDay => "Chuyển sang ngày 29",
                                    })
                                    .show_ui(ui, |ui| {
                                        ui.selectable_value(
                                            &mut state.repeat.short_month,
                                            ShortMonth::Skip,
                                            "Bỏ qua tháng thiếu",
                                        );
                                        ui.selectable_value(
                                            &mut state.repeat.short_month,
                                            ShortMonth::ClampLastDay,
                                            "Chuyển sang ngày 29",
                                        );
                                    });
                                short_cb.response.widget_info(|| {
                                    egui::WidgetInfo::labeled(
                                        egui::Role::ComboBox,
                                        true,
                                        "Quy tắc tháng thiếu",
                                    )
                                });
                            });
                            ui.horizontal(|ui| {
                                ui.label(RichText::new("Đến ngày:").size(12.5).color(tokens.muted));
                                ui.add(
                                    egui::TextEdit::singleline(&mut state.repeat.until)
                                        .desired_width(110.0)
                                        .hint_text("dd/mm/yyyy"),
                                );
                            });
                        }
                        RepeatPreset::Custom => {
                            ui.add_space(6.0);
                            ui.horizontal(|ui| {
                                ui.label("RRULE:");
                                ui.add(
                                    egui::TextEdit::singleline(&mut state.repeat.rrule)
                                        .desired_width(340.0)
                                        .hint_text("FREQ=WEEKLY;BYDAY=MO,WE,FR"),
                                );
                            });
                        }
                        RepeatPreset::Weekdays => {}
                        RepeatPreset::Daily
                        | RepeatPreset::Weekly
                        | RepeatPreset::Monthly
                        | RepeatPreset::Yearly => {
                            ui.add_space(6.0);
                            ui.horizontal(|ui| {
                                let int_lbl = ui.label("Mỗi");
                                ui.add(
                                    egui::DragValue::new(&mut state.repeat.interval).range(1..=99),
                                )
                                .labelled_by(int_lbl.id);
                                ui.label(match state.repeat.preset {
                                    RepeatPreset::Daily => "ngày",
                                    RepeatPreset::Weekly => "tuần",
                                    RepeatPreset::Monthly => "tháng",
                                    RepeatPreset::Yearly => "năm",
                                    _ => "",
                                });
                                ui.add_space(12.0);
                                ui.label(RichText::new("Đến ngày:").size(12.5).color(tokens.muted));
                                ui.add(
                                    egui::TextEdit::singleline(&mut state.repeat.until)
                                        .desired_width(110.0)
                                        .hint_text("dd/mm/yyyy"),
                                );
                            });
                        }
                    }

                    ui.add_space(8.0);

                    // Reminders
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("Nhắc nhở:").size(13.0).color(tokens.muted));
                        if ui.button("+ Thêm nhắc nhở").clicked() {
                            state.reminders.push(Reminder {
                                channel: ReminderChannel::InApp,
                                minutes_before: 10,
                            });
                        }
                    });
                    let mut remove_idx = None;
                    for (idx, rem) in state.reminders.iter_mut().enumerate() {
                        ui.horizontal(|ui| {
                            ui.add_space(12.0);
                            let chan_cb = egui::ComboBox::from_id_salt(("rem_chan", idx))
                                .selected_text(match rem.channel {
                                    ReminderChannel::InApp => "Trong ứng dụng",
                                    ReminderChannel::Email => "Email",
                                })
                                .show_ui(ui, |ui| {
                                    ui.selectable_value(
                                        &mut rem.channel,
                                        ReminderChannel::InApp,
                                        "Trong ứng dụng",
                                    );
                                    ui.selectable_value(
                                        &mut rem.channel,
                                        ReminderChannel::Email,
                                        "Email",
                                    );
                                });
                            chan_cb.response.widget_info(|| {
                                egui::WidgetInfo::labeled(egui::Role::ComboBox, true, "Kênh nhắc")
                            });
                            let min_cb = egui::ComboBox::from_id_salt(("rem_min", idx))
                                .selected_text(format_reminder_minutes(rem.minutes_before))
                                .show_ui(ui, |ui| {
                                    for m in [5, 10, 15, 30, 60, 1440] {
                                        ui.selectable_value(
                                            &mut rem.minutes_before,
                                            m,
                                            format_reminder_minutes(m),
                                        );
                                    }
                                });
                            min_cb.response.widget_info(|| {
                                egui::WidgetInfo::labeled(
                                    egui::Role::ComboBox,
                                    true,
                                    "Thời gian nhắc",
                                )
                            });
                            if ui.button("×").clicked() {
                                remove_idx = Some(idx);
                            }
                        });
                    }
                    if let Some(idx) = remove_idx {
                        state.reminders.remove(idx);
                    }

                    ui.add_space(8.0);

                    // Location
                    ui.label(RichText::new("Địa điểm").size(12.5).color(tokens.muted));
                    ui.add(
                        egui::TextEdit::singleline(&mut state.location)
                            .hint_text("Thêm phòng hoặc địa điểm")
                            .desired_width(480.0),
                    );

                    ui.add_space(8.0);

                    // Description
                    ui.label(RichText::new("Mô tả").size(12.5).color(tokens.muted));
                    ui.add(
                        egui::TextEdit::multiline(&mut state.description)
                            .hint_text("Thêm ghi chú hoặc liên kết cuộc họp")
                            .desired_width(480.0)
                            .desired_rows(3),
                    );
                });

            ui.add_space(12.0);
            ui.horizontal(|ui| {
                if state.editing_event_id.is_some()
                    && ui
                        .add(
                            egui::Button::new(RichText::new("Xóa").size(13.5).color(tokens.now))
                                .fill(tokens.surface)
                                .stroke(Stroke::new(1.0, tokens.line))
                                .corner_radius(CornerRadius::same(18))
                                .min_size(vec2(72.0, 34.0)),
                        )
                        .clicked()
                {
                    action = EventEditorAction::Delete;
                }

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let save_btn =
                        egui::Button::new(RichText::new("Lưu").size(13.5).color(tokens.accent_ink))
                            .fill(tokens.accent)
                            .stroke(Stroke::NONE)
                            .corner_radius(CornerRadius::same(18))
                            .min_size(vec2(80.0, 34.0));
                    if ui.add(save_btn).clicked() {
                        match state.build_event_input() {
                            Ok(input) => {
                                state.error = None;
                                action = EventEditorAction::Save(Box::new(input));
                            }
                            Err(msg) => {
                                state.error = Some(msg);
                            }
                        }
                    }

                    ui.add_space(6.0);
                    let cancel_btn =
                        egui::Button::new(RichText::new("Hủy").size(13.5).color(tokens.ink))
                            .fill(Color32::TRANSPARENT)
                            .stroke(Stroke::new(1.0, tokens.line))
                            .corner_radius(CornerRadius::same(18))
                            .min_size(vec2(72.0, 34.0));
                    if ui.add(cancel_btn).clicked() {
                        action = EventEditorAction::Cancel;
                    }
                });
            });
        });

    if matches!(action, EventEditorAction::None) && ctx.input(|i| i.key_pressed(Key::Escape)) {
        action = EventEditorAction::Cancel;
    }

    action
}

fn format_reminder_minutes(mins: i64) -> String {
    match mins {
        60 => "1 giờ trước".to_string(),
        1440 => "1 ngày trước".to_string(),
        m => format!("{m} phút trước"),
    }
}

fn parse_date_flexible(raw: &str) -> Option<NaiveDate> {
    NaiveDate::parse_from_str(raw, "%d/%m/%Y")
        .or_else(|_| NaiveDate::parse_from_str(raw, "%Y-%m-%d"))
        .ok()
}

fn parse_rfc3339_or_naive(raw: &str) -> NaiveDateTime {
    if let Ok(dt) = DateTime::parse_from_rfc3339(raw) {
        return dt.with_timezone(&Local).naive_local();
    }
    NaiveDateTime::parse_from_str(raw, "%Y-%m-%dT%H:%M:%S")
        .unwrap_or_else(|_| Local::now().naive_local())
}

fn non_empty(s: &str) -> Option<String> {
    let t = s.trim();
    if t.is_empty() {
        None
    } else {
        Some(t.to_string())
    }
}

struct GuestOption {
    label: String,
    detail: String,
    guests: Vec<Guest>,
}

fn show_guest_picker(
    ui: &mut egui::Ui,
    tokens: &ThemeTokens,
    source: &dyn CalendarSource,
    own_email: &str,
    state: &mut EventEditorState,
) {
    ui.label(RichText::new("Khách mời").size(12.5).color(tokens.muted));
    if !state.guests.is_empty() {
        ui.horizontal_wrapped(|ui| {
            let mut remove_email: Option<String> = None;
            for g in &state.guests {
                let display = g.name.as_deref().unwrap_or(&g.email);
                Frame::new()
                    .fill(tokens.field)
                    .stroke(Stroke::new(1.0, tokens.line))
                    .corner_radius(CornerRadius::same(12))
                    .inner_margin(Margin::symmetric(8, 3))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.label(RichText::new(display).size(12.5).color(tokens.ink))
                                .on_hover_text(&g.email);
                            let rm = ui.add(
                                egui::Button::new(
                                    RichText::new("×").size(12.5).color(tokens.muted),
                                )
                                .fill(Color32::TRANSPARENT)
                                .stroke(Stroke::NONE)
                                .min_size(vec2(18.0, 18.0)),
                            );
                            let rm = rm.on_hover_text(format!("Bỏ {display}"));
                            if rm.clicked() {
                                remove_email = Some(g.email.clone());
                            }
                        });
                    });
            }
            if let Some(email) = remove_email {
                state
                    .guests
                    .retain(|g| !g.email.eq_ignore_ascii_case(&email));
            }
        });
        ui.add_space(4.0);
    }

    let query_resp = ui.add(
        egui::TextEdit::singleline(&mut state.guest_query)
            .hint_text("Thêm khách (tên không dấu, email, nhóm)…")
            .desired_width(480.0),
    );
    query_resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::TextInput, true, "Thêm khách"));

    let q = state.guest_query.trim();
    if q.is_empty() {
        return;
    }

    let already_taken = |email: &str| -> bool {
        (!own_email.is_empty() && email.eq_ignore_ascii_case(own_email))
            || state
                .guests
                .iter()
                .any(|g| g.email.eq_ignore_ascii_case(email))
    };

    let people: &[User] = source.directory_people();
    let mut options: Vec<GuestOption> = Vec::new();

    for grp in source.directory_groups() {
        if matches_vi(q, &[&grp.name]) {
            let members: Vec<Guest> = people
                .iter()
                .filter(|p| grp.member_ids.contains(&p.id) && !already_taken(&p.email))
                .map(|p| Guest {
                    email: p.email.clone(),
                    name: Some(p.name.clone()),
                })
                .collect();
            if !members.is_empty() {
                options.push(GuestOption {
                    label: grp.name.clone(),
                    detail: format!("Nhóm · {} thành viên", members.len()),
                    guests: members,
                });
            }
        }
    }

    for dept in source.directory_departments() {
        if matches_vi(q, &[&dept.name]) {
            let members: Vec<Guest> = people
                .iter()
                .filter(|p| {
                    p.department_id.as_deref() == Some(dept.id.as_str()) && !already_taken(&p.email)
                })
                .map(|p| Guest {
                    email: p.email.clone(),
                    name: Some(p.name.clone()),
                })
                .collect();
            if !members.is_empty() {
                options.push(GuestOption {
                    label: dept.name.clone(),
                    detail: format!("Phòng ban · {} thành viên", members.len()),
                    guests: members,
                });
            }
        }
    }

    let mut matched_people: Vec<&User> = people
        .iter()
        .filter(|p| !already_taken(&p.email) && matches_vi(q, &[&p.name, &p.email]))
        .collect();
    matched_people.sort_by(|a, b| {
        crate::people::compare_vietnamese_name(&a.name, &b.name).then_with(|| a.id.cmp(&b.id))
    });
    for p in matched_people {
        options.push(GuestOption {
            label: p.name.clone(),
            detail: p.email.clone(),
            guests: vec![Guest {
                email: p.email.clone(),
                name: Some(p.name.clone()),
            }],
        });
    }

    let mut matched_contacts: Vec<&vietcal_client::Contact> = source
        .contacts()
        .iter()
        .filter(|c| {
            !already_taken(&c.email)
                && !people
                    .iter()
                    .any(|p| p.email.eq_ignore_ascii_case(&c.email))
                && matches_vi(q, &[&c.name, &c.email])
        })
        .collect();
    matched_contacts.sort_by(|a, b| {
        crate::people::compare_vietnamese_name(&a.name, &b.name).then_with(|| a.email.cmp(&b.email))
    });
    for c in matched_contacts {
        options.push(GuestOption {
            label: c.name.clone(),
            detail: format!("Danh bạ · {}", c.email),
            guests: vec![Guest {
                email: c.email.clone(),
                name: Some(c.name.clone()),
            }],
        });
    }

    if q.contains('@') && q.contains('.') && !already_taken(q) {
        let email = q.to_lowercase();
        let dup = options
            .iter()
            .any(|o| o.guests.len() == 1 && o.guests[0].email.eq_ignore_ascii_case(&email));
        if !dup {
            options.push(GuestOption {
                label: format!("Mời \"{email}\""),
                detail: "Email ngoài danh bạ".to_string(),
                guests: vec![Guest { email, name: None }],
            });
        }
    }

    options.truncate(7);
    if !options.is_empty() {
        Frame::new()
            .fill(tokens.surface)
            .stroke(Stroke::new(1.0, tokens.line))
            .corner_radius(CornerRadius::same(6))
            .inner_margin(Margin::symmetric(6, 4))
            .show(ui, |ui| {
                ui.set_width(468.0);
                for opt in &options {
                    let text = format!("{} · {}", opt.label, opt.detail);
                    let btn = egui::Button::new(RichText::new(text).size(12.5).color(tokens.ink))
                        .fill(Color32::TRANSPARENT)
                        .stroke(Stroke::NONE)
                        .min_size(vec2(460.0, 26.0));
                    if ui.add(btn).clicked() {
                        for g in &opt.guests {
                            if !state
                                .guests
                                .iter()
                                .any(|ex| ex.email.eq_ignore_ascii_case(&g.email))
                                && (own_email.is_empty()
                                    || !g.email.eq_ignore_ascii_case(own_email))
                            {
                                state.guests.push(g.clone());
                            }
                        }
                        state.guest_query.clear();
                    }
                }
            });
    }
}

fn show_slot_suggestions(
    ctx: &egui::Context,
    ui: &mut egui::Ui,
    tokens: &ThemeTokens,
    source: &mut dyn CalendarSource,
    state: &mut EventEditorState,
) {
    if state.suggestions_loading
        && let Some(res) = source.take_suggestions()
    {
        state.suggestions_loading = false;
        match res {
            Ok(slots) => {
                state.suggestions = slots;
                state.suggestions_error = None;
            }
            Err(err) => {
                state.suggestions_error = Some(err);
            }
        }
    }

    ui.horizontal(|ui| {
        let label = if state.suggestions_open {
            "Ẩn gợi ý giờ chung"
        } else {
            "Tìm giờ chung"
        };
        let btn = egui::Button::new(RichText::new(label).size(12.5).color(tokens.accent))
            .fill(tokens.accent_soft)
            .stroke(Stroke::NONE)
            .corner_radius(CornerRadius::same(6));
        if ui.add(btn).clicked() {
            state.suggestions_open = !state.suggestions_open;
            if state.suggestions_open {
                trigger_suggestions(ctx, source, state);
            }
        }
        if state.suggestions_open && ui.button("Làm mới gợi ý").clicked() {
            trigger_suggestions(ctx, source, state);
        }
    });

    if !state.suggestions_open {
        return;
    }

    if state.suggestions_loading {
        ui.label(
            RichText::new("Đang tìm khung giờ trống chung…")
                .size(12.0)
                .color(tokens.muted),
        );
    } else if let Some(err) = &state.suggestions_error {
        ui.label(RichText::new(err).size(12.0).color(tokens.now));
    } else if state.suggestions.is_empty() {
        ui.label(
            RichText::new("Không tìm thấy khung giờ trống phù hợp.")
                .size(12.0)
                .color(tokens.muted),
        );
    } else {
        ui.horizontal_wrapped(|ui| {
            for slot in state.suggestions.iter().take(6) {
                let s_dt = parse_rfc3339_or_naive(&slot.start);
                let e_dt = parse_rfc3339_or_naive(&slot.end);
                let label = format!(
                    "{} · {:02}:{:02}–{:02}:{:02}",
                    format_dd_mm_yyyy(s_dt.date()),
                    s_dt.hour(),
                    s_dt.minute(),
                    e_dt.hour(),
                    e_dt.minute(),
                );
                let btn = egui::Button::new(RichText::new(&label).size(12.0).color(tokens.ink))
                    .fill(tokens.field)
                    .stroke(Stroke::new(1.0, tokens.line))
                    .corner_radius(CornerRadius::same(12));
                if ui.add(btn).clicked() {
                    state.all_day = false;
                    state.start_date = s_dt.date().format("%d/%m/%Y").to_string();
                    state.start_time = s_dt.format("%H:%M").to_string();
                    state.end_date = e_dt.date().format("%d/%m/%Y").to_string();
                    state.end_time = e_dt.format("%H:%M").to_string();
                }
            }
        });
    }
}

fn trigger_suggestions(
    ctx: &egui::Context,
    source: &mut dyn CalendarSource,
    state: &mut EventEditorState,
) {
    let base_date =
        parse_date_flexible(state.start_date.trim()).unwrap_or_else(|| Local::now().date_naive());
    let s_time = NaiveTime::parse_from_str(state.start_time.trim(), "%H:%M")
        .unwrap_or_else(|_| NaiveTime::from_hms_opt(9, 0, 0).unwrap());
    let e_time = NaiveTime::parse_from_str(state.end_time.trim(), "%H:%M")
        .unwrap_or_else(|_| NaiveTime::from_hms_opt(10, 0, 0).unwrap());
    let duration_minutes = (e_time - s_time).num_minutes().clamp(15, 480);

    let people = source.directory_people();
    let user_ids: Vec<String> = state
        .guests
        .iter()
        .filter_map(|g| {
            people
                .iter()
                .find(|p| p.email.eq_ignore_ascii_case(&g.email))
                .map(|p| p.id.clone())
        })
        .collect();
    let range = Range {
        start: format_local_rfc3339(base_date.and_hms_opt(0, 0, 0).unwrap()),
        end: format_local_rfc3339(
            (base_date + Duration::days(3))
                .and_hms_opt(23, 59, 0)
                .unwrap(),
        ),
    };
    state.suggestions_loading = true;
    state.suggestions_error = None;
    source.fetch_suggestions(
        AvailabilityInput {
            user_ids,
            resource_ids: state.resource_ids.clone(),
            range,
            duration_minutes,
        },
        ctx,
    );
}

fn show_room_picker(
    ctx: &egui::Context,
    ui: &mut egui::Ui,
    tokens: &ThemeTokens,
    source: &mut dyn CalendarSource,
    state: &mut EventEditorState,
) {
    let resources: Vec<Resource> = source.resources().to_vec();
    if resources.is_empty() {
        return;
    }

    // Trigger availability check when time/date changes while rooms are selected or picker is open.
    let check_tag = "editor_rooms";
    if let Some(Ok(busy_list)) = source.take_availability(check_tag) {
        state.room_conflicts.clear();
        if let Some((ev_start, ev_end)) = editor_time_bounds(state) {
            for b in busy_list {
                let mut overlap_count = 0usize;
                for iv in &b.intervals {
                    let s = parse_rfc3339_or_naive(&iv.start);
                    let e = parse_rfc3339_or_naive(&iv.end);
                    if s < ev_end && e > ev_start {
                        // Exclude the event's own held reservation when editing at same slot.
                        let is_self_held = state.original_event.as_ref().is_some_and(|orig| {
                            orig.resource_ids.contains(&b.subject_id)
                                && matches!(
                                    &orig.when,
                                    ApiWhen::Timed(t)
                                        if parse_rfc3339_or_naive(&t.start) == s
                                            && parse_rfc3339_or_naive(&t.end) == e
                                )
                        });
                        if !is_self_held {
                            overlap_count += 1;
                        }
                    }
                }
                if overlap_count > 0 {
                    state
                        .room_conflicts
                        .insert(b.subject_id, "Trùng lịch".to_string());
                }
            }
        }
    }

    let wanted = state.room_picker_open || !state.resource_ids.is_empty();
    let check_key = format!(
        "{}|{}|{}|{}|{}|{}",
        state.all_day, state.start_date, state.start_time, state.end_date, state.end_time, wanted
    );
    if wanted
        && state.room_check_key != check_key
        && let Some((ev_start, ev_end)) = editor_time_bounds(state)
    {
        state.room_check_key = check_key;
        source.check_availability(
            AvailabilityInput {
                user_ids: Vec::new(),
                resource_ids: resources.iter().map(|r| r.id.clone()).collect(),
                range: Range {
                    start: format_local_rfc3339(ev_start),
                    end: format_local_rfc3339(ev_end),
                },
                duration_minutes: 1,
            },
            check_tag.to_string(),
            ctx,
        );
    }

    ui.horizontal(|ui| {
        ui.label(
            RichText::new("Phòng & thiết bị")
                .size(12.5)
                .color(tokens.muted),
        );
        let toggle_label = if state.room_picker_open {
            "Ẩn danh sách phòng"
        } else {
            "+ Chọn phòng"
        };
        if ui
            .add(
                egui::Button::new(RichText::new(toggle_label).size(12.5).color(tokens.accent))
                    .fill(Color32::TRANSPARENT)
                    .stroke(Stroke::NONE),
            )
            .clicked()
        {
            state.room_picker_open = !state.room_picker_open;
        }
    });

    if !state.resource_ids.is_empty() {
        ui.horizontal_wrapped(|ui| {
            let mut rm_id: Option<String> = None;
            for rid in &state.resource_ids {
                if let Some(res) = resources.iter().find(|r| r.id == *rid) {
                    let has_conflict = state.room_conflicts.contains_key(rid);
                    Frame::new()
                        .fill(if has_conflict {
                            tokens.now.linear_multiply(0.12)
                        } else {
                            tokens.field
                        })
                        .stroke(Stroke::new(
                            1.0,
                            if has_conflict {
                                tokens.now
                            } else {
                                tokens.line
                            },
                        ))
                        .corner_radius(CornerRadius::same(12))
                        .inner_margin(Margin::symmetric(8, 3))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                let label = if has_conflict {
                                    format!("{} (Trùng lịch)", res.name)
                                } else {
                                    res.name.clone()
                                };
                                ui.label(RichText::new(label).size(12.5).color(if has_conflict {
                                    tokens.now
                                } else {
                                    tokens.ink
                                }));
                                if ui
                                    .add(
                                        egui::Button::new(
                                            RichText::new("×").size(12.5).color(tokens.muted),
                                        )
                                        .fill(Color32::TRANSPARENT)
                                        .stroke(Stroke::NONE)
                                        .min_size(vec2(18.0, 18.0)),
                                    )
                                    .on_hover_text(format!("Bỏ {}", res.name))
                                    .clicked()
                                {
                                    rm_id = Some(rid.clone());
                                }
                            });
                        });
                }
            }
            if let Some(id) = rm_id {
                state.resource_ids.retain(|r| r != &id);
            }
        });
    }

    let conflicted_names: Vec<String> = state
        .resource_ids
        .iter()
        .filter(|id| state.room_conflicts.contains_key(*id))
        .filter_map(|id| {
            resources
                .iter()
                .find(|r| r.id == *id)
                .map(|r| r.name.clone())
        })
        .collect();
    if !conflicted_names.is_empty() {
        ui.label(
            RichText::new(format!(
                "Cảnh báo trùng phòng: {} đang bận trong khung giờ này.",
                conflicted_names.join(", ")
            ))
            .size(12.5)
            .color(tokens.now),
        );
    }

    if state.room_picker_open {
        ui.add_space(4.0);
        Frame::new()
            .fill(tokens.surface)
            .stroke(Stroke::new(1.0, tokens.line))
            .corner_radius(CornerRadius::same(6))
            .inner_margin(Margin::symmetric(8, 6))
            .show(ui, |ui| {
                ui.set_width(464.0);
                let filter_resp = ui.add(
                    egui::TextEdit::singleline(&mut state.room_filter)
                        .hint_text("Lọc theo tên phòng, tầng, thiết bị…")
                        .desired_width(452.0),
                );
                filter_resp.widget_info(|| {
                    egui::WidgetInfo::labeled(egui::Role::TextInput, true, "Lọc phòng")
                });
                ui.add_space(4.0);
                for res in &resources {
                    let equip = res.equipment.join(", ");
                    if !matches_vi(&state.room_filter, &[&res.name, &res.floor, &equip]) {
                        continue;
                    }
                    let mut checked = state.resource_ids.contains(&res.id);
                    let conflict = state.room_conflicts.contains_key(&res.id);
                    let meta = format!(
                        "{} · {} chỗ{}{}",
                        res.floor,
                        res.capacity,
                        if equip.is_empty() { "" } else { " · " },
                        equip
                    );
                    ui.horizontal(|ui| {
                        if ui.checkbox(&mut checked, &res.name).changed() {
                            if checked {
                                if !state.resource_ids.contains(&res.id) {
                                    state.resource_ids.push(res.id.clone());
                                }
                            } else {
                                state.resource_ids.retain(|id| id != &res.id);
                            }
                        }
                        if conflict {
                            ui.label(RichText::new("Đang bận").size(11.5).color(tokens.now));
                        }
                        ui.label(RichText::new(meta).size(11.5).color(tokens.faint));
                    });
                }
            });
    }
}

fn editor_time_bounds(state: &EventEditorState) -> Option<(NaiveDateTime, NaiveDateTime)> {
    let sd = parse_date_flexible(state.start_date.trim())?;
    let ed = parse_date_flexible(state.end_date.trim())?;
    if state.all_day {
        Some((
            sd.and_hms_opt(0, 0, 0)?,
            (ed + Duration::days(1)).and_hms_opt(0, 0, 0)?,
        ))
    } else {
        let st = NaiveTime::parse_from_str(state.start_time.trim(), "%H:%M").ok()?;
        let et = NaiveTime::parse_from_str(state.end_time.trim(), "%H:%M").ok()?;
        let s = NaiveDateTime::new(sd, st);
        let e = NaiveDateTime::new(ed, et);
        (e > s).then_some((s, e))
    }
}

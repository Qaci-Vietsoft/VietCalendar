use crate::data::{Calendar, EffectiveRole, format_local_rfc3339};
use crate::lunar::solar_to_lunar;
use crate::theme::ThemeTokens;
use crate::widgets::popovers::QuickCreateState;
use chrono::{DateTime, Duration, Local, NaiveDate, NaiveDateTime, NaiveTime};
use egui::{Align2, Color32, CornerRadius, Frame, Key, Margin, RichText, ScrollArea, Stroke, vec2};
use vietcal_client::{
    AllDay as ApiAllDay, Event as ApiEvent, EventInput, EventKind as ApiEventKind, LeapMonth,
    LunarFrequency, LunarRule, Reminder, ReminderChannel, Repeat, SolarRule, Timed as ApiTimed,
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
    pub description: String,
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
            description: String::new(),
            reminders: vec![Reminder {
                channel: ReminderChannel::InApp,
                minutes_before: 10,
            }],
            repeat: RepeatForm::from_repeat(None, start_date_val),
            error: None,
            focus_requested: false,
        }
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
            description: ev.description.clone().unwrap_or_default(),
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

        Ok(EventInput {
            calendar_id: self.calendar_id.clone(),
            title,
            when,
            kind: self.kind,
            busy: self.busy,
            guests: self
                .original_event
                .as_ref()
                .map(|e| e.guests.clone())
                .unwrap_or_default(),
            resource_ids: self
                .original_event
                .as_ref()
                .map(|e| e.resource_ids.clone())
                .unwrap_or_default(),
            reminders: self.reminders.clone(),
            repeat,
            description,
            location,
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
    state: &mut EventEditorState,
) -> EventEditorAction {
    let mut action = EventEditorAction::None;
    let window_title = if state.editing_event_id.is_some() {
        "Chỉnh sửa sự kiện"
    } else {
        "Tạo sự kiện mới"
    };

    egui::Window::new(window_title)
        .collapsible(false)
        .resizable(true)
        .default_width(520.0)
        .max_height(640.0)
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
                .max_height(520.0)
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
                                let d_lbl = ui.label("Ngày ÂL:");
                                ui.add(
                                    egui::DragValue::new(&mut state.repeat.lunar_day).range(1..=30),
                                )
                                .labelled_by(d_lbl.id);
                                if state.repeat.preset == RepeatPreset::LunarYearly {
                                    let m_lbl = ui.label("Tháng ÂL:");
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

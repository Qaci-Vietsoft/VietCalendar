use crate::data::{Calendar, CalendarSource, event_to_input, format_local_rfc3339};
use crate::fonts::{font_bold, font_medium};
use crate::local::{
    GUEST_CALENDAR_REQUIRED, GUEST_EMAIL_INVALID, ProviderKind, add_typed_guest, calendar_kind,
};
use crate::lunar::solar_to_lunar;
use crate::org::{OrgPerson, SubjectAvailability};
use crate::people::matches_vi;
use crate::theme::{ThemeTokens, ds};
use crate::views::{format_dd_mm_yyyy, weekday_full_vi};
use crate::widgets::popovers::QuickCreateState;
use crate::widgets::vs::{
    VsButtonVariant, VsTone, vs_badge, vs_button, vs_dialog_frame, vs_message,
};
use chrono::{DateTime, Datelike, Duration, Local, NaiveDate, NaiveDateTime, NaiveTime, Timelike};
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

#[derive(Debug, Clone, PartialEq)]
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

#[derive(Debug, Clone, PartialEq)]
struct Opened {
    time: [String; 4],
    all_day: bool,
    timezone: String,
    repeat: RepeatForm,
}

#[derive(Debug, Clone)]
pub struct EventEditorState {
    /// Sign-in prompts are shown only when a server is configured.
    pub server_configured: bool,
    /// Company directory search for the guest field: last query and when to send it.
    directory_query: String,
    directory_due: Option<f64>,
    pub phrase_preview: bool,
    pub meeting_with_name: Option<String>,
    pub editing_event_id: Option<String>,
    pub instance_key: Option<String>,
    pub had_repeat_originally: bool,
    pub original_event: Option<ApiEvent>,
    /// Start date of the event or occurrence that was opened.
    pub opened_date: Option<NaiveDate>,
    /// The form's values when opened: an untouched time or rule is saved as it was.
    opened: Option<Opened>,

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
    last_suggestion_input: Option<AvailabilityInput>,
    pub suggestions_loading: bool,
    pub suggestions_error: Option<String>,
    pub guest_availability: HashMap<String, SubjectAvailability>,
    pub guest_avail_key: String,
    pub reminders: Vec<Reminder>,
    pub repeat: RepeatForm,
    pub error: Option<String>,
    pub focus_requested: bool,
}

impl EventEditorState {
    pub fn from_quick_create(qc: &QuickCreateState) -> Self {
        let mut editor = Self::in_grid_time(qc);
        editor.timezone = computer_zone(editor.start_date.as_str());
        editor.grid_time_to_zone();
        editor
    }

    /// Re-express date and time typed or picked on the grid in the selected zone.
    fn grid_time_to_zone(&mut self) {
        if self.all_day {
            return;
        }
        let Some((start, end)) = form_bounds(self) else {
            return;
        };
        let shift = |wall: NaiveDateTime| parse_zoned(&format_local_rfc3339(wall), &self.timezone);
        let (start, end) = (shift(start), shift(end));
        self.start_date = start.format("%d/%m/%Y").to_string();
        self.start_time = start.format("%H:%M").to_string();
        self.end_date = end.format("%d/%m/%Y").to_string();
        self.end_time = end.format("%H:%M").to_string();
    }

    fn in_grid_time(qc: &QuickCreateState) -> Self {
        let start_date_val = qc.day;
        let end_date_val = if qc.end_min >= 24 * 60 {
            qc.day + Duration::days(1)
        } else {
            qc.day
        };
        let end_rem = qc.end_min % (24 * 60);
        Self {
            phrase_preview: false,
            meeting_with_name: None,
            editing_event_id: None,
            instance_key: None,
            had_repeat_originally: false,
            original_event: None,
            opened_date: None,
            opened: None,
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
            guests: qc.guests.clone(),
            guest_query: qc.guest_input.clone(),
            resource_ids: Vec::new(),
            room_picker_open: false,
            room_filter: String::new(),
            room_conflicts: HashMap::new(),
            room_check_key: String::new(),
            server_configured: false,
            directory_query: String::new(),
            directory_due: None,
            suggestions_open: qc.open_find_time,
            suggestions: Vec::new(),
            last_suggestion_input: None,
            suggestions_loading: false,
            suggestions_error: None,
            guest_availability: HashMap::new(),
            guest_avail_key: String::new(),
            reminders: vec![Reminder {
                channel: ReminderChannel::InApp,
                minutes_before: 10,
            }],
            repeat: RepeatForm::from_repeat(None, start_date_val),
            error: None,
            focus_requested: false,
        }
    }

    /// Prefilled meeting draft launched from `Họp với…` on a sidebar search result.
    pub fn for_meeting_with(
        person: &OrgPerson,
        day: NaiveDate,
        default_calendar_id: String,
    ) -> Self {
        let mut qc = QuickCreateState::new(
            day,
            10 * 60,
            10 * 60 + 30,
            egui::Rect::NOTHING,
            default_calendar_id,
        );
        qc.title = format!("Họp với {}", person.name);
        qc.guests = vec![Guest {
            email: person.email.clone(),
            name: Some(person.name.clone()),
        }];
        qc.open_find_time = true;
        let mut ed = Self::from_quick_create(&qc);
        ed.meeting_with_name = Some(person.name.clone());
        ed
    }

    pub fn from_phrase(qc: &QuickCreateState, draft: vietcal_core::quick_create::Draft) -> Self {
        use vietcal_core::quick_create::DraftRepeat;

        let mut editor = Self::in_grid_time(qc);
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
        // Lunar rules are only kept in Vietnam time.
        editor.timezone = if editor.repeat.preset == RepeatPreset::LunarYearly {
            "Asia/Ho_Chi_Minh".to_string()
        } else {
            computer_zone(editor.start_date.as_str())
        };
        editor.grid_time_to_zone();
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
                let s_dt = parse_zoned(&t.start, &t.timezone);
                let e_dt = parse_zoned(&t.end, &t.timezone);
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
        let mut editor = Self {
            phrase_preview: false,
            meeting_with_name: None,
            editing_event_id: Some(ev.id.clone()),
            instance_key,
            had_repeat_originally: ev.repeat.is_some(),
            original_event: Some(ev.clone()),
            opened_date: Some(s_date),
            opened: None,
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
            server_configured: false,
            directory_query: String::new(),
            directory_due: None,
            suggestions_open: false,
            suggestions: Vec::new(),
            last_suggestion_input: None,
            suggestions_loading: false,
            suggestions_error: None,
            guest_availability: HashMap::new(),
            guest_avail_key: String::new(),
            reminders: ev.reminders.clone(),
            repeat: RepeatForm::from_repeat(ev.repeat.as_ref(), s_date),
            error: None,
            focus_requested: false,
        };
        editor.opened = Some(editor.snapshot());
        editor
    }

    fn snapshot(&self) -> Opened {
        Opened {
            time: [
                self.start_date.clone(),
                self.start_time.clone(),
                self.end_date.clone(),
                self.end_time.clone(),
            ],
            all_day: self.all_day,
            timezone: self.timezone.clone(),
            repeat: self.repeat.clone(),
        }
    }

    /// A guest of a meeting can only change their own reminders.
    fn guest_changes(&self, input: EventInput) -> Result<EventInput, String> {
        let Some(original) = &self.original_event else {
            return Ok(input);
        };
        let mut untouched = Self::from_event(original, None).build_event_input()?;
        untouched.reminders.clone_from(&input.reminders);
        if untouched != input {
            return Err("Bạn là khách mời nên chỉ đổi được nhắc nhở.".to_string());
        }
        Ok(EventInput {
            reminders: input.reminders,
            ..event_to_input(original)
        })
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

        if [s_date, e_date]
            .iter()
            .any(|date| !(1900..=2099).contains(&date.year()))
        {
            return Err("Năm phải từ 1900 đến 2099, ví dụ 22/12/2026.".to_string());
        }

        let now = self.snapshot();
        let kept = self
            .original_event
            .as_ref()
            .zip(self.opened.as_ref())
            .filter(|(_, opened)| {
                opened.time == now.time
                    && opened.all_day == now.all_day
                    && opened.timezone == now.timezone
            })
            .map(|(event, _)| event.when.clone());

        let when = if let Some(when) = kept {
            when
        } else if self.all_day {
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
            let (start, end) = (
                format_zoned(s_dt, &self.timezone),
                format_zoned(e_dt, &self.timezone),
            );
            // A clock change can put two different wall times on the same instant.
            if DateTime::parse_from_rfc3339(&end).ok() <= DateTime::parse_from_rfc3339(&start).ok()
            {
                return Err("Thời gian kết thúc phải sau thời gian bắt đầu.".to_string());
            }
            ApiWhen::Timed(ApiTimed {
                start,
                end,
                timezone: self.timezone.clone(),
            })
        };

        // The form cannot show every part of a rule, so only rewrite one that was changed.
        let untouched = self
            .original_event
            .as_ref()
            .zip(self.opened.as_ref())
            .filter(|(_, opened)| opened.repeat == now.repeat && opened.all_day == now.all_day);
        let repeat = match untouched {
            Some((event, _)) => event.repeat.clone(),
            None => self.repeat.to_repeat(self.all_day)?,
        };
        if matches!(repeat, Some(Repeat::LunarRule(_)))
            && !self.all_day
            && self.timezone != "Asia/Ho_Chi_Minh"
        {
            return Err(
                "Sự kiện lặp theo âm lịch có giờ phải dùng múi giờ Asia/Ho_Chi_Minh.".to_string(),
            );
        }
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
    groups: &[crate::local::AccountGroup],
    source: &mut dyn CalendarSource,
    own_email: &str,
    state: &mut EventEditorState,
) -> EventEditorAction {
    let mut action = EventEditorAction::None;
    let window_title = if state.editing_event_id.is_some() {
        "Chỉnh sửa sự kiện".to_string()
    } else if let Some(name) = &state.meeting_with_name {
        format!("Họp với {name}")
    } else if state.phrase_preview {
        "Xem trước sự kiện".to_string()
    } else {
        "Tạo sự kiện mới".to_string()
    };

    egui::Window::new(window_title)
        .collapsible(false)
        .resizable(true)
        .default_size(vec2(580.0, 680.0))
        .max_height(740.0)
        .anchor(Align2::CENTER_CENTER, [0.0, 0.0])
        .frame(vs_dialog_frame(tokens))
        .show(ctx, |ui| {
            ScrollArea::vertical()
                .id_salt("event_editor_scroll")
                .auto_shrink([false, false])
                .max_height(if state.error.is_some() { 550.0 } else { 610.0 })
                .show(ui, |ui| {
                    ui.set_width(536.0);

                    // Title
                    let title_resp = ui.add(
                        egui::TextEdit::singleline(&mut state.title)
                            .hint_text("Thêm tiêu đề")
                            .desired_width(488.0)
                            .min_size(vec2(488.0, 40.0))
                            .font(font_bold(ds::TEXT_H3)),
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
                                .desired_width(114.0)
                                .hint_text("dd/mm/yyyy"),
                        );
                        if !state.all_day {
                            ui.add(
                                egui::TextEdit::singleline(&mut state.start_time)
                                    .desired_width(68.0)
                                    .hint_text("HH:MM"),
                            );
                        }
                        ui.add_space(6.0);
                        ui.label(RichText::new("Kết thúc:").size(13.0).color(tokens.muted));
                        ui.add(
                            egui::TextEdit::singleline(&mut state.end_date)
                                .desired_width(114.0)
                                .hint_text("dd/mm/yyyy"),
                        );
                        if !state.all_day {
                            ui.add(
                                egui::TextEdit::singleline(&mut state.end_time)
                                    .desired_width(68.0)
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

                    // Calendar (grouped by account; read-only calendars cannot be chosen)
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("Lịch:").size(13.0).color(tokens.muted));
                        let cal_cb = crate::widgets::accounts::calendar_picker(
                            ui,
                            tokens,
                            "ed_cal_combo",
                            groups,
                            calendars,
                            &mut state.calendar_id,
                            260.0,
                        );
                        cal_cb.widget_info(|| {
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
                    let can_invite = calendar_kind(groups, &state.calendar_id).supports_guests();
                    show_guest_picker(ui, tokens, source, own_email, state, can_invite);
                    if !can_invite && state.server_configured && !source.collaboration_enabled() {
                        ui.add_space(4.0);
                        ui.label(
                            RichText::new("Đăng nhập V-Eco để gửi lời mời.")
                                .size(11.5)
                                .color(tokens.muted_fg),
                        );
                    }

                    ui.add_space(8.0);

                    // Scheduling assistant ("Tìm giờ chung" with per-guest comparison)
                    show_slot_suggestions(ctx, ui, tokens, source, state);

                    ui.add_space(8.0);

                    // Rooms / resources booking — separate from free-text location
                    if crate::org::SERVER_DIRECTORY_ENABLED {
                        show_room_picker(ctx, ui, tokens, source, state);
                        ui.add_space(8.0);
                    }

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
                                    if matches!(
                                        calendar_kind(groups, &state.calendar_id),
                                        ProviderKind::Google | ProviderKind::FEco
                                    ) {
                                        ui.selectable_value(
                                            &mut rem.channel,
                                            ReminderChannel::Email,
                                            "Email",
                                        );
                                    }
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

                    // Location (free-text address/place, separate from room booking)
                    ui.label(RichText::new("Địa điểm").size(12.5).color(tokens.muted));
                    ui.add(
                        egui::TextEdit::singleline(&mut state.location)
                            .hint_text("Thêm địa điểm (tùy chọn)")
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

            // Outside the scroll area, so it is seen wherever the form is scrolled.
            if let Some(err) = &state.error {
                ui.add_space(10.0);
                vs_message(ui, tokens, VsTone::Error, err, |_| {});
            }

            ui.add_space(14.0);
            ui.horizontal(|ui| {
                if state.editing_event_id.is_some()
                    && vs_button(
                        ui,
                        tokens,
                        "Xóa",
                        VsButtonVariant::DangerOutline,
                        80.0,
                        true,
                    )
                    .clicked()
                {
                    action = EventEditorAction::Delete;
                }

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let can_invite = calendar_kind(groups, &state.calendar_id).supports_guests();
                    let has_guest_draft =
                        !state.guests.is_empty() || !state.guest_query.trim().is_empty();
                    let is_invite = can_invite
                        && state.editing_event_id.is_none()
                        && (!state.guests.is_empty() || state.meeting_with_name.is_some());
                    let save_label = if is_invite {
                        "Lưu và gửi lời mời"
                    } else {
                        "Lưu"
                    };
                    let save_w = if is_invite { 164.0 } else { 92.0 };
                    if ui
                        .add_enabled_ui(can_invite || !has_guest_draft, |ui| {
                            vs_button(
                                ui,
                                tokens,
                                save_label,
                                VsButtonVariant::Primary,
                                save_w,
                                true,
                            )
                        })
                        .inner
                        .clicked()
                    {
                        let input = if can_invite
                            && !add_typed_guest(&mut state.guests, &mut state.guest_query)
                        {
                            Err(GUEST_EMAIL_INVALID.to_string())
                        } else {
                            state.build_event_input().and_then(|input| {
                                let invited = state.editing_event_id.as_deref().is_some_and(|id| {
                                    let key = state.instance_key.as_deref().unwrap_or_default();
                                    source
                                        .provider_meeting(id, key)
                                        .is_some_and(|meeting| !meeting.editable)
                                });
                                if invited {
                                    state.guest_changes(input)
                                } else {
                                    Ok(input)
                                }
                            })
                        };
                        match input {
                            Ok(input) => {
                                state.error = None;
                                // A no-op save must not split a meeting and send new invitations.
                                action = if state.had_repeat_originally
                                    && !input.guests.is_empty()
                                    && state
                                        .original_event
                                        .as_ref()
                                        .is_some_and(|event| event_to_input(event) == input)
                                {
                                    EventEditorAction::Cancel
                                } else {
                                    EventEditorAction::Save(Box::new(input))
                                };
                            }
                            Err(msg) => {
                                state.error = Some(msg);
                            }
                        }
                    }

                    ui.add_space(8.0);
                    if vs_button(ui, tokens, "Hủy", VsButtonVariant::Secondary, 80.0, true)
                        .clicked()
                    {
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

/// The zone new events start in: Vietnam's when the computer keeps Vietnam's time (or its
/// zone is unknown), else the computer's own zone, so typed times stay as typed.
pub fn computer_zone(date: &str) -> String {
    const VIETNAM: &str = "Asia/Ho_Chi_Minh";
    let wall = parse_date_flexible(date)
        .unwrap_or_else(|| Local::now().date_naive())
        .and_time(NaiveTime::MIN);
    let vietnam = format_zoned(wall, VIETNAM);
    if DateTime::parse_from_rfc3339(&vietnam).ok()
        == DateTime::parse_from_rfc3339(&format_local_rfc3339(wall)).ok()
    {
        return VIETNAM.to_string();
    }
    pick_zone(
        std::env::var("TZ").ok(),
        iana_time_zone::get_timezone().ok(),
    )
    .unwrap_or_else(|| VIETNAM.to_string())
}

/// The first usable zone name: `TZ` (also written `:Area/City` or as a zoneinfo path), then
/// the system's own setting.
fn pick_zone(tz: Option<String>, system: Option<String>) -> Option<String> {
    let tz = tz.map(|value| {
        let name = value.strip_prefix(':').unwrap_or(&value);
        name.rsplit_once("zoneinfo/")
            .map_or(name, |(_, zone)| zone)
            .to_string()
    });
    [tz, system]
        .into_iter()
        .flatten()
        .find(|zone| vietcal_core::time::zone(zone).is_ok())
}

/// The civil time of an instant in the event's zone.
fn parse_zoned(raw: &str, zone: &str) -> NaiveDateTime {
    match (
        DateTime::parse_from_rfc3339(raw),
        vietcal_core::time::zone(zone),
    ) {
        (Ok(instant), Ok(zone)) => vietcal_core::time::local(instant.timestamp_millis(), zone),
        _ => parse_rfc3339_or_naive(raw),
    }
}

/// The instant of a civil time in the event's zone, resolved as recurrence expansion does.
fn format_zoned(wall: NaiveDateTime, zone: &str) -> String {
    vietcal_core::time::zone(zone)
        .ok()
        .and_then(|zone| {
            DateTime::from_timestamp_millis(vietcal_core::time::wall(wall, zone))
                .map(|utc| utc.with_timezone(&zone).to_rfc3339())
        })
        .unwrap_or_else(|| format_local_rfc3339(wall))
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

/// Ask the linked company directories once typing pauses.
fn search_directory(ui: &egui::Ui, source: &mut dyn CalendarSource, state: &mut EventEditorState) {
    let query = state.guest_query.trim();
    let now = ui.input(|i| i.time);
    if query != state.directory_query {
        state.directory_query = query.to_string();
        state.directory_due = (!query.is_empty()).then_some(now + 0.3);
    }
    if let Some(due) = state.directory_due {
        if now >= due {
            state.directory_due = None;
            source.search_guest_directory(&state.directory_query, ui.ctx());
        } else {
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_secs_f64(due - now));
        }
    }
}

fn show_guest_picker(
    ui: &mut egui::Ui,
    tokens: &ThemeTokens,
    source: &mut dyn CalendarSource,
    own_email: &str,
    state: &mut EventEditorState,
    can_invite: bool,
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

    if !can_invite {
        ui.label(
            RichText::new(GUEST_CALENDAR_REQUIRED)
                .size(12.5)
                .color(tokens.muted),
        );
        if state.guest_query.is_empty() {
            return;
        }
    }
    let query_resp = ui.add(
        egui::TextEdit::singleline(&mut state.guest_query)
            .hint_text("Thêm khách (tên không dấu, email, nhóm)…")
            .desired_width(480.0),
    );
    query_resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::TextInput, true, "Thêm khách"));

    if can_invite {
        if query_resp.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
            state.error = (!add_typed_guest(&mut state.guests, &mut state.guest_query))
                .then(|| GUEST_EMAIL_INVALID.to_string());
        }
        search_directory(ui, source, state);
    }

    let q = state.guest_query.trim();
    if q.is_empty() || !can_invite {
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

    for person in source
        .guest_directory_groups(q)
        .into_iter()
        .filter(|group| group.source.provider.is_enabled())
        .flat_map(|group| group.people)
    {
        let listed = options
            .iter()
            .any(|o| o.guests.len() == 1 && o.guests[0].email.eq_ignore_ascii_case(&person.email));
        if !listed && !already_taken(&person.email) && matches_vi(q, &[&person.name, &person.email])
        {
            options.push(GuestOption {
                label: person.name.clone(),
                detail: person.email.clone(),
                guests: vec![Guest {
                    email: person.email,
                    name: Some(person.name),
                }],
            });
        }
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

    // Collect multi-source org_free_busy results if available
    if let Some(map) = source.org_take_free_busy() {
        for (k, v) in map {
            state.guest_availability.insert(k.to_lowercase(), v);
        }
    }

    // Collect VietCalendar server availability results for guests
    if let Some(Ok(busy_list)) = source.take_availability("editor_guests") {
        let people = source.directory_people();
        for b in busy_list {
            let email = people
                .iter()
                .find(|p| p.id == b.subject_id)
                .map(|p| p.email.to_lowercase())
                .unwrap_or_else(|| b.subject_id.to_lowercase());
            let intervals: Vec<(NaiveDateTime, NaiveDateTime)> = b
                .intervals
                .iter()
                .map(|iv| {
                    (
                        parse_rfc3339_or_naive(&iv.start),
                        parse_rfc3339_or_naive(&iv.end),
                    )
                })
                .collect();
            state
                .guest_availability
                .insert(email, SubjectAvailability::Known(intervals));
        }
    }

    let base_date =
        parse_date_flexible(state.start_date.trim()).unwrap_or_else(|| Local::now().date_naive());

    ui.horizontal(|ui| {
        let heading = format!(
            "Tìm giờ chung · {}, {:02}/{:02}",
            weekday_full_vi(base_date.weekday()),
            base_date.day(),
            base_date.month()
        );
        ui.label(
            RichText::new(heading)
                .font(font_bold(13.0))
                .color(tokens.heading),
        );
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let label = if state.suggestions_open {
                "Thu gọn"
            } else {
                "Mở tìm giờ chung"
            };
            let btn = egui::Button::new(RichText::new(label).size(12.0).color(tokens.accent))
                .fill(tokens.accent_soft)
                .stroke(Stroke::NONE)
                .corner_radius(CornerRadius::same(6));
            if ui.add(btn).clicked() {
                state.suggestions_open = !state.suggestions_open;
                if state.suggestions_open {
                    state.guest_avail_key.clear();
                    state.last_suggestion_input = None;
                }
            }
            if state.suggestions_open && ui.button("Làm mới").clicked() {
                state.guest_avail_key.clear();
                state.last_suggestion_input = None;
            }
        });
    });

    if !state.suggestions_open {
        return;
    }

    // Auto-fetch per-guest availability whenever date or guest list changes
    let guest_emails: Vec<String> = state
        .guests
        .iter()
        .map(|g| g.email.to_lowercase())
        .collect();
    let avail_key = format!("{}|{}", state.start_date, guest_emails.join(","));
    let guest_availability_changed = state.guest_avail_key != avail_key;
    if guest_availability_changed {
        state.guest_avail_key = avail_key;
        state.guest_availability.clear();
    }
    if guest_availability_changed && !guest_emails.is_empty() {
        let day_start = base_date.and_hms_opt(0, 0, 0).unwrap();
        let day_end = (base_date + Duration::days(1))
            .and_hms_opt(0, 0, 0)
            .unwrap();
        source.org_free_busy(day_start, day_end, &guest_emails, ctx);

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
        if !user_ids.is_empty() {
            source.check_availability(
                AvailabilityInput {
                    user_ids,
                    resource_ids: Vec::new(),
                    range: Range {
                        start: format_local_rfc3339(day_start),
                        end: format_local_rfc3339(day_end),
                    },
                    duration_minutes: 1,
                },
                "editor_guests".to_string(),
                ctx,
            );
        }
    }

    let input = suggestion_input(source, state, base_date);
    let needs_refresh = if source.collaboration_enabled() {
        state.last_suggestion_input.is_none()
            || (guest_availability_changed
                && !guest_emails.is_empty()
                && !state.suggestions_loading
                && state.suggestions.is_empty())
    } else {
        state.last_suggestion_input.as_ref() != Some(&input)
    };
    if needs_refresh {
        state.last_suggestion_input = Some(input.clone());
        state.suggestions.clear();
        state.suggestions_loading = true;
        state.suggestions_error = None;
        source.fetch_suggestions(input, ctx);
    }

    ui.add_space(4.0);
    // Timeline ruler bar matching docs/mockups/org/meeting.png
    let (bar_rect, _) = ui.allocate_exact_size(vec2(480.0, 28.0), egui::Sense::hover());
    ui.painter()
        .rect_filled(bar_rect, CornerRadius::same(6), tokens.info_bg);
    ui.painter().rect_filled(
        egui::Rect::from_min_max(
            bar_rect.min,
            egui::pos2(bar_rect.left() + 4.0, bar_rect.bottom()),
        ),
        CornerRadius::same(3),
        tokens.cta,
    );
    ui.painter().text(
        egui::pos2(bar_rect.left() + 14.0, bar_rect.center().y),
        Align2::LEFT_CENTER,
        "Giờ Việt Nam",
        font_medium(12.0),
        tokens.info_fg,
    );
    for (idx, hour) in ["09:00", "10:00", "11:00", "14:00", "15:00"]
        .iter()
        .enumerate()
    {
        ui.painter().text(
            egui::pos2(
                bar_rect.left() + 140.0 + idx as f32 * 64.0,
                bar_rect.center().y,
            ),
            Align2::LEFT_CENTER,
            *hour,
            font_medium(11.5),
            tokens.info_fg,
        );
    }

    // Per-guest availability comparison rows
    if state.guests.is_empty() {
        ui.add_space(4.0);
        ui.label(
            RichText::new("Thêm khách mời để so sánh lịch bận/rảnh.")
                .size(12.0)
                .color(tokens.muted_fg),
        );
    } else {
        ui.add_space(4.0);
        let overlays = source.get_overlays();
        for g in &state.guests {
            let display = g.name.as_deref().unwrap_or(&g.email);
            let email_key = g.email.to_lowercase();
            // Resolve availability: prefer explicit org_free_busy / server check, fallback to active overlays
            let avail = state
                .guest_availability
                .get(&email_key)
                .cloned()
                .or_else(|| {
                    overlays
                        .iter()
                        .find(|ov| ov.person.email.eq_ignore_ascii_case(&g.email))
                        .map(|ov| match ov.access {
                            crate::people::PersonAccess::None => SubjectAvailability::Denied,
                            crate::people::PersonAccess::Busy
                            | crate::people::PersonAccess::Details => {
                                let mut ivs: Vec<(NaiveDateTime, NaiveDateTime)> = ov
                                    .busy
                                    .iter()
                                    .copied()
                                    .filter(|(s, _)| s.date() == base_date)
                                    .collect();
                                for ev in &ov.events {
                                    if let crate::data::When::Timed { start, end } = ev.when
                                        && start.date() == base_date
                                    {
                                        ivs.push((start, end));
                                    }
                                }
                                ivs.sort_by_key(|(s, _)| *s);
                                SubjectAvailability::Known(ivs)
                            }
                        })
                });

            ui.horizontal(|ui| {
                ui.add_sized(
                    vec2(128.0, 24.0),
                    egui::Label::new(
                        RichText::new(display)
                            .font(font_medium(12.5))
                            .color(tokens.heading),
                    )
                    .truncate(),
                );
                match avail {
                    Some(SubjectAvailability::Known(intervals)) if intervals.is_empty() => {
                        vs_badge(ui, tokens, "Trống cả ngày", VsTone::Ok);
                    }
                    Some(SubjectAvailability::Known(intervals)) => {
                        ui.horizontal_wrapped(|ui| {
                            for (s, e) in intervals.iter().take(4) {
                                let label = format!(
                                    "{:02}:{:02}–{:02}:{:02} · Bận",
                                    s.hour(),
                                    s.minute(),
                                    e.hour(),
                                    e.minute()
                                );
                                Frame::new()
                                    .fill(tokens.muted_bg)
                                    .stroke(Stroke::new(1.0, tokens.border))
                                    .corner_radius(CornerRadius::same(6))
                                    .inner_margin(Margin::symmetric(8, 3))
                                    .show(ui, |ui| {
                                        ui.label(
                                            RichText::new(label)
                                                .font(font_bold(11.5))
                                                .color(tokens.heading),
                                        );
                                    });
                            }
                        });
                    }
                    Some(SubjectAvailability::Denied) => {
                        vs_badge(ui, tokens, "Không xem được lịch", VsTone::Warn);
                    }
                    Some(SubjectAvailability::Unavailable(reason)) => {
                        let resp = ui.label(
                            RichText::new("Không rõ lịch")
                                .font(font_medium(12.0))
                                .color(tokens.muted_fg),
                        );
                        if !reason.is_empty() {
                            resp.on_hover_text(reason);
                        }
                    }
                    None => {
                        ui.label(
                            RichText::new("Không rõ lịch")
                                .font(font_medium(12.0))
                                .color(tokens.muted_fg),
                        );
                    }
                }
            });
            ui.add_space(2.0);
        }
    }

    if state.suggestions_loading {
        ui.label(
            RichText::new("Đang tìm khung giờ trống chung…")
                .size(12.0)
                .color(tokens.muted),
        );
    } else if let Some(err) = &state.suggestions_error {
        ui.label(RichText::new(err).size(12.0).color(tokens.now));
    } else if !state.suggestions.is_empty() {
        ui.add_space(4.0);
        ui.label(
            RichText::new("Gợi ý giờ trống chung:")
                .size(11.5)
                .color(tokens.muted_fg),
        );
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
                    let s_dt = parse_zoned(&slot.start, &state.timezone);
                    let e_dt = parse_zoned(&slot.end, &state.timezone);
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

fn suggestion_input(
    source: &dyn CalendarSource,
    state: &EventEditorState,
    base_date: NaiveDate,
) -> AvailabilityInput {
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
            // Without a server the guests are identified by their email address.
            if !source.collaboration_enabled() {
                return Some(g.email.clone());
            }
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
    AvailabilityInput {
        user_ids,
        resource_ids: state.resource_ids.clone(),
        range,
        duration_minutes,
    }
}

fn show_room_picker(
    ctx: &egui::Context,
    ui: &mut egui::Ui,
    tokens: &ThemeTokens,
    source: &mut dyn CalendarSource,
    state: &mut EventEditorState,
) {
    let resources: Vec<Resource> = source.resources().to_vec();
    if !source.collaboration_enabled() {
        ui.label(
            RichText::new("Đặt phòng")
                .font(font_bold(12.5))
                .color(tokens.heading),
        );
        ui.label(
            RichText::new("Đăng nhập V-Eco để đặt phòng họp.")
                .size(12.0)
                .color(tokens.muted_fg),
        );
        return;
    }
    if resources.is_empty() {
        ui.label(
            RichText::new("Đặt phòng")
                .font(font_bold(12.5))
                .color(tokens.heading),
        );
        ui.label(
            RichText::new("Tổ chức chưa có phòng họp nào được cấu hình.")
                .size(12.0)
                .color(tokens.muted_fg),
        );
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

    let wanted = state.room_picker_open
        || !state.resource_ids.is_empty()
        || state.meeting_with_name.is_some();
    let check_key = format!(
        "{}|{}|{}|{}|{}|{}|{}",
        state.all_day,
        state.start_date,
        state.start_time,
        state.end_date,
        state.end_time,
        state.timezone,
        wanted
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
            RichText::new("Đặt phòng")
                .font(font_bold(12.5))
                .color(tokens.heading),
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

    // Quick room dropdown matching docs/mockups/org/meeting.png ("Sen · Trống")
    let selected_room_text = if let Some(first_id) = state.resource_ids.first() {
        resources
            .iter()
            .find(|r| r.id == *first_id)
            .map(|r| {
                let status = if state.room_conflicts.contains_key(&r.id) {
                    "Đang bận"
                } else {
                    "Trống"
                };
                format!("{} · {}", r.name, status)
            })
            .unwrap_or_else(|| "Chọn phòng họp…".to_string())
    } else {
        "Không đặt phòng".to_string()
    };
    let room_cb = egui::ComboBox::from_id_salt("ed_room_quick_combo")
        .selected_text(selected_room_text)
        .width(480.0)
        .show_ui(ui, |ui| {
            if ui
                .selectable_label(state.resource_ids.is_empty(), "Không đặt phòng")
                .clicked()
            {
                state.resource_ids.clear();
            }
            for res in &resources {
                let conflict = state.room_conflicts.contains_key(&res.id);
                let label = format!(
                    "{} · {} ({} chỗ)",
                    res.name,
                    if conflict { "Đang bận" } else { "Trống" },
                    res.capacity
                );
                let selected = state.resource_ids.contains(&res.id);
                if ui.selectable_label(selected, label).clicked() {
                    if selected {
                        state.resource_ids.retain(|id| id != &res.id);
                    } else {
                        state.resource_ids.push(res.id.clone());
                    }
                }
            }
        });
    room_cb
        .response
        .widget_info(|| egui::WidgetInfo::labeled(egui::Role::ComboBox, true, "Đặt phòng"));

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
        ui.add_space(4.0);
        vs_message(
            ui,
            tokens,
            VsTone::Warn,
            &format!(
                "Cảnh báo trùng phòng: {} đang bận trong khung giờ này.",
                conflicted_names.join(", ")
            ),
            |_| {},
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
                            vs_badge(ui, tokens, "Đang bận", VsTone::Error);
                        }
                        ui.label(RichText::new(meta).size(11.5).color(tokens.faint));
                    });
                }
            });
    }
}

/// The form's span in the computer's time, for comparison with busy intervals.
fn editor_time_bounds(state: &EventEditorState) -> Option<(NaiveDateTime, NaiveDateTime)> {
    let (start, end) = form_bounds(state)?;
    if state.all_day {
        return Some((start, end));
    }
    let local = |wall| parse_rfc3339_or_naive(&format_zoned(wall, &state.timezone));
    Some((local(start), local(end)))
}

fn form_bounds(state: &EventEditorState) -> Option<(NaiveDateTime, NaiveDateTime)> {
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

#[cfg(test)]
mod zone_tests {
    use super::pick_zone;

    #[test]
    fn a_tz_variable_with_a_prefix_or_no_value_still_finds_the_zone() {
        let system = || Some("America/New_York".to_string());
        for tz in [
            ":America/New_York",
            "/usr/share/zoneinfo/America/New_York",
            "",
            "EST5EDT,M3.2.0,M11.1.0",
        ] {
            let found = pick_zone(Some(tz.to_string()), system());
            assert_eq!(found, system(), "TZ={tz:?}");
        }
        let posix = pick_zone(Some("EST5EDT".to_string()), system()).unwrap();
        assert!(["EST5EDT", "America/New_York"].contains(&posix.as_str()));
    }
}

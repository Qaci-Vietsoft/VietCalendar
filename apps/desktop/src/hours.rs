//! Working days and hours: the grid shade and the free-time suggestions made on this device.

use crate::fonts::font_bold;
use crate::lunar::holiday_day_type;
use crate::theme::ThemeTokens;
use chrono::{DateTime, Duration, NaiveDate, NaiveDateTime, NaiveTime, TimeZone, Utc};
use egui::RichText;
use vietcal_client::{Range, Window};

const GRID_MINUTES: i64 = 15;

/// Monday to Friday, 08:00–17:00 (the server's default for a new account).
pub fn default_working_hours() -> Vec<Window> {
    (1..=5)
        .map(|weekday| Window {
            weekday,
            start: "08:00".to_string(),
            end: "17:00".to_string(),
        })
        .collect()
}

/// `true` when every window has a valid `HH:MM` start before its end.
pub fn valid_working_hours(hours: &[Window]) -> bool {
    serde_json::to_value(hours)
        .is_ok_and(|value| vietcal_core::time::validate_hours(&value).is_ok())
}

/// Working intervals of one civil day, with the server's holiday and make-up day rules.
pub fn working_intervals(hours: &[Window], day: NaiveDate) -> Vec<(NaiveDateTime, NaiveDateTime)> {
    let (Ok(value), Ok(utc)) = (serde_json::to_value(hours), vietcal_core::time::zone("UTC"))
    else {
        return Vec::new();
    };
    // Working hours are wall-clock times, so they are computed as if the zone were UTC.
    let at = |time: NaiveDateTime| time.and_utc().timestamp_millis();
    let start = day.and_time(NaiveTime::MIN);
    let windows = vietcal_core::time::working_windows(
        utc,
        &value,
        at(start),
        at(start + Duration::hours(12)),
        |date| Ok(holiday_day_type(date).map(str::to_string)),
    );
    windows
        .unwrap_or_default()
        .into_iter()
        .filter_map(|(a, b)| {
            Some((
                DateTime::from_timestamp_millis(a)?.naive_utc(),
                DateTime::from_timestamp_millis(b)?.naive_utc(),
            ))
        })
        .collect()
}

/// Free slots of `minutes` length on the days `first..=last`, inside working hours.
pub fn free_slots(
    hours: &[Window],
    first: NaiveDate,
    last: NaiveDate,
    minutes: i64,
    busy: &[(NaiveDateTime, NaiveDateTime)],
) -> Vec<(NaiveDateTime, NaiveDateTime)> {
    let duration = Duration::minutes(minutes.max(1));
    let mut slots = Vec::new();
    let mut day = first;
    while day <= last {
        for (open, close) in working_intervals(hours, day) {
            let past = (open - day.and_time(NaiveTime::MIN)).num_minutes() % GRID_MINUTES;
            let mut at = open + Duration::minutes((GRID_MINUTES - past) % GRID_MINUTES);
            while at + duration <= close {
                if !busy.iter().any(|(a, b)| *a < at + duration && *b > at) {
                    slots.push((at, at + duration));
                }
                at += Duration::minutes(GRID_MINUTES);
            }
        }
        let Some(next) = day.succ_opt() else {
            break;
        };
        day = next;
    }
    slots
}

/// Serialize a wall-clock slot only when its endpoints exist and its duration is preserved.
pub fn zoned_slot(zone: &impl TimeZone, start: NaiveDateTime, end: NaiveDateTime) -> Option<Range> {
    let resolve = |time| {
        let zoned = zone.from_local_datetime(&time).earliest()?;
        let utc = zoned.with_timezone(&Utc);
        (utc.with_timezone(zone).naive_local() == time).then_some(zoned)
    };
    let (from, to) = (resolve(start)?, resolve(end)?);
    (to.naive_utc() - from.naive_utc() == end - start).then(|| Range {
        start: from.to_rfc3339(),
        end: to.to_rfc3339(),
    })
}

/// The working-hours fields in Cài đặt: days (T2…CN), one start and one end.
#[derive(Debug, Clone, Default)]
pub struct HoursForm {
    pub days: [bool; 7],
    pub start: String,
    pub end: String,
}

impl HoursForm {
    pub fn from_windows(hours: &[Window]) -> Self {
        let mut form = Self {
            start: "08:00".to_string(),
            end: "17:00".to_string(),
            ..Self::default()
        };
        for window in hours {
            if let Some(day) = form.days.get_mut((window.weekday - 1) as usize) {
                *day = true;
            }
        }
        if let Some(first) = hours.first() {
            form.start.clone_from(&first.start);
            form.end.clone_from(&first.end);
        }
        form
    }

    /// The windows to save, or `None` while the times are not a valid `HH:MM` range.
    pub fn windows(&self) -> Option<Vec<Window>> {
        let probe = Window {
            weekday: 1,
            start: self.start.trim().to_string(),
            end: self.end.trim().to_string(),
        };
        valid_working_hours(std::slice::from_ref(&probe)).then(|| {
            (1..=7)
                .zip(self.days)
                .filter(|(_, on)| *on)
                .map(|(weekday, _)| Window {
                    weekday,
                    ..probe.clone()
                })
                .collect()
        })
    }
}

/// Draws the setting; returns the new windows after a valid change.
pub fn show_hours_form(
    ui: &mut egui::Ui,
    tokens: &ThemeTokens,
    form: &mut HoursForm,
) -> Option<Vec<Window>> {
    let mut changed = false;
    ui.label(
        RichText::new("Giờ làm việc")
            .font(font_bold(12.5))
            .color(tokens.muted_fg),
    );
    ui.add_space(4.0);
    ui.horizontal_wrapped(|ui| {
        for (label, on) in ["T2", "T3", "T4", "T5", "T6", "T7", "CN"]
            .iter()
            .zip(form.days.iter_mut())
        {
            changed |= ui.checkbox(on, *label).changed();
        }
    });
    ui.horizontal(|ui| {
        for (label, value) in [("Từ", &mut form.start), ("Đến", &mut form.end)] {
            ui.label(RichText::new(label).size(12.5).color(tokens.ink));
            let field = ui.add(egui::TextEdit::singleline(value).desired_width(76.0));
            changed |= field.changed();
            field.widget_info(move || {
                egui::WidgetInfo::labeled(egui::Role::TextInput, true, format!("Giờ {label}"))
            });
        }
    });
    let windows = form.windows();
    if windows.is_none() {
        ui.label(
            RichText::new("Giờ dạng HH:MM, kết thúc sau bắt đầu.")
                .size(11.5)
                .color(tokens.danger_fg),
        );
    }
    windows.filter(|_| changed)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(day: u32, hour: u32, minute: u32) -> NaiveDateTime {
        NaiveDate::from_ymd_opt(2026, 12, day)
            .unwrap()
            .and_hms_opt(hour, minute, 0)
            .unwrap()
    }

    #[test]
    fn weekends_have_no_working_time() {
        let hours = default_working_hours();
        // 12 December 2026 is a Saturday.
        assert!(working_intervals(&hours, at(12, 0, 0).date()).is_empty());
        assert_eq!(
            working_intervals(&hours, at(14, 0, 0).date()),
            [(at(14, 8, 0), at(14, 17, 0))]
        );
    }

    #[test]
    fn the_form_keeps_invalid_times_out() {
        let mut form = HoursForm::from_windows(&default_working_hours());
        form.days[5] = true;
        form.start = "09:00".into();
        form.end = "18:00".into();
        let windows = form.windows().unwrap();
        assert_eq!(windows.len(), 6);
        assert_eq!(HoursForm::from_windows(&windows).days, form.days);
        for (start, end) in [("18:00", "09:00"), ("9:00", "18:00"), ("09:00", "")] {
            form.start = start.into();
            form.end = end.into();
            assert!(form.windows().is_none(), "{start}-{end}");
        }
    }

    #[test]
    fn suggestions_skip_nonexistent_and_changed_duration_dst_slots() {
        let zone = vietcal_core::time::zone("America/New_York").unwrap();
        let spring = NaiveDate::from_ymd_opt(2027, 3, 14).unwrap();
        let fall = NaiveDate::from_ymd_opt(2027, 11, 7).unwrap();
        let wall = |day: NaiveDate, hour| day.and_hms_opt(hour, 0, 0).unwrap();
        assert!(zoned_slot(&zone, wall(spring, 2), wall(spring, 3)).is_none());
        assert!(zoned_slot(&zone, wall(spring, 1), wall(spring, 3)).is_none());
        assert!(zoned_slot(&zone, wall(fall, 1), wall(fall, 2)).is_none());
        assert_eq!(
            zoned_slot(&zone, wall(spring, 3), wall(spring, 4)),
            Some(Range {
                start: "2027-03-14T03:00:00-04:00".into(),
                end: "2027-03-14T04:00:00-04:00".into(),
            })
        );
    }

    #[test]
    fn slots_skip_busy_time_and_stay_inside_working_hours() {
        let day = at(14, 0, 0).date();
        let slots = free_slots(
            &default_working_hours(),
            day,
            day,
            60,
            &[(at(14, 8, 0), at(14, 10, 0))],
        );
        assert_eq!(slots.first(), Some(&(at(14, 10, 0), at(14, 11, 0))));
        assert_eq!(slots.last(), Some(&(at(14, 16, 0), at(14, 17, 0))));
    }
}

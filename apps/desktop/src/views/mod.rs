pub mod agenda;
pub mod month;
pub mod time_grid;
pub mod year;

use crate::data::{Occurrence, When};
use chrono::{Datelike, Duration, NaiveDate, NaiveTime, Timelike, Weekday};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CalendarView {
    Day,
    #[default]
    Week,
    Month,
    Agenda,
    Year,
}

impl CalendarView {
    pub const ALL: [Self; 5] = [Self::Day, Self::Week, Self::Month, Self::Year, Self::Agenda];

    pub fn label(self) -> &'static str {
        match self {
            Self::Day => "Ngày",
            Self::Week => "Tuần",
            Self::Month => "Tháng",
            Self::Agenda => "Lịch biểu",
            Self::Year => "Năm",
        }
    }

    pub fn shortcut_hint(self) -> &'static str {
        match self {
            Self::Day => "D",
            Self::Week => "W",
            Self::Month => "M",
            Self::Year => "Y",
            Self::Agenda => "A",
        }
    }
}

/// Draw one line of `text`, vertically centred at `left`, ending in "…" where `width` runs out.
fn line_in_width(
    painter: &egui::Painter,
    left: egui::Pos2,
    width: f32,
    text: &str,
    size: f32,
    color: egui::Color32,
) {
    let font = egui::FontId::proportional(size);
    let mut job = egui::text::LayoutJob::simple_singleline(text.to_owned(), font, color);
    job.wrap = egui::text::TextWrapping::truncate_at_width(width.max(0.0));
    let galley = painter.layout_job(job);
    painter.galley(left - egui::vec2(0.0, galley.size().y / 2.0), galley, color);
}

pub fn weekday_short_vi(wd: Weekday) -> &'static str {
    match wd {
        Weekday::Mon => "T2",
        Weekday::Tue => "T3",
        Weekday::Wed => "T4",
        Weekday::Thu => "T5",
        Weekday::Fri => "T6",
        Weekday::Sat => "T7",
        Weekday::Sun => "CN",
    }
}

pub fn weekday_full_vi(wd: Weekday) -> &'static str {
    match wd {
        Weekday::Mon => "Thứ Hai",
        Weekday::Tue => "Thứ Ba",
        Weekday::Wed => "Thứ Tư",
        Weekday::Thu => "Thứ Năm",
        Weekday::Fri => "Thứ Sáu",
        Weekday::Sat => "Thứ Bảy",
        Weekday::Sun => "Chủ Nhật",
    }
}

pub fn format_dd_mm_yyyy(date: NaiveDate) -> String {
    format!("{:02}/{:02}/{:04}", date.day(), date.month(), date.year())
}

pub fn monday_of_week(date: NaiveDate) -> NaiveDate {
    date - Duration::days(date.weekday().num_days_from_monday() as i64)
}

pub fn days_in_month(year: i32, month: u32) -> u32 {
    let next = if month == 12 {
        NaiveDate::from_ymd_opt(year + 1, 1, 1).unwrap()
    } else {
        NaiveDate::from_ymd_opt(year, month + 1, 1).unwrap()
    };
    (next - Duration::days(1)).day()
}

pub fn shift_months(date: NaiveDate, delta_months: i32) -> NaiveDate {
    let total = date.year() * 12 + (date.month() as i32 - 1) + delta_months;
    let y = total.div_euclid(12);
    let m = total.rem_euclid(12) as u32 + 1;
    let d = date.day().min(days_in_month(y, m));
    NaiveDate::from_ymd_opt(y, m, d).unwrap()
}

/// Returns a 5-row (35) or 6-row (42) Monday-first grid covering the given `(year, month)`.
pub fn month_grid_days(year: i32, month: u32) -> Vec<NaiveDate> {
    let first = NaiveDate::from_ymd_opt(year, month, 1).unwrap();
    let offset = first.weekday().num_days_from_monday() as i64;
    let start = first - Duration::days(offset);
    let total_days = days_in_month(year, month) as i64;
    let rows = if offset + total_days > 35 { 6 } else { 5 };
    (0..rows * 7).map(|i| start + Duration::days(i)).collect()
}

#[derive(Debug, Clone)]
pub struct PositionedEvent<'a> {
    pub occ: &'a Occurrence,
    pub start_min: f32,
    pub end_min: f32,
    pub col: usize,
    pub col_count: usize,
}

/// Compute non-overlapping side-by-side column assignments for timed events on a given `day`.
pub fn layout_day_timed_events<'a>(
    occurrences: &'a [Occurrence],
    day: NaiveDate,
) -> Vec<PositionedEvent<'a>> {
    let mut items: Vec<(&'a Occurrence, f32, f32)> = occurrences
        .iter()
        .filter_map(|occ| match &occ.when {
            When::Timed { start, end } if occ.intersects_day(day) => {
                let s_min = if start.date() < day {
                    0.0
                } else {
                    minutes_since_midnight(start.time())
                };
                let e_min = if end.date() > day {
                    24.0 * 60.0
                } else {
                    minutes_since_midnight(end.time()).max(s_min + 15.0)
                };
                Some((occ, s_min, e_min))
            }
            _ => None,
        })
        .collect();

    items.sort_by(|a, b| {
        a.1.partial_cmp(&b.1)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| b.2.partial_cmp(&a.2).unwrap_or(std::cmp::Ordering::Equal))
    });

    // Connected-component clustering for accurate col_count per overlap group
    let mut out: Vec<PositionedEvent<'a>> = Vec::with_capacity(items.len());
    let mut i = 0;
    while i < items.len() {
        let mut cluster_end = items[i].2;
        let mut j = i + 1;
        while j < items.len() && items[j].1 < cluster_end {
            cluster_end = cluster_end.max(items[j].2);
            j += 1;
        }

        // Greedy column assignment within cluster [i..j)
        let mut col_ends: Vec<f32> = Vec::new();
        let mut assigned: Vec<usize> = Vec::with_capacity(j - i);
        for item in &items[i..j] {
            if let Some(c) = col_ends.iter().position(|&e| e <= item.1) {
                col_ends[c] = item.2;
                assigned.push(c);
            } else {
                assigned.push(col_ends.len());
                col_ends.push(item.2);
            }
        }
        let col_count = col_ends.len().max(1);
        for (idx, item) in items[i..j].iter().enumerate() {
            out.push(PositionedEvent {
                occ: item.0,
                start_min: item.1,
                end_min: item.2,
                col: assigned[idx],
                col_count,
            });
        }
        i = j;
    }

    out
}

fn minutes_since_midnight(t: NaiveTime) -> f32 {
    t.num_seconds_from_midnight() as f32 / 60.0
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::{AttendeeAnswer, EventKind};
    use chrono::NaiveDateTime;

    #[test]
    fn formats_dd_mm_yyyy_and_monday_start() {
        let wed = NaiveDate::from_ymd_opt(2026, 12, 9).unwrap();
        assert_eq!(format_dd_mm_yyyy(wed), "09/12/2026");
        assert_eq!(
            monday_of_week(wed),
            NaiveDate::from_ymd_opt(2026, 12, 7).unwrap()
        );
    }

    #[test]
    fn overlapping_events_get_distinct_columns() {
        let day = NaiveDate::from_ymd_opt(2026, 12, 11).unwrap();
        let mk = |id: &str, sh: u32, sm: u32, eh: u32, em: u32| Occurrence {
            event_id: id.into(),
            instance_key: id.into(),
            calendar_id: "cal-me".into(),
            title: id.into(),
            when: When::Timed {
                start: NaiveDateTime::new(day, NaiveTime::from_hms_opt(sh, sm, 0).unwrap()),
                end: NaiveDateTime::new(day, NaiveTime::from_hms_opt(eh, em, 0).unwrap()),
            },
            kind: EventKind::Event,
            busy: true,
            is_invited: false,
            answer: AttendeeAnswer::Yes,
            location: None,
        };
        let occs = vec![mk("a", 10, 0, 11, 0), mk("b", 10, 30, 11, 30)];
        let positioned = layout_day_timed_events(&occs, day);
        assert_eq!(positioned.len(), 2);
        assert_eq!(positioned[0].col_count, 2);
        assert_eq!(positioned[1].col_count, 2);
        assert_ne!(positioned[0].col, positioned[1].col);
    }
}

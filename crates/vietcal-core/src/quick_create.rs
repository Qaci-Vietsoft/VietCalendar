//! Offline Vietnamese phrases used by the desktop event preview.

use crate::lunar::solar_to_lunar;
use chrono::{Datelike, Days, NaiveDate, NaiveDateTime, NaiveTime, Weekday};
use regex::{Captures, Regex};
use std::{ops::Range, sync::LazyLock};
use unicode_normalization::{UnicodeNormalization, char::is_combining_mark};

#[derive(Debug, PartialEq, Eq)]
pub struct Draft {
    pub title: String,
    pub date: NaiveDate,
    pub time: Option<(NaiveTime, NaiveTime)>,
    pub location: Option<String>,
    pub repeat: Option<DraftRepeat>,
}

#[derive(Debug, PartialEq, Eq)]
pub enum DraftRepeat {
    Weekly(Vec<Weekday>),
    LunarYearly { day: i64, month: i64 },
}

#[derive(Debug, PartialEq, Eq)]
pub enum ParseError {
    MissingTitle,
    MissingDateOrTime,
    Date,
    Time,
}

static CLOCK: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"\b(?:luc\s+)?([0-9]{1,2})\s*(gio|h|:)\s*([0-9]{1,2})?(?:\s*(?:buoi\s+)?(sang|trua|chieu|toi|dem))?\b").unwrap()
});
static NUMBER_DATE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"\b(?:ngay\s+)?([0-9]{1,2})/([0-9]{1,2})(?:/([0-9]+))?(?:\s+(am\s+lich))?\b")
        .unwrap()
});
static WEEKDAY: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"\b(?:thu\s+([2-7]|hai|ba|tu|nam|sau|bay)((?:\s*,\s*(?:thu\s+)?(?:[2-7]|hai|ba|tu|nam|sau|bay|cn))*)|(chu\s+nhat|cn))(?:\s+(tuan\s+sau|tuan\s+nay))?\b").unwrap()
});
static RELATIVE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"\b(hom\s+nay|ngay\s+mai|hom\s+qua|ngay\s+kia|mung\s+1|ram)\b").unwrap()
});
static LOCATION: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\b(?:tai|phong)\s+\S").unwrap());

pub fn parse(input: &str, now: NaiveDateTime, selected: NaiveDate) -> Result<Draft, ParseError> {
    if !(1900..2100).contains(&now.year()) || !(1900..2100).contains(&selected.year()) {
        return Err(ParseError::Date);
    }
    if input.trim().is_empty() {
        return Err(ParseError::MissingTitle);
    }
    let (normalized, offsets) = normalize(input);
    let mut consumed = Vec::new();
    let time = parse_time(&normalized, &mut consumed)?;
    let (date, repeat) = parse_date(
        &normalized,
        now,
        selected,
        time.map(|(start, _)| start),
        &mut consumed,
    )?;
    if !(1900..2100).contains(&date.year()) {
        return Err(ParseError::Date);
    }
    if consumed.is_empty() {
        return Err(ParseError::MissingDateOrTime);
    }
    let suffix = consumed.iter().map(|range| range.end).max().unwrap();
    let mut location = None;
    if let Some(found) = LOCATION.find_at(&normalized, suffix)
        && normalized[suffix..found.start()]
            .trim_matches(|c: char| c.is_whitespace() || c == ',')
            .is_empty()
    {
        let text = &input[offsets[found.start()]..];
        location = Some(if normalized[found.start()..].starts_with("tai") {
            text.split_once(char::is_whitespace)
                .unwrap()
                .1
                .trim()
                .to_owned()
        } else {
            text.trim().to_owned()
        });
        consumed.push(found.start()..normalized.len());
    }

    consumed.sort_by_key(|span| span.start);
    let mut cursor = 0;
    let mut parts = Vec::new();
    for span in consumed {
        // A weekday and a time can touch, but conflicting overlapping rules are invalid.
        if span.start < cursor {
            return Err(ParseError::Date);
        }
        let part = trim_title(&input[offsets[cursor]..offsets[span.start]]);
        if !part.is_empty() {
            parts.push(part);
        }
        cursor = span.end;
    }
    let tail = trim_title(&input[offsets[cursor]..]);
    if !tail.is_empty() {
        parts.push(tail);
    }
    let title = parts.join(" ");
    if title.is_empty() {
        return Err(ParseError::MissingTitle);
    }
    Ok(Draft {
        title,
        date,
        time,
        location,
        repeat,
    })
}

fn trim_title(text: &str) -> &str {
    text.trim_matches(|c: char| c.is_whitespace() || c == ',' || c == ';')
}

fn normalize(input: &str) -> (String, Vec<usize>) {
    let mut text = String::new();
    let mut offsets = Vec::new();
    for (offset, ch) in input.char_indices() {
        for base in ch.to_lowercase().nfd().filter(|ch| !is_combining_mark(*ch)) {
            let base = if base == 'đ' { 'd' } else { base };
            offsets.extend(std::iter::repeat_n(offset, base.len_utf8()));
            text.push(base);
        }
    }
    offsets.push(input.len());
    (text, offsets)
}

fn parse_time(
    text: &str,
    consumed: &mut Vec<Range<usize>>,
) -> Result<Option<(NaiveTime, NaiveTime)>, ParseError> {
    let mut clocks = CLOCK.captures_iter(text);
    let Some(start_match) = clocks.next() else {
        return Ok(None);
    };
    let start = clock_time(&start_match)?;
    let start_span = start_match.get(0).unwrap().range();
    let (end, span) = match clocks.next() {
        Some(end_match) => {
            let end_span = end_match.get(0).unwrap().range();
            if !matches!(
                text[start_span.end..end_span.start].trim(),
                "den" | "toi" | "-"
            ) || clocks.next().is_some()
            {
                return Err(ParseError::Time);
            }
            let end = clock_time(&end_match)?;
            if end <= start {
                return Err(ParseError::Time);
            }
            (end, start_span.start..end_span.end)
        }
        None => (start + chrono::Duration::hours(1), start_span),
    };
    consumed.push(span);
    Ok(Some((start, end)))
}

fn clock_time(caps: &Captures<'_>) -> Result<NaiveTime, ParseError> {
    let mut hour: u32 = caps[1].parse().map_err(|_| ParseError::Time)?;
    let minutes = caps
        .get(3)
        .map_or(Ok(0), |m| m.as_str().parse())
        .map_err(|_| ParseError::Time)?;
    if &caps[2] == ":" && caps.get(3).is_none() {
        return Err(ParseError::Time);
    }
    if let Some(period) = caps.get(4) {
        if !(1..=12).contains(&hour) {
            return Err(ParseError::Time);
        }
        hour = match period.as_str() {
            "sang" => hour % 12,
            "trua" | "chieu" | "toi" | "dem" => hour % 12 + 12,
            _ => unreachable!(),
        };
    }
    NaiveTime::from_hms_opt(hour, minutes, 0).ok_or(ParseError::Time)
}

fn parse_date(
    text: &str,
    now: NaiveDateTime,
    selected: NaiveDate,
    start: Option<NaiveTime>,
    consumed: &mut Vec<Range<usize>>,
) -> Result<(NaiveDate, Option<DraftRepeat>), ParseError> {
    let mut dates = NUMBER_DATE.captures_iter(text);
    let mut weekdays = WEEKDAY.captures_iter(text);
    let mut relatives = RELATIVE.captures_iter(text);
    let numeric = dates.next();
    let weekday = weekdays.next();
    let relative = relatives.next();
    if usize::from(numeric.is_some())
        + usize::from(weekday.is_some())
        + usize::from(relative.is_some())
        > 1
        || dates.next().is_some()
        || weekdays.next().is_some()
        || relatives.next().is_some()
    {
        return Err(ParseError::Date);
    }
    let today = now.date();
    if let Some(caps) = numeric {
        consumed.push(caps.get(0).unwrap().range());
        let day: u32 = caps[1].parse().map_err(|_| ParseError::Date)?;
        let month: u32 = caps[2].parse().map_err(|_| ParseError::Date)?;
        let year = caps
            .get(3)
            .map(|m| {
                if m.as_str().len() != 4 {
                    return Err(ParseError::Date);
                }
                m.as_str().parse::<i32>().map_err(|_| ParseError::Date)
            })
            .transpose()?;
        if caps.get(4).is_some() {
            if !(1..=30).contains(&day) || !(1..=12).contains(&month) {
                return Err(ParseError::Date);
            }
            let date = find_lunar(today, year, Some(month as i32), day as i32)?;
            let repeat = year.is_none().then_some(DraftRepeat::LunarYearly {
                day: day.into(),
                month: month.into(),
            });
            return Ok((date, repeat));
        }
        let date = if let Some(year) = year {
            NaiveDate::from_ymd_opt(year, month, day)
        } else {
            (today.year()..=2099).find_map(|year| {
                NaiveDate::from_ymd_opt(year, month, day).filter(|date| *date >= today)
            })
        }
        .filter(|date| (1900..2100).contains(&date.year()))
        .ok_or(ParseError::Date)?;
        return Ok((date, None));
    }
    if let Some(caps) = weekday {
        consumed.push(caps.get(0).unwrap().range());
        let mut days = Vec::new();
        if let Some(day) = caps.get(1) {
            days.push(weekday_value(day.as_str()));
            for day in caps[2].split(',').map(str::trim).filter(|s| !s.is_empty()) {
                let day = weekday_value(day.strip_prefix("thu").map_or(day, str::trim_start));
                if !days.contains(&day) {
                    days.push(day);
                }
            }
        } else {
            days.push(Weekday::Sun);
        }
        let day_index = today.weekday().num_days_from_monday();
        let week = caps
            .get(4)
            .map(|m| m.as_str().split_whitespace().last().unwrap());
        let (base, ignore_past) = match week {
            Some("sau") => (today + Days::new(u64::from(7 - day_index)), true),
            Some("nay") => (today - Days::new(u64::from(day_index)), true),
            _ => (today, false),
        };
        let offset = days
            .iter()
            .map(|day| {
                let delta =
                    (7 + day.num_days_from_monday() - base.weekday().num_days_from_monday()) % 7;
                if !ignore_past && delta == 0 && start.is_some_and(|time| time < now.time()) {
                    7
                } else {
                    delta
                }
            })
            .min()
            .unwrap();
        days.sort_by_key(|day| day.num_days_from_monday());
        return Ok((
            base + Days::new(offset.into()),
            (days.len() > 1).then_some(DraftRepeat::Weekly(days)),
        ));
    }
    if let Some(caps) = relative {
        consumed.push(caps.get(0).unwrap().range());
        let date = match caps[1].split_whitespace().last().unwrap() {
            "mai" => today + Days::new(1),
            "kia" => today + Days::new(2),
            "qua" => today - Days::new(1),
            "1" => find_lunar(today, None, None, 1)?,
            "ram" => find_lunar(today, None, None, 15)?,
            _ => today,
        };
        return Ok((date, None));
    }
    Ok((selected, None))
}

fn weekday_value(day: &str) -> Weekday {
    match day {
        "2" | "hai" => Weekday::Mon,
        "3" | "ba" => Weekday::Tue,
        "4" | "tu" => Weekday::Wed,
        "5" | "nam" => Weekday::Thu,
        "6" | "sau" => Weekday::Fri,
        "7" | "bay" => Weekday::Sat,
        _ => Weekday::Sun,
    }
}

fn find_lunar(
    today: NaiveDate,
    year: Option<i32>,
    month: Option<i32>,
    day: i32,
) -> Result<NaiveDate, ParseError> {
    let first = match year {
        Some(year) => NaiveDate::from_ymd_opt(year, 1, 1).ok_or(ParseError::Date)?,
        None => today,
    };
    for date in first.iter_days() {
        let lunar = solar_to_lunar(date).map_err(|_| ParseError::Date)?;
        if year.is_some_and(|year| lunar.year > year) {
            break;
        }
        if year.is_none_or(|year| lunar.year == year)
            && month.is_none_or(|month| lunar.month == month)
            && lunar.day == day
            && !lunar.leap
        {
            return Ok(date);
        }
    }
    Err(ParseError::Date)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn on(year: i32, month: u32, day: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(year, month, day).unwrap()
    }

    fn at(hour: u32, minute: u32) -> NaiveTime {
        NaiveTime::from_hms_opt(hour, minute, 0).unwrap()
    }

    fn draft(text: &str) -> Result<Draft, ParseError> {
        let date = on(2026, 12, 9);
        parse(text, date.and_time(at(10, 20)), date)
    }

    #[test]
    fn weekday_afternoon_and_location_preserve_accents() {
        let parsed = draft("họp nhóm 3 giờ chiều thứ Năm phòng 204").unwrap();
        assert_eq!(parsed.title, "họp nhóm");
        assert_eq!(parsed.location.as_deref(), Some("phòng 204"));
        assert_eq!(parsed.date, on(2026, 12, 10));
        assert_eq!(parsed.time, Some((at(15, 0), at(16, 0))));
    }

    #[test]
    fn parses_decomposed_accents_and_time_range_next_week() {
        let text: String = "Họp nhóm thứ 5 tuần sau 9h30 đến 11h".nfd().collect();
        let parsed = draft(&text).unwrap();
        assert_eq!(parsed.title, "Họp nhóm".nfd().collect::<String>());
        assert_eq!(parsed.date, on(2026, 12, 17));
        assert_eq!(parsed.time, Some((at(9, 30), at(11, 0))));
    }

    #[test]
    fn lunar_birthday_uses_the_regular_eighth_month() {
        let parsed = draft("sinh nhật mẹ 15/8 âm lịch").unwrap();
        assert_eq!(parsed.title, "sinh nhật mẹ");
        assert_eq!(parsed.time, None);
        let lunar = solar_to_lunar(parsed.date).unwrap();
        assert_eq!(
            (lunar.year, lunar.month, lunar.day, lunar.leap),
            (2027, 8, 15, false)
        );
        assert_eq!(
            parsed.repeat,
            Some(DraftRepeat::LunarYearly { day: 15, month: 8 })
        );
    }

    #[test]
    fn parses_weekday_list_without_accents() {
        let parsed = draft("hoc tieng Anh 7h toi thu 2,4,6").unwrap();
        assert_eq!(parsed.title, "hoc tieng Anh");
        assert_eq!(parsed.date, on(2026, 12, 9));
        assert_eq!(parsed.time, Some((at(19, 0), at(20, 0))));
        assert_eq!(
            parsed.repeat,
            Some(DraftRepeat::Weekly(vec![
                Weekday::Mon,
                Weekday::Wed,
                Weekday::Fri
            ]))
        );
    }

    #[test]
    fn resolves_relative_dates_and_lunar_hints() {
        assert_eq!(
            draft("Đón con ngày mai 17:30").unwrap().date,
            on(2026, 12, 10)
        );
        assert_eq!(
            solar_to_lunar(draft("Đi chợ mùng 1").unwrap().date)
                .unwrap()
                .day,
            1
        );
        assert_eq!(
            solar_to_lunar(draft("Ăn chay rằm").unwrap().date)
                .unwrap()
                .day,
            15
        );
        assert_eq!(
            draft("Gọi điện 23h30").unwrap().time,
            Some((at(23, 30), at(0, 30)))
        );
    }

    #[test]
    fn rejects_invalid_dates_times_and_missing_fields() {
        assert_eq!(draft("họp 31/2"), Err(ParseError::Date));
        assert_eq!(draft("họp 15/13 âm lịch"), Err(ParseError::Date));
        assert_eq!(draft("họp 27h15"), Err(ParseError::Time));
        assert_eq!(draft("họp 13h đến 12h"), Err(ParseError::Time));
        assert_eq!(draft("họp nhóm"), Err(ParseError::MissingDateOrTime));
        assert_eq!(draft("thứ Năm 15h"), Err(ParseError::MissingTitle));
    }
}

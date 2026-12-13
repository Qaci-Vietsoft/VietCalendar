use crate::{Result, error};
use chrono::{Datelike, NaiveDate, NaiveDateTime, NaiveTime};
use regex::Regex;
use std::{collections::HashSet, sync::LazyLock};

#[derive(PartialEq, Eq)]
enum Frequency {
    Daily,
    Weekly,
    Monthly,
    Yearly,
}

pub struct Rule {
    freq: Frequency,
    interval: i64,
    pub count: Option<usize>,
    pub until: Option<(NaiveDateTime, bool)>,
    months: Vec<u32>,
    month_days: Vec<i32>,
    weekdays: Vec<u32>,
    ordinal_weekdays: Vec<(u32, i32)>,
    week_start: u32,
    positions: Vec<i32>,
}

impl Rule {
    pub fn parse(source: &str) -> Result<Self> {
        if source.len() > 1024 {
            return Err(error("RRULE is too long"));
        }
        static POSITIVE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^[1-9][0-9]*$").unwrap());
        static UNTIL: LazyLock<Regex> =
            LazyLock::new(|| Regex::new(r"^[0-9]{8}(T[0-9]{6}Z)?$").unwrap());
        static BY_DAY: LazyLock<Regex> =
            LazyLock::new(|| Regex::new(r"^([+-]?[1-5])?(MO|TU|WE|TH|FR|SA|SU)$").unwrap());
        static BY_MONTH_DAY: LazyLock<Regex> =
            LazyLock::new(|| Regex::new(r"^-?([1-9]|[12][0-9]|3[01])$").unwrap());
        static BY_MONTH: LazyLock<Regex> =
            LazyLock::new(|| Regex::new(r"^([1-9]|1[012])$").unwrap());
        let mut fields = HashSet::new();
        let mut rule = Self {
            freq: Frequency::Daily,
            interval: 1,
            count: None,
            until: None,
            months: vec![],
            month_days: vec![],
            weekdays: vec![],
            ordinal_weekdays: vec![],
            week_start: 0,
            positions: vec![],
        };
        for part in source.split(';') {
            let (key, value) = part.split_once('=').ok_or_else(|| error("Invalid RRULE"))?;
            if !fields.insert(key) {
                return Err(error("Invalid RRULE"));
            }
            match key {
                "FREQ" => {
                    rule.freq = match value {
                        "DAILY" => Frequency::Daily,
                        "WEEKLY" => Frequency::Weekly,
                        "MONTHLY" => Frequency::Monthly,
                        "YEARLY" => Frequency::Yearly,
                        _ => return Err(error("Invalid RRULE")),
                    }
                }
                "COUNT" if POSITIVE.is_match(value) => {
                    rule.count = Some(value.parse().unwrap_or(usize::MAX))
                }
                "INTERVAL" if POSITIVE.is_match(value) => {
                    rule.interval = value.parse().unwrap_or(i64::MAX)
                }
                "UNTIL" if UNTIL.is_match(value) => {
                    let utc = value.ends_with('Z');
                    let dt = if utc {
                        NaiveDateTime::parse_from_str(value, "%Y%m%dT%H%M%SZ").ok()
                    } else {
                        NaiveDate::parse_from_str(value, "%Y%m%d")
                            .ok()
                            .map(|d| d.and_time(NaiveTime::MIN))
                    };
                    rule.until = Some((dt.ok_or_else(|| error("Invalid RRULE UNTIL"))?, utc));
                }
                "BYMONTH" if value.split(',').all(|v| BY_MONTH.is_match(v)) => {
                    rule.months = value.split(',').map(|v| v.parse().unwrap()).collect();
                }
                "BYMONTHDAY" if value.split(',').all(|v| BY_MONTH_DAY.is_match(v)) => {
                    rule.month_days = value.split(',').map(|v| v.parse().unwrap()).collect();
                }
                "WKST" => {
                    rule.week_start = weekday(value).ok_or_else(|| error("Invalid RRULE WKST"))?;
                }
                "BYSETPOS" => {
                    rule.positions = value
                        .split(',')
                        .map(|value| {
                            value
                                .parse::<i32>()
                                .ok()
                                .filter(|number| *number != 0 && (-366..=366).contains(number))
                                .ok_or_else(|| error("Invalid RRULE BYSETPOS"))
                        })
                        .collect::<Result<_>>()?;
                }
                "BYDAY" => {
                    for day in value.split(',') {
                        let m = BY_DAY
                            .captures(day)
                            .ok_or_else(|| error("Unsupported RRULE part"))?;
                        let weekday = weekday(&m[2]).unwrap();
                        if let Some(n) = m.get(1) {
                            rule.ordinal_weekdays
                                .push((weekday, n.as_str().parse().unwrap()));
                        } else {
                            rule.weekdays.push(weekday);
                        }
                    }
                }
                _ => return Err(error("Unsupported RRULE part")),
            }
        }
        if !fields.contains("FREQ") || (rule.count.is_some() && rule.until.is_some()) {
            return Err(error("Invalid RRULE"));
        }
        if !rule.positions.is_empty()
            && !matches!(rule.freq, Frequency::Monthly | Frequency::Yearly)
        {
            return Err(error("Unsupported RRULE BYSETPOS frequency"));
        }
        if matches!(rule.freq, Frequency::Weekly | Frequency::Daily) {
            rule.weekdays
                .extend(rule.ordinal_weekdays.drain(..).map(|(day, _)| day));
        }
        Ok(rule)
    }

    pub fn matches(&self, first: NaiveDate, date: NaiveDate) -> bool {
        let year_delta = i64::from(date.year() - first.year());
        let first_weekday = (first.weekday().num_days_from_monday() + 7 - self.week_start) % 7;
        let day_delta = (date - first).num_days();
        let period = match self.freq {
            Frequency::Daily => day_delta,
            Frequency::Weekly => (day_delta + i64::from(first_weekday)) / 7,
            Frequency::Monthly => {
                year_delta * 12 + i64::from(date.month()) - i64::from(first.month())
            }
            Frequency::Yearly => year_delta,
        };
        if period % self.interval != 0 || !self.matches_filters(first, date) {
            return false;
        }
        if self.positions.is_empty() {
            return true;
        }
        let (start, end) = match self.freq {
            Frequency::Monthly => (date.with_day(1).unwrap(), month_end(date)),
            _ => (
                date.with_ordinal(1).unwrap(),
                NaiveDate::from_ymd_opt(date.year(), 12, 31).unwrap(),
            ),
        };
        let mut before = 1;
        let mut cursor = date;
        while cursor > start {
            cursor = cursor.pred_opt().unwrap();
            before += i32::from(self.matches_filters(first, cursor));
        }
        if self.positions.contains(&before) {
            return true;
        }
        let mut after = -1;
        let mut cursor = date;
        while cursor < end {
            cursor = cursor.succ_opt().unwrap();
            after -= i32::from(self.matches_filters(first, cursor));
        }
        self.positions.contains(&after)
    }

    fn matches_filters(&self, first: NaiveDate, date: NaiveDate) -> bool {
        if !self.months.is_empty() && !self.months.contains(&date.month()) {
            return false;
        }
        let weekday = date.weekday().num_days_from_monday();
        let first_weekday = first.weekday().num_days_from_monday();
        if self.weekdays.is_empty()
            && self.ordinal_weekdays.is_empty()
            && self.month_days.is_empty()
        {
            return match self.freq {
                Frequency::Daily => true,
                Frequency::Weekly => weekday == first_weekday,
                Frequency::Monthly => date.day() == first.day(),
                Frequency::Yearly => {
                    date.day() == first.day()
                        && (!self.months.is_empty() || date.month() == first.month())
                }
            };
        }
        if !self.weekdays.is_empty() && !self.weekdays.contains(&weekday) {
            return false;
        }
        let date_in_month = date.day() as i32;
        let month_end = month_end(date);
        let days_to_month_end = (month_end - date).num_days() as i32;
        if !self.month_days.is_empty()
            && !self.month_days.contains(&date_in_month)
            && !self.month_days.contains(&(-1 - days_to_month_end))
        {
            return false;
        }
        if self.ordinal_weekdays.is_empty() {
            return true;
        }
        let (from_start, to_end) = if self.freq == Frequency::Yearly && self.months.is_empty() {
            let year_end = NaiveDate::from_ymd_opt(date.year(), 12, 31).unwrap();
            (date.ordinal0() as i32, (year_end - date).num_days() as i32)
        } else {
            (date_in_month - 1, days_to_month_end)
        };
        self.ordinal_weekdays
            .iter()
            .any(|&(day, n)| day == weekday && (n == from_start / 7 + 1 || n == -(to_end / 7 + 1)))
    }
}

fn weekday(day: &str) -> Option<u32> {
    ["MO", "TU", "WE", "TH", "FR", "SA", "SU"]
        .iter()
        .position(|name| *name == day)
        .map(|index| index as u32)
}

fn month_end(date: NaiveDate) -> NaiveDate {
    let (year, month) = if date.month() == 12 {
        (date.year() + 1, 1)
    } else {
        (date.year(), date.month() + 1)
    };
    NaiveDate::from_ymd_opt(year, month, 1)
        .unwrap()
        .pred_opt()
        .unwrap()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn applies_relative_position_across_weekdays() {
        let rule = Rule::parse("FREQ=MONTHLY;BYDAY=MO,TU,WE,TH,FR;BYSETPOS=-1").unwrap();
        let first = NaiveDate::from_ymd_opt(2026, 12, 1).unwrap();
        assert!(rule.matches(first, NaiveDate::from_ymd_opt(2027, 1, 29).unwrap()));
        assert!(!rule.matches(first, NaiveDate::from_ymd_opt(2027, 1, 28).unwrap()));
    }

    #[test]
    fn uses_configured_week_start_for_interval() {
        let rule = Rule::parse("FREQ=WEEKLY;INTERVAL=2;BYDAY=SU;WKST=SU").unwrap();
        let first = NaiveDate::from_ymd_opt(2026, 12, 12).unwrap();
        assert!(!rule.matches(first, NaiveDate::from_ymd_opt(2026, 12, 13).unwrap()));
        assert!(rule.matches(first, NaiveDate::from_ymd_opt(2026, 12, 20).unwrap()));
    }
}

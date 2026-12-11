use crate::{
    Result, error, lunar,
    rrule::Rule,
    value::{int, iso, items, text},
};
use chrono::{
    DateTime, Datelike, Days, Duration, LocalResult, NaiveDate, NaiveDateTime, NaiveTime, TimeZone,
};
use chrono_tz::Tz;
use serde_json::{Value, json};
use std::{collections::HashSet, ops::Range};

pub const MINUTE: i64 = 60_000;
pub const DAY: i64 = 86_400_000;
// 2100-01-01 UTC is the exclusive upper limit for recurrence queries.
pub const FAR_END: i64 = 4_102_444_800_000;
const FIRST_START: i64 = -2_208_988_800_000; // 1900-01-01 UTC

pub fn validate_window(start: i64, end: i64) -> Result<()> {
    if start < FIRST_START || end > FAR_END {
        return Err(error("Supported recurrence years are 1900–2099"));
    }
    Ok(())
}

pub struct ExpansionBudget {
    days: usize,
    instances: usize,
}

impl Default for ExpansionBudget {
    fn default() -> Self {
        Self {
            days: 250_000,
            instances: 100_000,
        }
    }
}

impl ExpansionBudget {
    fn scan(&mut self) -> Result<()> {
        self.days = self
            .days
            .checked_sub(1)
            .ok_or_else(|| error("Recurrence scan limit exceeded"))?;
        Ok(())
    }

    pub fn instance(&mut self) -> Result<()> {
        self.instances = self
            .instances
            .checked_sub(1)
            .ok_or_else(|| error("Occurrence limit exceeded"))?;
        Ok(())
    }
}
pub const MAX_REMINDER_MINUTES: i64 = 28 * 24 * 60;

pub fn reminder_minutes(value: &Value) -> Option<i64> {
    value
        .as_i64()
        .filter(|minutes| (0..=MAX_REMINDER_MINUTES).contains(minutes))
}

pub fn zone(s: &str) -> Result<Tz> {
    s.parse().or_else(|_| {
        chrono_tz::TZ_VARIANTS
            .iter()
            .copied()
            .find(|tz| tz.name().eq_ignore_ascii_case(s))
            .ok_or_else(|| error(format!("Unsupported time zone {s}")))
    })
}

pub fn date(s: &str) -> Result<NaiveDate> {
    let parsed: NaiveDate = s.parse().map_err(|_| error("Invalid date"))?;
    if parsed.to_string() != s {
        return Err(error("Invalid date"));
    }
    Ok(parsed)
}

pub fn instant(s: &str) -> Result<i64> {
    DateTime::parse_from_rfc3339(s)
        .map(|d| d.timestamp_millis())
        .map_err(|_| error("Invalid date-time"))
}

pub fn local(ms: i64, tz: Tz) -> NaiveDateTime {
    tz.timestamp_millis_opt(ms).single().unwrap().naive_local()
}

// Temporal's compatible disambiguation chooses the earlier instant in folds
// and advances by the transition's offset change in gaps.
pub fn wall(dt: NaiveDateTime, tz: Tz) -> i64 {
    match tz.from_local_datetime(&dt) {
        LocalResult::Single(z) | LocalResult::Ambiguous(z, _) => z.timestamp_millis(),
        LocalResult::None => {
            for hours in 1..=48 {
                let before = dt - Duration::hours(hours);
                if let Some(z) = tz.from_local_datetime(&before).earliest() {
                    return z.timestamp_millis() + hours * 3_600_000;
                }
            }
            unreachable!("IANA gap exceeds 48 hours")
        }
    }
}

pub fn midnight(date: NaiveDate, tz: Tz) -> i64 {
    wall(date.and_time(NaiveTime::MIN), tz)
}

pub fn bounds(w: &Value) -> Result<(i64, i64)> {
    if w.get("start").is_some() {
        return Ok((instant(text(&w["start"]))?, instant(text(&w["end"]))?));
    }
    let tz = zone(text(&w["timezone"]))?;
    Ok((
        midnight(date(text(&w["startDate"]))?, tz),
        midnight(date(text(&w["endDate"]))?, tz),
    ))
}

pub fn key(w: &Value) -> Result<String> {
    if w.get("start").is_some() {
        iso(instant(text(&w["start"]))?)
    } else {
        Ok(text(&w["startDate"]).to_owned())
    }
}

pub fn validate(body: &Value) -> Result<()> {
    let w = &body["when"];
    let tz = zone(text(&w["timezone"]))?;
    let (a, b) = bounds(w)?;
    if a >= b {
        return Err(error("End must follow start"));
    }
    if items(&body["reminders"])
        .iter()
        .any(|r| reminder_minutes(&r["minutesBefore"]).is_none())
    {
        return Err(error(
            "Reminder must be a whole number of minutes from 0 to 40320",
        ));
    }
    for field in ["guests", "resourceIds"] {
        let values = items(&body[field]);
        let unique: HashSet<_> = values
            .iter()
            .map(|v| {
                if field == "guests" {
                    text(&v["email"]).to_lowercase()
                } else {
                    text(v).to_owned()
                }
            })
            .collect();
        if unique.len() != values.len() {
            return Err(error("Invalid guest or resource"));
        }
    }
    let repeat = &body["repeat"];
    if !repeat.is_null() {
        validate_window(a, b)?;
    }
    if let Some(rrule) = repeat["rrule"].as_str() {
        Rule::parse(rrule)?;
    } else if !repeat.is_null() {
        let timed = w.get("start").is_some();
        let valid_short = match repeat.get("shortMonth") {
            None | Some(Value::Null) => true,
            Some(v) => matches!(v.as_str(), Some("clamp_last_day" | "skip")),
        };
        if (repeat["frequency"] == "yearly") != repeat.get("month").is_some()
            || (timed && w["timezone"] != "Asia/Ho_Chi_Minh")
            || !valid_short
        {
            return Err(error("Invalid lunar recurrence"));
        }
        lunar::solar_to_lunar(if timed {
            local(a, tz).date()
        } else {
            date(text(&w["startDate"]))?
        })?;
    }
    Ok(())
}

pub fn instances(body: &Value, end: i64, visit: impl FnMut(Value, usize) -> bool) -> Result<()> {
    instances_in(body, i64::MIN..end, &mut ExpansionBudget::default(), visit)
}

pub fn instances_in(
    body: &Value,
    window: Range<i64>,
    budget: &mut ExpansionBudget,
    mut visit: impl FnMut(Value, usize) -> bool,
) -> Result<()> {
    let w = &body["when"];
    let repeat = &body["repeat"];
    let (start, finish) = bounds(w)?;
    if start >= window.end {
        return Ok(());
    }
    if repeat.is_null() {
        if finish > window.start {
            budget.instance()?;
            visit(w.clone(), 0);
        }
        return Ok(());
    }
    let end = window.end.min(FAR_END);
    let search_start = window
        .start
        .saturating_sub(finish - start)
        .saturating_sub(2 * DAY);
    let near_start = start.max(search_start);
    let tz = zone(text(&w["timezone"]))?;
    let timed = w.get("start").is_some();
    let first = local(start, tz);
    let civil_days = if timed {
        Days::new(0)
    } else {
        Days::new((date(text(&w["endDate"]))? - date(text(&w["startDate"]))?).num_days() as u64)
    };
    let mut index = 0;
    let mut candidate = |dt: NaiveDateTime, budget: &mut ExpansionBudget| -> Result<bool> {
        let ms = if dt == first { start } else { wall(dt, tz) };
        if local(ms, tz) != dt {
            return Ok(true);
        }
        if ms >= end {
            return Ok(false);
        }
        let ordinal = index;
        index += 1;
        if ms < near_start {
            return Ok(true);
        }
        budget.instance()?;
        let next = if timed {
            json!({"start": iso(ms)?, "end": iso(ms + finish - start)?, "timezone": w["timezone"]})
        } else {
            let Some(finish) = dt.date().checked_add_days(civil_days) else {
                return Ok(false);
            };
            json!({"startDate": dt.date().to_string(), "endDate": finish.to_string(), "timezone": w["timezone"]})
        };
        Ok(visit(next, ordinal))
    };
    let near_first = local(near_start, tz)
        .date()
        .and_time(first.time())
        .max(first);
    if let Some(rrule) = repeat["rrule"].as_str() {
        let rule = Rule::parse(rrule)?;
        let mut dt = if rule.count.is_some() {
            first
        } else {
            near_first
        };
        let mut accepted = 0;
        let limit = end.min(FAR_END).saturating_add(2 * DAY);
        while dt.and_utc().timestamp_millis() <= limit && dt.year() <= 9999 {
            budget.scan()?;
            if rule.count.is_some_and(|n| accepted >= n) {
                break;
            }
            if rule.matches(first.date(), dt.date()) {
                let ms = wall(dt, tz);
                if let Some((u, utc)) = rule.until
                    && ((utc && ms > u.and_utc().timestamp_millis())
                        || (!utc && dt.date() > u.date()))
                {
                    break;
                }
                if local(ms, tz) == dt {
                    accepted += 1;
                }
                if !candidate(dt, budget)? {
                    break;
                }
            }
            dt += Duration::days(1);
        }
    } else {
        let clamp_short_month = repeat["shortMonth"].as_str() == Some("clamp_last_day");
        let target_day = int(&repeat["day"]);
        let mut dt = near_first;
        while dt.and_utc().timestamp_millis() < end.saturating_add(2 * DAY) && dt.year() < 2100 {
            budget.scan()?;
            let civil = dt.date();
            if repeat["until"]
                .as_str()
                .is_some_and(|until| civil.to_string().as_str() > until)
            {
                break;
            }
            let l = lunar::solar_to_lunar(civil)?;
            let expected_day = if clamp_short_month {
                target_day.min(i64::from(lunar::lunar_month_days(civil)?))
            } else {
                target_day
            };
            if i64::from(l.day) == expected_day
                && (repeat["frequency"] == "monthly" || i64::from(l.month) == int(&repeat["month"]))
                && (repeat["leapMonth"] == "both" || l.leap == (repeat["leapMonth"] == "leap"))
                && !candidate(dt, budget)?
            {
                break;
            }
            dt += Duration::days(1);
        }
    }
    Ok(())
}

pub fn clock(s: &str) -> Result<NaiveTime> {
    let t = NaiveTime::parse_from_str(s, "%H:%M").map_err(|_| error("Invalid time"))?;
    if t.format("%H:%M").to_string() != s {
        return Err(error("Invalid time"));
    }
    Ok(t)
}

pub fn validate_hours(values: &Value) -> Result<()> {
    for w in items(values) {
        if clock(text(&w["start"]))? >= clock(text(&w["end"]))? {
            return Err(error("Invalid working hours"));
        }
    }
    Ok(())
}

pub fn working_windows(
    tz: Tz,
    hours: &Value,
    start: i64,
    end: i64,
    mut day_type: impl FnMut(NaiveDate) -> Result<Option<String>>,
) -> Result<Vec<(i64, i64)>> {
    let mut date = local(start, tz).date();
    let last = local(end, tz).date();
    let hours = items(hours);
    let mut out = Vec::new();
    while date <= last {
        let kind = day_type(date)?;
        let mut weekday = i64::from(date.weekday().number_from_monday());
        if kind.as_deref() == Some("workingDay") && !hours.iter().any(|w| w["weekday"] == weekday) {
            weekday = hours
                .iter()
                .map(|w| int(&w["weekday"]))
                .find(|w| (1..=5).contains(w))
                .unwrap_or(0);
        }
        if kind.as_deref() != Some("dayOff") {
            for w in hours.iter().filter(|w| w["weekday"] == weekday) {
                out.push((
                    wall(date.and_time(clock(text(&w["start"]))?), tz),
                    wall(date.and_time(clock(text(&w["end"]))?), tz),
                ));
            }
        }
        date = date.succ_opt().unwrap();
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn old_unlimited_series_skips_to_query_but_counted_series_keeps_its_count() {
        let mut body = json!({"when":{"start":"1900-01-01T09:00:00Z",
            "end":"1900-01-01T10:00:00Z","timezone":"UTC"},"repeat":{"rrule":"FREQ=DAILY"}});
        let start = instant("2099-01-01T00:00:00Z").unwrap();
        let window = start..start + 2 * DAY;
        let mut keys = Vec::new();
        let mut budget = ExpansionBudget {
            days: 10,
            instances: 10,
        };
        instances_in(&body, window.clone(), &mut budget, |when, _| {
            keys.push(key(&when).unwrap());
            true
        })
        .unwrap();
        assert!(keys.contains(&"2099-01-01T09:00:00.000Z".to_owned()));

        body["repeat"]["rrule"] = json!("FREQ=DAILY;COUNT=2");
        instances_in(&body, window.clone(), &mut budget, |_, _| {
            panic!("An exhausted counted rule cannot have future occurrences")
        })
        .unwrap();
        body["repeat"]["rrule"] = json!("FREQ=DAILY;COUNT=100");
        let mut budget = ExpansionBudget {
            days: 10,
            instances: 10,
        };
        assert_eq!(
            instances_in(&body, window, &mut budget, |_, _| true)
                .unwrap_err()
                .to_string(),
            "Recurrence scan limit exceeded"
        );
    }
}

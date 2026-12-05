use crate::{
    db::{Result, error, int, iso, items, text},
    lunar,
    rrule::Rule,
};
use chrono::{
    DateTime, Datelike, Days, Duration, LocalResult, NaiveDate, NaiveDateTime, NaiveTime, TimeZone,
};
use chrono_tz::Tz;
use serde_json::{Value, json};
use std::collections::HashSet;

pub const MINUTE: i64 = 60_000;
pub const DAY: i64 = 86_400_000;
pub const FAR_END: i64 = 253_402_214_400_000;

pub fn zone(s: &str) -> Result<Tz> {
    s.parse().or_else(|_| {
        chrono_tz::TZ_VARIANTS
            .iter()
            .copied()
            .find(|tz| tz.name().eq_ignore_ascii_case(s))
            .ok_or_else(|| error(422, format!("Unsupported time zone {s}")))
    })
}

pub fn date(s: &str) -> Result<NaiveDate> {
    let parsed: NaiveDate = s.parse().map_err(|_| error(422, "Invalid date"))?;
    if parsed.to_string() != s {
        return Err(error(422, "Invalid date"));
    }
    Ok(parsed)
}

pub fn instant(s: &str) -> Result<i64> {
    DateTime::parse_from_rfc3339(s)
        .map(|d| d.timestamp_millis())
        .map_err(|_| error(422, "Invalid date-time"))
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
        Ok(iso(instant(text(&w["start"]))?))
    } else {
        Ok(text(&w["startDate"]).to_owned())
    }
}

pub fn validate(body: &Value) -> Result<()> {
    let w = &body["when"];
    let tz = zone(text(&w["timezone"]))?;
    let (a, b) = bounds(w)?;
    if a >= b {
        return Err(error(422, "End must follow start"));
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
            return Err(error(422, "Invalid guest or resource"));
        }
    }
    let repeat = &body["repeat"];
    if let Some(rrule) = repeat["rrule"].as_str() {
        Rule::parse(rrule)?;
    } else if !repeat.is_null() {
        let timed = w.get("start").is_some();
        if (repeat["frequency"] == "yearly") != repeat.get("month").is_some()
            || (timed && w["timezone"] != "Asia/Ho_Chi_Minh")
        {
            return Err(error(422, "Invalid lunar recurrence"));
        }
        lunar::solar_to_lunar(if timed {
            local(a, tz).date()
        } else {
            date(text(&w["startDate"]))?
        })?;
    }
    Ok(())
}

pub fn instances(
    body: &Value,
    end: i64,
    mut visit: impl FnMut(Value, usize) -> bool,
) -> Result<()> {
    let w = &body["when"];
    let repeat = &body["repeat"];
    let (start, finish) = bounds(w)?;
    if start >= end {
        return Ok(());
    }
    if repeat.is_null() {
        visit(w.clone(), 0);
        return Ok(());
    }
    let tz = zone(text(&w["timezone"]))?;
    let timed = w.get("start").is_some();
    let first = local(start, tz);
    let civil_days = if timed {
        Days::new(0)
    } else {
        Days::new((date(text(&w["endDate"]))? - date(text(&w["startDate"]))?).num_days() as u64)
    };
    let mut index = 0;
    let mut candidate = |dt: NaiveDateTime| {
        let ms = if dt == first { start } else { wall(dt, tz) };
        if local(ms, tz) != dt {
            return true;
        }
        if ms >= end {
            return false;
        }
        let next = if timed {
            json!({"start": iso(ms), "end": iso(ms + finish - start), "timezone": w["timezone"]})
        } else {
            let Some(finish) = dt.date().checked_add_days(civil_days) else {
                return false;
            };
            json!({"startDate": dt.date().to_string(), "endDate": finish.to_string(), "timezone": w["timezone"]})
        };
        let go = visit(next, index);
        index += 1;
        go
    };
    if let Some(rrule) = repeat["rrule"].as_str() {
        let rule = Rule::parse(rrule)?;
        let mut dt = first;
        let mut accepted = 0;
        let limit = end.min(FAR_END).saturating_add(2 * DAY);
        while dt.and_utc().timestamp_millis() <= limit && dt.year() <= 9999 {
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
                if !candidate(dt) {
                    break;
                }
            }
            dt += Duration::days(1);
        }
    } else {
        let mut dt = first;
        while dt.and_utc().timestamp_millis() < end.saturating_add(2 * DAY) && dt.year() < 2100 {
            let civil = dt.date();
            if repeat["until"]
                .as_str()
                .is_some_and(|until| civil.to_string().as_str() > until)
            {
                break;
            }
            let l = lunar::solar_to_lunar(civil)?;
            if i64::from(l.day) == int(&repeat["day"])
                && (repeat["frequency"] == "monthly" || i64::from(l.month) == int(&repeat["month"]))
                && (repeat["leapMonth"] == "both" || l.leap == (repeat["leapMonth"] == "leap"))
                && !candidate(dt)
            {
                break;
            }
            dt += Duration::days(1);
        }
    }
    Ok(())
}

pub fn clock(s: &str) -> Result<NaiveTime> {
    let t = NaiveTime::parse_from_str(s, "%H:%M").map_err(|_| error(422, "Invalid time"))?;
    if t.format("%H:%M").to_string() != s {
        return Err(error(422, "Invalid time"));
    }
    Ok(t)
}

pub fn validate_hours(values: &Value) -> Result<()> {
    for w in items(values) {
        if clock(text(&w["start"]))? >= clock(text(&w["end"]))? {
            return Err(error(422, "Invalid working hours"));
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

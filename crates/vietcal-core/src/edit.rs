//! What saving the form of one occurrence means for a repeating series.
//!
//! All values are event inputs as JSON: `base` is the stored series, `shown` is what the
//! form was filled with for that occurrence and `edited` is what the user saved.

use crate::{
    Result, lunar, time,
    value::{iso, text},
};
use chrono::{Duration, NaiveDateTime, NaiveTime};
use serde_json::{Map, Value, json};

const WEEKDAYS: [&str; 7] = ["MO", "TU", "WE", "TH", "FR", "SA", "SU"];

struct Span {
    start: NaiveDateTime,
    end: NaiveDateTime,
    all_day: bool,
}

fn span(when: &Value) -> Result<Span> {
    let zone = time::zone(text(&when["timezone"]))?;
    let all_day = when.get("start").is_none();
    let (start, end) = if all_day {
        (
            time::date(text(&when["startDate"]))?.and_time(NaiveTime::MIN),
            time::date(text(&when["endDate"]))?.and_time(NaiveTime::MIN),
        )
    } else {
        let (start, end) = time::bounds(when)?;
        (time::local(start, zone), time::local(end, zone))
    };
    Ok(Span {
        start,
        end,
        all_day,
    })
}

fn when_of(span: &Span, zone: &Value) -> Result<Value> {
    Ok(if span.all_day {
        json!({"startDate": span.start.date().to_string(), "endDate": span.end.date().to_string(), "timezone": zone})
    } else {
        let tz = time::zone(text(zone))?;
        json!({"start": iso(time::wall(span.start, tz))?, "end": iso(time::wall(span.end, tz))?, "timezone": zone})
    })
}

/// The time span of the occurrence the series generates at `key`.
pub fn slot_when(series_when: &Value, key: &str) -> Result<Value> {
    let zone = &series_when["timezone"];
    if series_when.get("start").is_some() {
        let (start, end) = time::bounds(series_when)?;
        let slot = time::instant(key)?;
        Ok(json!({"start": iso(slot)?, "end": iso(slot + end - start)?, "timezone": zone}))
    } else {
        let series = span(series_when)?;
        let start = time::date(key)?.and_time(NaiveTime::MIN);
        when_of(
            &Span {
                start,
                end: start + (series.end - series.start),
                all_day: true,
            },
            zone,
        )
    }
}

/// Move `base` by the civil difference the user made between `shown` and `edited`.
fn moved_when(base: &Value, shown: &Value, edited: &Value) -> Result<Value> {
    if shown == edited {
        return Ok(base.clone());
    }
    let (base_span, shown, after) = (span(base)?, span(shown)?, span(edited)?);
    let start = if after.all_day == shown.all_day && after.all_day == base_span.all_day {
        base_span.start + (after.start - shown.start)
    } else {
        let days = (after.start.date() - shown.start.date()).num_days();
        (base_span.start.date() + Duration::days(days)).and_time(after.start.time())
    };
    when_of(
        &Span {
            start,
            end: start + (after.end - after.start),
            all_day: after.all_day,
        },
        &edited["timezone"],
    )
}

/// Keep a rule that names days in step with an occurrence moved from `shown` to `edited`.
/// `slot` is the time the rule generated for that occurrence.
fn moved_repeat(repeat: &mut Value, slot: &Value, shown: &Value, edited: &Value) -> Result<()> {
    let days = (span(edited)?.start.date() - span(shown)?.start.date()).num_days();
    if days == 0 || repeat.is_null() {
        return Ok(());
    }
    if let Some(rule) = repeat["rrule"].as_str() {
        let weekly = rule.starts_with("FREQ=WEEKLY")
            && !rule.split(';').any(|p| p == "BYDAY=MO,TU,WE,TH,FR");
        let parts: Vec<String> = rule
            .split(';')
            .map(|part| {
                if let Some(list) = part.strip_prefix("BYDAY=")
                    && weekly
                {
                    let moved: Vec<_> = list
                        .split(',')
                        .map(|day| {
                            WEEKDAYS
                                .iter()
                                .position(|name| *name == day)
                                .map_or(day, |i| WEEKDAYS[(i as i64 + days).rem_euclid(7) as usize])
                        })
                        .collect();
                    format!("BYDAY={}", moved.join(","))
                } else if let Some(until) = part.strip_prefix("UNTIL=")
                    && let Some(date) = until
                        .get(..8)
                        .and_then(|d| chrono::NaiveDate::parse_from_str(d, "%Y%m%d").ok())
                {
                    format!(
                        "UNTIL={}{}",
                        (date + Duration::days(days)).format("%Y%m%d"),
                        &until[8..]
                    )
                } else {
                    part.to_owned()
                }
            })
            .collect();
        repeat["rrule"] = json!(parts.join(";"));
    } else {
        // From the occurrence, not the series start, which need not fall on the rule's date.
        let moved = lunar::solar_to_lunar(span(slot)?.start.date() + Duration::days(days))?;
        repeat["day"] = json!(moved.day);
        if repeat.get("month").is_some_and(|m| !m.is_null()) {
            repeat["month"] = json!(moved.month);
        }
        if let Some(until) = repeat["until"].as_str().and_then(|u| time::date(u).ok()) {
            repeat["until"] = json!((until + Duration::days(days)).to_string());
        }
    }
    Ok(())
}

fn field_edit(base: &Value, shown: &Value, edited: &Value) -> Map<String, Value> {
    let mut out = base.as_object().cloned().unwrap_or_default();
    let keys: Vec<String> = [shown, edited]
        .iter()
        .filter_map(|v| v.as_object())
        .flat_map(|o| o.keys().cloned())
        .collect();
    for key in keys {
        if shown.get(&key) != edited.get(&key) {
            match edited.get(&key) {
                Some(value) => out.insert(key, value.clone()),
                None => out.remove(&key),
            };
        }
    }
    out
}

/// "All events" and "this and following": only what the user changed reaches the series.
/// `key` is the occurrence that was opened.
pub fn series_edit(
    series: &Value,
    shown: &Value,
    edited: &Value,
    key: &str,
    following: bool,
) -> Result<Value> {
    let slot = slot_when(&series["when"], key)?;
    let mut base = series.clone();
    if following {
        base["when"] = slot.clone();
    }
    let mut out = field_edit(&base, shown, edited);
    let when = moved_when(&base["when"], &shown["when"], &edited["when"])?;
    if shown.get("repeat") == edited.get("repeat")
        && let Some(repeat) = out.get_mut("repeat")
    {
        // The new series only gets the occurrences the old one has not used.
        if following {
            count_from(repeat, series, key)?;
        }
        moved_repeat(repeat, &slot, &shown["when"], &edited["when"])?;
    }
    out.insert("when".into(), when);
    Ok(Value::Object(out))
}

/// Lower `COUNT` by the occurrences of `series` before `key`.
fn count_from(repeat: &mut Value, series: &Value, key: &str) -> Result<()> {
    let Some(rule) = repeat["rrule"].as_str() else {
        return Ok(());
    };
    if !rule.split(';').any(|p| p.starts_with("COUNT=")) {
        return Ok(());
    }
    let mut before = 0;
    time::instances(series, time::FAR_END, |when, ordinal| {
        before = ordinal;
        time::key(&when).is_ok_and(|k| k != key)
    })?;
    let parts: Vec<String> = rule
        .split(';')
        .map(|part| {
            part.strip_prefix("COUNT=")
                .and_then(|value| value.parse::<usize>().ok())
                .map_or_else(
                    || part.to_owned(),
                    |count| format!("COUNT={}", count.saturating_sub(before).max(1)),
                )
        })
        .collect();
    repeat["rrule"] = json!(parts.join(";"));
    Ok(())
}

/// "This event only": `base` is the occurrence as stored now.
pub fn occurrence_edit(base: &Value, shown: &Value, edited: &Value) -> Value {
    Value::Object(field_edit(base, shown, edited))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn timed(start: &str, end: &str, zone: &str) -> Value {
        json!({"start": start, "end": end, "timezone": zone})
    }

    #[test]
    fn weekly_days_and_until_follow_a_moved_series() {
        let base = json!({"title": "a", "when": timed("2026-12-22T03:00:00Z", "2026-12-22T04:00:00Z", "Asia/Ho_Chi_Minh"),
            "repeat": {"rrule": "FREQ=WEEKLY;BYDAY=TU,TH;UNTIL=20270131T235959Z"}});
        let mut shown = base.clone();
        shown["when"] = slot_when(&base["when"], "2026-12-24T03:00:00.000Z").unwrap();
        let mut edited = shown.clone();
        edited["when"] = timed(
            "2026-12-25T03:00:00Z",
            "2026-12-25T04:00:00Z",
            "Asia/Ho_Chi_Minh",
        );
        let out = series_edit(&base, &shown, &edited, "2026-12-24T03:00:00.000Z", false).unwrap();
        assert_eq!(out["when"]["start"], "2026-12-23T03:00:00.000Z");
        assert_eq!(
            out["repeat"]["rrule"],
            "FREQ=WEEKLY;BYDAY=WE,FR;UNTIL=20270201T235959Z"
        );
        assert_eq!(out["title"], "a");
    }

    #[test]
    fn a_moved_series_keeps_its_wall_time_across_daylight_saving() {
        let zone = "America/New_York";
        let base = json!({"when": timed("2027-03-02T14:00:00.000Z", "2027-03-02T15:00:00.000Z", zone), "repeat": null});
        let mut shown = base.clone();
        shown["when"] = timed("2027-03-16T13:00:00Z", "2027-03-16T14:00:00Z", zone);
        let mut edited = shown.clone();
        edited["when"] = timed("2027-03-16T14:00:00Z", "2027-03-16T15:00:00Z", zone);
        let out = series_edit(&base, &shown, &edited, "2027-03-16T13:00:00.000Z", false).unwrap();
        assert_eq!(out["when"]["start"], "2027-03-02T15:00:00.000Z");
    }

    #[test]
    fn a_lunar_rule_follows_the_occurrence_that_was_moved() {
        // Series starts 2/12 lunar but repeats on 15/8; 6 October 2025 is one 15/8.
        let zone = "Asia/Ho_Chi_Minh";
        let base = json!({"when": timed("2025-01-01T02:00:00Z", "2025-01-01T03:00:00Z", zone),
            "repeat": {"frequency": "yearly", "day": 15, "month": 8, "leapMonth": "regular"}});
        let mut shown = base.clone();
        shown["when"] = timed("2025-10-06T02:00:00Z", "2025-10-06T03:00:00Z", zone);
        let mut edited = shown.clone();
        edited["when"] = timed("2025-10-07T02:00:00Z", "2025-10-07T03:00:00Z", zone);
        let out = series_edit(&base, &shown, &edited, "2025-10-06T02:00:00.000Z", false).unwrap();
        assert_eq!(out["repeat"]["day"], 16);
        assert_eq!(out["repeat"]["month"], 8);
    }
}

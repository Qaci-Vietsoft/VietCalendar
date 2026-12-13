use crate::{
    time::{self, DAY, FAR_END},
    {
        Result, error,
        value::{flag, int, iso, items, text},
    },
};
use chrono::{NaiveDate, NaiveDateTime, Offset, TimeZone};
use regex::Regex;
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, HashMap, HashSet},
    sync::LazyLock,
};

const LUNAR: &str = "X-VIETCALENDAR-LUNAR";

pub fn escape(s: &str) -> String {
    s.replace('\\', "\\\\")
        .replace("\r\n", "\n")
        .replace(['\r', '\n'], "\\n")
        .replace(',', "\\,")
        .replace(';', "\\;")
}

fn unescape(s: &str) -> String {
    static ESCAPED: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\\([\\;,nN])").unwrap());
    ESCAPED
        .replace_all(s, |m: &regex::Captures<'_>| match &m[1] {
            "n" | "N" => "\n".to_owned(),
            s => s.to_owned(),
        })
        .into_owned()
}

pub fn lines(lines: Vec<String>) -> String {
    let mut output = String::new();
    for line in lines {
        let mut used = 0;
        for ch in line.chars() {
            if used + ch.len_utf8() > 75 {
                output.push_str("\r\n ");
                used = 1;
            }
            output.push(ch);
            used += ch.len_utf8();
        }
        output.push_str("\r\n");
    }
    output
}

pub fn utc_stamp(ms: i64) -> String {
    time::local(ms, chrono_tz::UTC)
        .format("%Y%m%dT%H%M%SZ")
        .to_string()
}

pub fn normalize_tzid(zone: &str) -> &str {
    match zone.trim() {
        "SE Asia Standard Time" | "Bangkok Standard Time" => "Asia/Ho_Chi_Minh",
        "UTC" | "Coordinated Universal Time" | "GMT" => "UTC",
        "Pacific Standard Time" => "America/Los_Angeles",
        "Mountain Standard Time" => "America/Denver",
        "Central Standard Time" => "America/Chicago",
        "Eastern Standard Time" => "America/New_York",
        "GMT Standard Time" | "Greenwich Standard Time" => "Europe/London",
        "W. Europe Standard Time" | "Central Europe Standard Time" => "Europe/Berlin",
        "Romance Standard Time" => "Europe/Paris",
        "Tokyo Standard Time" => "Asia/Tokyo",
        "Singapore Standard Time" => "Asia/Singapore",
        "China Standard Time" => "Asia/Shanghai",
        "Korea Standard Time" => "Asia/Seoul",
        "India Standard Time" => "Asia/Kolkata",
        "AUS Eastern Standard Time" => "Australia/Sydney",
        other => other,
    }
}

/// Emit an RFC 5545 `VTIMEZONE` component for a non-UTC IANA timezone so Gmail/Google Calendar
/// resolves `TZID=...` properties reliably.
pub fn vtimezone_block(zone: &str) -> Option<Vec<String>> {
    let zone = normalize_tzid(zone);
    if zone == "UTC" {
        return None;
    }
    let tz: chrono_tz::Tz = zone.parse().ok()?;
    let probe = NaiveDate::from_ymd_opt(2026, 1, 15)?.and_hms_opt(12, 0, 0)?;
    let offset_secs = tz.offset_from_utc_datetime(&probe).fix().local_minus_utc();
    let sign = if offset_secs >= 0 { '+' } else { '-' };
    let abs = offset_secs.abs();
    let hours = abs / 3600;
    let mins = (abs % 3600) / 60;
    let offset_str = format!("{sign}{hours:02}{mins:02}");
    let tzname = if mins == 0 {
        format!("{sign}{hours:02}")
    } else {
        offset_str.clone()
    };
    Some(vec![
        "BEGIN:VTIMEZONE".into(),
        format!("TZID:{zone}"),
        format!("X-LIC-LOCATION:{zone}"),
        "BEGIN:STANDARD".into(),
        format!("TZOFFSETFROM:{offset_str}"),
        format!("TZOFFSETTO:{offset_str}"),
        format!("TZNAME:{tzname}"),
        "DTSTART:19700101T000000".into(),
        "END:STANDARD".into(),
        "END:VTIMEZONE".into(),
    ])
}

pub fn time_prop(name: &str, value: &str, zone: &str) -> Result<String> {
    if !value.contains('T') {
        return Ok(format!("{name};VALUE=DATE:{}", value.replace('-', "")));
    }
    let ms = time::instant(value)?;
    if zone == "UTC" {
        return Ok(format!("{name}:{}", utc_stamp(ms)));
    }
    Ok(format!(
        "{name};TZID={zone}:{}",
        time::local(ms, time::zone(zone)?).format("%Y%m%dT%H%M%S")
    ))
}

pub fn describe(body: &Value, out: &mut Vec<String>) -> Result<()> {
    let w = &body["when"];
    let zone = text(&w["timezone"]);
    if let Some(start) = w["start"].as_str() {
        out.push(time_prop("DTSTART", start, zone)?);
        out.push(time_prop("DTEND", text(&w["end"]), zone)?);
    } else {
        out.push(time_prop("DTSTART", text(&w["startDate"]), zone)?);
        out.push(time_prop("DTEND", text(&w["endDate"]), zone)?);
        out.push(format!("X-VIETCALENDAR-TZID:{zone}"));
    }
    details(body, out);
    out.push(
        if flag(&body["busy"]) {
            "TRANSP:OPAQUE"
        } else {
            "TRANSP:TRANSPARENT"
        }
        .into(),
    );
    if body["kind"] != "event" {
        out.push(format!("X-VIETCALENDAR-KIND:{}", text(&body["kind"])));
    }
    Ok(())
}

pub fn details(body: &Value, out: &mut Vec<String>) {
    for (name, key) in [
        ("SUMMARY", "title"),
        ("LOCATION", "location"),
        ("DESCRIPTION", "description"),
    ] {
        let value = text(&body[key]);
        if !value.is_empty() {
            out.push(format!("{name}:{}", escape(value)));
        }
    }
}

fn alarms(body: &Value, out: &mut Vec<String>) {
    for r in items(&body["reminders"]) {
        out.extend([
            "BEGIN:VALARM".into(),
            if r["channel"] == "email" {
                "ACTION:EMAIL"
            } else {
                "ACTION:DISPLAY"
            }
            .into(),
            format!("TRIGGER:-PT{}M", int(&r["minutesBefore"])),
            format!("DESCRIPTION:{}", escape(text(&body["title"]))),
            "END:VALARM".into(),
        ]);
    }
}

pub fn recurrence(body: &Value, stop: Option<&str>, out: &mut Vec<String>) -> Result<bool> {
    let repeat = &body["repeat"];
    if repeat.is_null() {
        return Ok(stop.is_none_or(|s| time::key(&body["when"]).is_ok_and(|key| key.as_str() < s)));
    }
    if let Some(rule) = repeat["rrule"].as_str() {
        if let Some(stop) = stop {
            let mut count = 0;
            time::instances(body, FAR_END, |w, _| {
                if time::key(&w).unwrap().as_str() >= stop {
                    return false;
                }
                count += 1;
                true
            })?;
            if count == 0 {
                return Ok(false);
            }
            let rule = rule
                .split(';')
                .filter(|p| !p.starts_with("COUNT=") && !p.starts_with("UNTIL="))
                .collect::<Vec<_>>()
                .join(";");
            out.push(format!("RRULE:{rule};COUNT={count}"));
        } else {
            out.push(format!("RRULE:{rule}"));
        }
    } else {
        let mut rule = repeat.clone();
        if let Some(stop) = stop {
            let stop = if stop.contains('T') {
                time::local(
                    time::instant(stop)?,
                    time::zone(text(&body["when"]["timezone"]))?,
                )
                .date()
            } else {
                time::date(stop)?
            };
            let until = stop.pred_opt().unwrap().to_string();
            if rule["until"]
                .as_str()
                .is_none_or(|old| old > until.as_str())
            {
                rule["until"] = json!(until);
            }
        }
        out.push(format!("{LUNAR};X-VERSION=1:{}", escape(&rule.to_string())));
    }
    Ok(true)
}

/// An event series and its ordered occurrence exceptions for ICS export.
pub struct ExportEvent {
    pub uid: String,
    pub sequence: i64,
    pub body: Value,
    pub stop: Option<String>,
    pub exceptions: Vec<Value>,
}

pub fn serialize(events: &[ExportEvent], stamp: i64) -> Result<String> {
    let now = utc_stamp(stamp);
    let mut out = vec![
        "BEGIN:VCALENDAR".into(),
        "VERSION:2.0".into(),
        "PRODID:-//VietCalendar//EN".into(),
        "CALSCALE:GREGORIAN".into(),
    ];
    for event in events {
        let body = &event.body;
        let zone = text(&body["when"]["timezone"]);
        let stop = event.stop.as_deref();
        let exceptions: Vec<_> = event
            .exceptions
            .iter()
            .filter(|e| stop.is_none_or(|s| text(&e["instance_key"]) < s))
            .collect();
        let head = [
            "BEGIN:VEVENT".into(),
            format!("UID:{}", escape(&event.uid)),
            format!("DTSTAMP:{now}"),
            format!("SEQUENCE:{}", event.sequence),
        ];
        let mut rule = Vec::new();
        if !recurrence(body, stop, &mut rule)? {
            continue;
        }
        out.extend(head.clone());
        describe(body, &mut out)?;
        out.extend(rule);
        for e in &exceptions {
            if e["replacement"].is_null() {
                out.push(time_prop("EXDATE", text(&e["instance_key"]), zone)?);
            }
        }
        alarms(body, &mut out);
        out.push("END:VEVENT".into());
        for e in exceptions {
            let replacement = &e["replacement"];
            if replacement.is_null() {
                continue;
            }
            out.extend(head.clone());
            out.push(time_prop("RECURRENCE-ID", text(&e["instance_key"]), zone)?);
            describe(replacement, &mut out)?;
            alarms(replacement, &mut out);
            out.push("END:VEVENT".into());
        }
    }
    out.push("END:VCALENDAR".into());
    Ok(lines(out))
}

struct Prop {
    name: String,
    params: HashMap<String, String>,
    value: String,
}

#[derive(Default)]
struct Component {
    props: Vec<Prop>,
    alarms: Vec<Vec<Prop>>,
}

impl Component {
    fn get(&self, name: &str) -> Option<&Prop> {
        self.props.iter().find(|p| p.name == name)
    }
    fn value(&self, name: &str) -> Option<&str> {
        self.get(name).map(|p| p.value.as_str())
    }
}

fn parse_line(line: &str) -> Result<Prop> {
    let mut quoted = false;
    let colon = line
        .char_indices()
        .find_map(|(i, ch)| {
            if ch == '"' {
                quoted = !quoted;
            }
            (ch == ':' && !quoted).then_some(i)
        })
        .ok_or_else(|| {
            error(format!(
                "Malformed line: {}",
                line.chars().take(40).collect::<String>()
            ))
        })?;
    let mut head = line[..colon].split(';');
    let name = head.next().unwrap().to_uppercase();
    let params = head
        .filter_map(|p| p.split_once('='))
        .filter(|(key, _)| !key.is_empty())
        .map(|(k, v)| (k.to_uppercase(), v.trim_matches('"').to_owned()))
        .collect();
    Ok(Prop {
        name,
        params,
        value: line[colon + 1..].to_owned(),
    })
}

fn parse(source: &str) -> Result<Vec<Component>> {
    Ok(parse_with_method(source)?.1)
}

fn parse_with_method(source: &str) -> Result<(Option<String>, Vec<Component>)> {
    let mut lines: Vec<String> = Vec::new();
    for line in source.lines() {
        if let Some(rest) = line.strip_prefix([' ', '\t'])
            && let Some(previous) = lines.last_mut()
        {
            previous.push_str(rest);
        } else {
            lines.push(line.to_owned());
        }
    }
    let mut lines = lines
        .iter()
        .filter(|line| !line.trim().is_empty())
        .peekable();
    if !lines
        .peek()
        .is_some_and(|line| line.trim().eq_ignore_ascii_case("BEGIN:VCALENDAR"))
    {
        return Err(error("Not an iCalendar file"));
    }
    let mut stack = Vec::new();
    let mut events = Vec::new();
    let mut method = None;
    let mut current = None::<Component>;
    for line in lines {
        let p = parse_line(line)?;
        match p.name.as_str() {
            "BEGIN" => {
                let kind = p.value.to_uppercase();
                match kind.as_str() {
                    "VEVENT" if current.is_none() => current = Some(Component::default()),
                    "VEVENT" => return Err(error("Nested VEVENT")),
                    "VALARM" => {
                        if let Some(c) = &mut current {
                            c.alarms.push(Vec::new());
                        }
                    }
                    _ => {}
                }
                stack.push(kind);
            }
            "END" => {
                let kind = p.value.to_uppercase();
                if stack.pop().as_deref() != Some(&kind) {
                    return Err(error(format!("Unbalanced {}", p.value)));
                }
                if kind == "VEVENT" {
                    events.push(current.take().unwrap());
                }
            }
            _ => {
                if current.is_none()
                    && stack.last().map(String::as_str) == Some("VCALENDAR")
                    && p.name == "METHOD"
                {
                    method = Some(p.value.trim().to_uppercase());
                } else if let Some(c) = &mut current {
                    match stack.last().map(String::as_str) {
                        Some("VEVENT") => c.props.push(p),
                        Some("VALARM") => c.alarms.last_mut().unwrap().push(p),
                        _ => {}
                    }
                }
            }
        }
    }
    if let Some(last) = stack.last() {
        return Err(error(format!("Unterminated {last}")));
    }
    Ok((method, events))
}

enum IcalTime {
    Date(NaiveDate),
    Instant(i64),
}

impl IcalTime {
    fn key(self) -> Result<String> {
        match self {
            Self::Date(d) => Ok(d.to_string()),
            Self::Instant(t) => iso(t),
        }
    }
}

fn read_time<'a>(p: &'a Prop, zone: &'a str, value: &'a str) -> Result<(IcalTime, &'a str)> {
    if p.params.get("VALUE").is_some_and(|v| v == "DATE")
        || (value.len() == 8 && value.bytes().all(|b| b.is_ascii_digit()))
    {
        let date = NaiveDate::parse_from_str(value, "%Y%m%d")
            .map_err(|_| error(format!("Invalid date {value}")))?;
        return Ok((IcalTime::Date(date), zone));
    }
    let utc = value.ends_with('Z');
    let stamp = value.strip_suffix('Z').unwrap_or(value);
    let dt = NaiveDateTime::parse_from_str(stamp, "%Y%m%dT%H%M%S")
        .map_err(|_| error(format!("Invalid date-time {value}")))?;
    let zone = if utc {
        "UTC"
    } else {
        p.params
            .get("TZID")
            .map(|z| normalize_tzid(z.as_str()))
            .unwrap_or_else(|| normalize_tzid(zone))
    };
    Ok((IcalTime::Instant(time::wall(dt, time::zone(zone)?)), zone))
}

fn duration(source: &str) -> Result<i64> {
    static DURATION: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"^([+-])?P(?:(\d+)W)?(?:(\d+)D)?(?:T(?:(\d+)H)?(?:(\d+)M)?(?:(\d+)S)?)?$")
            .unwrap()
    });
    let invalid = || error(format!("Invalid duration {source}"));
    let m = DURATION
        .captures(source)
        .filter(|_| !source.ends_with(['P', 'T']))
        .ok_or_else(invalid)?;
    let mut total = 0_i64;
    for (i, unit) in [7 * DAY, DAY, 3_600_000, 60_000, 1_000]
        .into_iter()
        .enumerate()
    {
        if let Some(n) = m.get(i + 2) {
            let ms = n
                .as_str()
                .parse::<i64>()
                .ok()
                .and_then(|n| n.checked_mul(unit))
                .ok_or_else(invalid)?;
            total = total.checked_add(ms).ok_or_else(invalid)?;
        }
    }
    if m.get(1).is_some_and(|s| s.as_str() == "-") {
        total = -total;
    }
    Ok(total)
}

fn build(c: &Component, calendar: &str, fallback: &str, base: Option<&Value>) -> Result<Value> {
    let dtstart = c.get("DTSTART").ok_or_else(|| error("Missing DTSTART"))?;
    let zone = c
        .value("X-VIETCALENDAR-TZID")
        .or_else(|| base.and_then(|b| b["when"]["timezone"].as_str()))
        .unwrap_or(fallback);
    time::zone(zone)?;
    let (start, zone) = read_time(dtstart, zone, &dtstart.value)?;
    let end = c
        .get("DTEND")
        .map(|p| read_time(p, zone, &p.value).map(|(v, _)| v))
        .transpose()?;
    let dur = c
        .value("DURATION")
        .filter(|_| end.is_none())
        .map(duration)
        .transpose()?;
    let when = match start {
        IcalTime::Date(start) => {
            let finish = match end {
                Some(IcalTime::Date(d)) => d,
                Some(_) => return Err(error("DTEND must be a date")),
                None => chrono::Duration::try_days(dur.unwrap_or(DAY).div_euclid(DAY))
                    .and_then(|duration| start.checked_add_signed(duration))
                    .ok_or_else(|| error("Invalid duration"))?,
            };
            json!({"startDate":start.to_string(),"endDate":finish.to_string(),"timezone":zone})
        }
        IcalTime::Instant(start) => {
            let finish = match end {
                Some(IcalTime::Instant(t)) => t,
                Some(_) => return Err(error("DTEND must be a date-time")),
                None => start
                    .checked_add(dur.unwrap_or(3_600_000))
                    .filter(|t| chrono::DateTime::from_timestamp_millis(*t).is_some())
                    .ok_or_else(|| error("Invalid duration"))?,
            };
            json!({"start":iso(start)?,"end":iso(finish)?,"timezone":zone})
        }
    };
    let mut reminders = Vec::new();
    let mut seen = HashSet::new();
    for alarm in &c.alarms {
        let Some(trigger) = alarm.iter().find(|p| p.name == "TRIGGER") else {
            continue;
        };
        if trigger
            .params
            .get("VALUE")
            .is_some_and(|v| v == "DATE-TIME")
            || trigger.params.get("RELATED").is_some_and(|v| v == "END")
        {
            continue;
        }
        let minutes = (30_000 - i128::from(duration(&trigger.value)?)).div_euclid(60_000) as i64;
        let email = alarm
            .iter()
            .find(|p| p.name == "ACTION")
            .is_some_and(|p| p.value.eq_ignore_ascii_case("EMAIL"));
        let channel = if email { "email" } else { "inApp" };
        if minutes >= 0 && seen.insert((channel, minutes)) {
            reminders.push(json!({"channel":channel,"minutesBefore":minutes}));
        }
    }
    let inherited = |field| base.and_then(|b| b[field].as_str()).unwrap_or("");
    let title = c
        .value("SUMMARY")
        .map(unescape)
        .unwrap_or_else(|| inherited("title").to_owned());
    let title = if title.trim().is_empty() {
        "(không tiêu đề)".to_owned()
    } else {
        title
    };
    let kind = c
        .value("X-VIETCALENDAR-KIND")
        .filter(|v| ["event", "focus", "outOfOffice"].contains(v))
        .or_else(|| base.and_then(|b| b["kind"].as_str()))
        .unwrap_or("event");
    let busy = c
        .value("TRANSP")
        .map(|v| !v.eq_ignore_ascii_case("TRANSPARENT"))
        .unwrap_or_else(|| base.is_none_or(|b| flag(&b["busy"])));
    let mut body = json!({"calendarId":calendar,"title":title,"when":when,"kind":kind,"busy":busy,"guests":[],"resourceIds":[],
        "reminders":base.filter(|_| c.alarms.is_empty()).map_or_else(|| json!(reminders),|b| b["reminders"].clone())});
    for (name, key) in [("DESCRIPTION", "description"), ("LOCATION", "location")] {
        let v = c
            .value(name)
            .map(unescape)
            .unwrap_or_else(|| inherited(key).to_owned());
        if !v.is_empty() {
            body[key] = json!(v);
        }
    }
    if base.is_none() {
        if let Some(lunar) = c.value(LUNAR) {
            let invalid = || error("Invalid lunar rule");
            let raw: Value = serde_json::from_str(&unescape(lunar)).map_err(|_| invalid())?;
            if !matches!(text(&raw["frequency"]), "monthly" | "yearly")
                || !matches!(text(&raw["leapMonth"]), "regular" | "leap" | "both")
                || !(1..=30).contains(&int(&raw["day"]))
                || raw
                    .get("month")
                    .is_some_and(|m| !(1..=12).contains(&int(m)))
                || raw
                    .get("until")
                    .is_some_and(|v| time::date(text(v)).is_err())
            {
                return Err(invalid());
            }
            let mut rule =
                json!({"frequency":raw["frequency"],"day":raw["day"],"leapMonth":raw["leapMonth"]});
            for key in ["month", "until"] {
                if let Some(v) = raw.get(key) {
                    rule[key] = v.clone();
                }
            }
            body["repeat"] = rule;
        } else if let Some(rule) = c.value("RRULE") {
            let rule = rule
                .get(..6)
                .filter(|p| p.eq_ignore_ascii_case("RRULE:"))
                .map_or(rule, |_| &rule[6..]);
            body["repeat"] = json!({"rrule":rule});
        }
    }
    time::validate(&body)?;
    Ok(body)
}

#[derive(Default)]
struct Group {
    master: Option<Component>,
    overrides: Vec<Component>,
}

fn build_group(
    master: &Component,
    other: Vec<Component>,
    calendar: &str,
    fallback: &str,
    budget: &mut time::ExpansionBudget,
) -> Result<(Value, BTreeMap<String, Value>)> {
    let body = build(master, calendar, fallback, None)?;
    let zone = text(&body["when"]["timezone"]);
    let mut exceptions = BTreeMap::new();
    for p in master.props.iter().filter(|p| p.name == "EXDATE") {
        for v in p.value.split(',') {
            exceptions.insert(read_time(p, zone, v)?.0.key()?, Value::Null);
        }
    }
    for component in other {
        if body["repeat"].is_null() {
            return Err(error("Recurrence override on a single event"));
        }
        let rid = component.get("RECURRENCE-ID").unwrap();
        if rid.params.contains_key("RANGE") {
            return Err(error("Unsupported RANGE on RECURRENCE-ID"));
        }
        let replacement = if component
            .value("STATUS")
            .is_some_and(|v| v.eq_ignore_ascii_case("CANCELLED"))
        {
            Value::Null
        } else {
            build(&component, calendar, zone, Some(&body))?
        };
        exceptions.insert(read_time(rid, zone, &rid.value)?.0.key()?, replacement);
    }
    if exceptions.len() > 500 {
        return Err(error("A series can have at most 500 exceptions"));
    }
    if let Some((last, _)) = exceptions.last_key_value() {
        let limit = if last.contains('T') {
            time::instant(last)?
        } else {
            time::midnight(time::date(last)?, time::zone(zone)?)
        };
        let mut keys = HashSet::new();
        time::instances_in(&body, i64::MIN..limit + 2 * DAY, budget, |when, _| {
            let key = time::key(&when).unwrap();
            if exceptions.contains_key(&key) {
                keys.insert(key);
            }
            true
        })?;
        if let Some(k) = exceptions.keys().find(|k| !keys.contains(*k)) {
            return Err(error(format!(
                "Exception does not match an occurrence: {k}"
            )));
        }
    }
    Ok((body, exceptions))
}

pub type ImportEvent = (String, Value, BTreeMap<String, Value>);

pub fn parse_import(
    source: &str,
    calendar: &str,
    fallback: &str,
    missing_uid: impl FnMut() -> String,
) -> Result<Vec<ImportEvent>> {
    parse_calendar(source, calendar, fallback, 500, missing_uid)
}

/// Parse a fetched calendar snapshot under a separate component limit from interactive imports.
pub fn parse_subscription(
    source: &str,
    calendar: &str,
    fallback: &str,
) -> Result<Vec<ImportEvent>> {
    let events = parse_calendar(source, calendar, fallback, 10_000, String::new)?;
    if events.iter().any(|(uid, _, _)| uid.is_empty()) {
        return Err(error("A subscribed event requires a UID"));
    }
    Ok(events)
}

fn parse_calendar(
    source: &str,
    calendar: &str,
    fallback: &str,
    component_limit: usize,
    mut missing_uid: impl FnMut() -> String,
) -> Result<Vec<ImportEvent>> {
    let components = parse(source)?;
    if components.len() > component_limit {
        return Err(error(format!(
            "Calendar is limited to {component_limit} event components"
        )));
    }
    let mut groups = BTreeMap::<String, Group>::new();
    for c in components {
        for name in ["RDATE", "EXRULE"] {
            if c.get(name).is_some() {
                return Err(error(format!(
                    "Unsupported {name} in {}",
                    c.value("UID").unwrap_or("event")
                )));
            }
        }
        if c.props.iter().filter(|p| p.name == "RRULE").count() > 1 {
            return Err(error("Unsupported multiple RRULE"));
        }
        let uid = c
            .value("UID")
            .map(str::to_owned)
            .unwrap_or_else(&mut missing_uid);
        let group = groups.entry(uid.clone()).or_default();
        if c.get("RECURRENCE-ID").is_some() {
            group.overrides.push(c);
        } else if group.master.replace(c).is_some() {
            return Err(error(format!("Duplicate UID {uid}")));
        }
    }
    let mut prepared = Vec::with_capacity(groups.len());
    let mut budget = time::ExpansionBudget::default();
    for (uid, group) in groups {
        let master = group
            .master
            .ok_or_else(|| error(format!("Recurrence override without its series: {uid}")))?;
        let (body, exceptions) =
            build_group(&master, group.overrides, calendar, fallback, &mut budget)
                .map_err(|e| error(format!("{uid}: {e}")))?;
        prepared.push((uid, body, exceptions));
    }
    Ok(prepared)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImipAttendee {
    pub email: String,
    pub answer: &'static str,
    pub comment: Option<String>,
}

#[derive(Debug, Clone)]
pub struct ImipEvent {
    pub uid: String,
    pub organizer: Option<String>,
    pub organizer_name: Option<String>,
    pub attendees: Vec<ImipAttendee>,
    pub body: Option<Value>,
    pub exceptions: BTreeMap<String, Value>,
}

#[derive(Debug, Clone)]
pub struct ImipMessage {
    pub method: String,
    pub events: Vec<ImipEvent>,
}

fn extract_mailto(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    let addr = trimmed
        .strip_prefix("mailto:")
        .or_else(|| trimmed.strip_prefix("MAILTO:"))
        .unwrap_or(trimmed);
    let email = addr.trim().to_ascii_lowercase();
    email.contains('@').then_some(email)
}

fn map_partstat(partstat: Option<&str>) -> &'static str {
    match partstat.map(str::to_ascii_uppercase).as_deref() {
        Some("ACCEPTED") => "yes",
        Some("DECLINED") => "no",
        Some("TENTATIVE") => "maybe",
        _ => "pending",
    }
}

/// Parse an iMIP `.ics` payload (`METHOD:REQUEST`, `METHOD:REPLY`, `METHOD:CANCEL`, or `PUBLISH`).
pub fn parse_imip(
    source: &str,
    calendar: &str,
    fallback: &str,
    mut missing_uid: impl FnMut() -> String,
) -> Result<ImipMessage> {
    let (method, components) = parse_with_method(source)?;
    let method = method.unwrap_or_else(|| "PUBLISH".to_owned());
    if components.len() > 500 {
        return Err(error("Calendar import is limited to 500 event components"));
    }
    let mut groups = BTreeMap::<String, Group>::new();
    for c in components {
        let uid = c
            .value("UID")
            .map(str::to_owned)
            .unwrap_or_else(&mut missing_uid);
        let group = groups.entry(uid.clone()).or_default();
        if c.get("RECURRENCE-ID").is_some() {
            group.overrides.push(c);
        } else if group.master.replace(c).is_some() {
            return Err(error(format!("Duplicate UID {uid}")));
        }
    }
    let mut events = Vec::with_capacity(groups.len());
    let mut budget = time::ExpansionBudget::default();
    for (uid, group) in groups {
        let Some(master) = group.master else {
            continue;
        };
        let organizer_prop = master.get("ORGANIZER");
        let organizer = organizer_prop.and_then(|p| extract_mailto(&p.value));
        let organizer_name = organizer_prop.and_then(|p| p.params.get("CN").cloned());
        let comment = master.value("COMMENT").map(unescape);
        let attendees = master
            .props
            .iter()
            .filter(|p| p.name == "ATTENDEE")
            .filter_map(|p| {
                let email = extract_mailto(&p.value)?;
                let answer = map_partstat(p.params.get("PARTSTAT").map(String::as_str));
                Some(ImipAttendee {
                    email,
                    answer,
                    comment: comment.clone(),
                })
            })
            .collect();
        let (body, exceptions) = if master.get("DTSTART").is_some() {
            let (b, ex) = build_group(&master, group.overrides, calendar, fallback, &mut budget)
                .map_err(|e| error(format!("{uid}: {e}")))?;
            (Some(b), ex)
        } else {
            (None, BTreeMap::new())
        };
        events.push(ImipEvent {
            uid,
            organizer,
            organizer_name,
            attendees,
            body,
            exceptions,
        });
    }
    Ok(ImipMessage { method, events })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_windows_tzid_and_emits_vtimezone() {
        assert_eq!(normalize_tzid("SE Asia Standard Time"), "Asia/Ho_Chi_Minh");
        assert_eq!(normalize_tzid("Eastern Standard Time"), "America/New_York");
        let vtz = vtimezone_block("Asia/Ho_Chi_Minh").unwrap().join("\r\n");
        assert!(vtz.contains("BEGIN:VTIMEZONE"));
        assert!(vtz.contains("TZID:Asia/Ho_Chi_Minh"));
        assert!(vtz.contains("TZOFFSETTO:+0700"));
        assert!(vtimezone_block("UTC").is_none());

        let outlook_ics = "\
BEGIN:VCALENDAR\r\n\
VERSION:2.0\r\n\
PRODID:-//Microsoft Corporation//Outlook 16.0 MIMEDIR//EN\r\n\
BEGIN:VEVENT\r\n\
UID:outlook-win-tz-1\r\n\
DTSTART;TZID=SE Asia Standard Time:20261215T090000\r\n\
DTEND;TZID=SE Asia Standard Time:20261215T100000\r\n\
RRULE:FREQ=WEEKLY;COUNT=3\r\n\
EXDATE;TZID=SE Asia Standard Time:20261222T090000\r\n\
SUMMARY:Weekly Sync\r\n\
END:VEVENT\r\n\
END:VCALENDAR\r\n";
        let imported =
            parse_import(outlook_ics, "cal-1", "Asia/Ho_Chi_Minh", || "u1".into()).unwrap();
        assert_eq!(imported.len(), 1);
        assert_eq!(imported[0].1["when"]["timezone"], "Asia/Ho_Chi_Minh");
        assert_eq!(imported[0].1["repeat"]["rrule"], "FREQ=WEEKLY;COUNT=3");
        assert_eq!(imported[0].2.len(), 1);
    }

    #[test]
    fn parses_gmail_imip_request_and_reply_fixtures() {
        let gmail_request = "\
BEGIN:VCALENDAR\r\n\
PRODID:-//Google Inc//Google Calendar 70.9054//EN\r\n\
VERSION:2.0\r\n\
CALSCALE:GREGORIAN\r\n\
METHOD:REQUEST\r\n\
BEGIN:VTIMEZONE\r\n\
TZID:Asia/Ho_Chi_Minh\r\n\
BEGIN:STANDARD\r\n\
TZOFFSETFROM:+0700\r\n\
TZOFFSETTO:+0700\r\n\
TZNAME:+07\r\n\
DTSTART:19700101T000000\r\n\
END:STANDARD\r\n\
END:VTIMEZONE\r\n\
BEGIN:VEVENT\r\n\
DTSTART;TZID=Asia/Ho_Chi_Minh:20261218T140000\r\n\
DTEND;TZID=Asia/Ho_Chi_Minh:20261218T150000\r\n\
DTSTAMP:20261213T040000Z\r\n\
ORGANIZER;CN=Alice Gmail:mailto:alice@gmail.com\r\n\
UID:gmail-req-123@google.com\r\n\
ATTENDEE;CUTYPE=INDIVIDUAL;ROLE=REQ-PARTICIPANT;PARTSTAT=NEEDS-ACTION;RSVP=TRUE;CN=linh@vietcalendar.local:mailto:linh@vietcalendar.local\r\n\
SUMMARY:Google Calendar Invite\r\n\
LOCATION:Google Meet\r\n\
STATUS:CONFIRMED\r\n\
END:VEVENT\r\n\
END:VCALENDAR\r\n";

        let req = parse_imip(gmail_request, "cal-linh", "Asia/Ho_Chi_Minh", || "u".into()).unwrap();
        assert_eq!(req.method, "REQUEST");
        assert_eq!(req.events.len(), 1);
        assert_eq!(req.events[0].organizer.as_deref(), Some("alice@gmail.com"));
        assert_eq!(req.events[0].organizer_name.as_deref(), Some("Alice Gmail"));
        assert_eq!(req.events[0].attendees[0].answer, "pending");
        assert_eq!(
            req.events[0].body.as_ref().unwrap()["title"],
            "Google Calendar Invite"
        );

        let gmail_reply = "\
BEGIN:VCALENDAR\r\n\
PRODID:-//Google Inc//Google Calendar 70.9054//EN\r\n\
VERSION:2.0\r\n\
METHOD:REPLY\r\n\
BEGIN:VEVENT\r\n\
UID:vc-event-uid-999\r\n\
ORGANIZER:mailto:linh@vietcalendar.local\r\n\
ATTENDEE;PARTSTAT=ACCEPTED;CN=Guest Gmail:mailto:guest@gmail.com\r\n\
COMMENT:See you there\r\n\
END:VEVENT\r\n\
END:VCALENDAR\r\n";

        let reply = parse_imip(gmail_reply, "cal-linh", "Asia/Ho_Chi_Minh", || "u".into()).unwrap();
        assert_eq!(reply.method, "REPLY");
        assert_eq!(reply.events[0].uid, "vc-event-uid-999");
        assert_eq!(reply.events[0].attendees[0].email, "guest@gmail.com");
        assert_eq!(reply.events[0].attendees[0].answer, "yes");
        assert_eq!(
            reply.events[0].attendees[0].comment.as_deref(),
            Some("See you there")
        );
    }
}

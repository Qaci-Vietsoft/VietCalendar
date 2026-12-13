use crate::{
    alarms,
    db::*,
    invitations, lunar,
    routes::{access, calendars, rank},
    schedules,
    time::{self, DAY, FAR_END},
};
use chrono::Datelike;
use regex::Regex;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, HashMap, HashSet},
    sync::LazyLock,
};
use unicode_normalization::{UnicodeNormalization, char::is_combining_mark};

type Overrides = BTreeMap<String, Value>;

pub async fn overrides(db: &mut Db, id: &str) -> Result<Overrides> {
    Ok(q!(
        db,
        "SELECT instance_key,replacement FROM event_exception WHERE event_id=$1",
        id
    )
    .rows
    .into_iter()
    .map(|r| {
        (
            text(&r["instance_key"]).to_owned(),
            r["replacement"].clone(),
        )
    })
    .collect())
}

fn original(
    row: &Value,
    key: &str,
    budget: &mut time::ExpansionBudget,
) -> Result<Option<(Value, usize)>> {
    let stop = row["stop_key"].as_str();
    if stop.is_some_and(|s| key >= s) {
        return Ok(None);
    }
    let end = if key.contains('T') {
        time::instant(key)
    } else {
        time::date(key).map(|d| d.and_hms_opt(0, 0, 0).unwrap().and_utc().timestamp_millis())
    };
    let Ok(end) = end else {
        return Ok(None);
    };
    let mut selected = None;
    time::instances_in(&row["body"], i64::MIN..end + DAY, budget, |when, index| {
        if time::key(&when).as_deref().ok() == Some(key) {
            selected = Some((when, index));
            return false;
        }
        true
    })?;
    Ok(selected)
}

fn with_id(mut body: Value, id: &str) -> Value {
    body["id"] = json!(id);
    body
}

pub async fn route(
    db: &mut Db,
    user: &str,
    org: &str,
    method: &str,
    id: &str,
    body: &mut Value,
    query: &Value,
) -> Result<Value> {
    if method == "POST" || method == "PUT" {
        let resources = items(&body["resourceIds"]);
        if resources.iter().map(text).collect::<HashSet<_>>().len() != resources.len() {
            return Err(error(422, "Duplicate resource"));
        }
        if !resources.is_empty()
            && q!(
                db,
                "SELECT 1::text AS found FROM resource WHERE org_id=$1 AND id=ANY($2)",
                org,
                resources
            )
            .rows
            .len()
                != resources.len()
        {
            return Err(error(422, "Unknown resource"));
        }
        let mut guests: Vec<Value> = vec![];
        let mut indices = HashMap::new();
        for g in items(&body["guests"]) {
            let mut g = g.clone();
            let email = text(&g["email"]).to_lowercase();
            g["email"] = json!(email);
            let index = *indices.entry(email).or_insert(guests.len());
            if index == guests.len() {
                guests.push(g);
            } else {
                guests[index] = g;
            }
        }
        body["guests"] = json!(guests);
        if let Some(obj) = body.as_object_mut() {
            match obj.get("meetingUrl").and_then(Value::as_str).map(str::trim) {
                Some(raw) if !raw.is_empty() => {
                    let valid = vietcal_core::meeting::validate_meeting_url(raw)
                        .map_err(|e| error(422, e.to_string()))?;
                    obj.insert("meetingUrl".to_string(), json!(valid));
                }
                _ => {
                    obj.remove("meetingUrl");
                }
            }
        }
        time::validate(body)?;
        access(db, user, text(&body["calendarId"]), 3).await?;
    }
    change(db, user, method, id, body, query, None).await
}

pub async fn change(
    db: &mut Db,
    user: &str,
    method: &str,
    id: &str,
    body: &mut Value,
    query: &Value,
    manage_token: Option<&str>,
) -> Result<Value> {
    let result = write(db, user, method, id, body, query, manage_token).await?;
    if method != "GET" {
        let next = text(&result["id"]);
        for key in [id, if next != id { next } else { "" }]
            .into_iter()
            .filter(|s| !s.is_empty())
        {
            reserve(db, key).await?;
            alarms::invalidate(db, key).await?;
        }
    }
    Ok(result)
}

async fn write(
    db: &mut Db,
    user: &str,
    m: &str,
    id: &str,
    body: &mut Value,
    query: &Value,
    manage_token: Option<&str>,
) -> Result<Value> {
    let scope = text(&query["scope"]);
    let key = query["instanceKey"].as_str();
    if id.is_empty() {
        let row = q!(
            db,
            "INSERT INTO event(calendar_id,organizer_id,body) VALUES($1,$2,$3) RETURNING id",
            body["calendarId"],
            user,
            body
        )
        .first()
        .unwrap();
        let id = text(&row["id"]);
        invitations::notify(db, id, body, false, None, false).await?;
        return Ok(with_id(body.clone(), id));
    }
    let row = required(
        q!(db, "SELECT id,body,stop_key FROM event WHERE id=$1", id).first(),
        "Event unavailable",
    )?;
    let invited = m == "GET"
        && q!(
            db,
            "SELECT 1::text AS found FROM attendee a WHERE a.event_id=$1 AND a.user_id=$2 AND a.approval_status IN ('trusted', 'approved')",
            id,
            user
        )
        .count
            > 0;
    if !invited {
        access(
            db,
            user,
            text(&row["body"]["calendarId"]),
            if m == "GET" { 2 } else { 3 },
        )
        .await?;
    }
    if m != "GET" && ((scope == "all") != key.is_none()) {
        return Err(error(422, "Invalid edit scope and instance key"));
    }
    if m != "GET" {
        schedules::sync_event(db, id, m, body, scope, manage_token).await?;
    }
    let mut budget = time::ExpansionBudget::default();
    let selected = match key {
        Some(k) => Some(
            original(&row, k, &mut budget)?.ok_or_else(|| error(404, "Occurrence unavailable"))?,
        ),
        None => None,
    };
    let exceptions = overrides(db, id).await?;
    if m == "GET" {
        let mut event = row["body"].clone();
        if let (Some(key), Some((when, _))) = (key, selected) {
            match exceptions.get(key) {
                Some(v) if v.is_null() => return Err(error(404, "Cancelled occurrence")),
                Some(v) => event = v.clone(),
                None => event["when"] = when,
            }
        }
        return Ok(with_id(event, id));
    }
    if let (Some(key), Some((when, index))) = (key, selected) {
        if scope == "this" {
            if exceptions.len() >= 500 && !exceptions.contains_key(key) {
                return Err(error(422, "A series can have at most 500 exceptions"));
            }
            let replacement = if m == "DELETE" {
                let previous = exceptions
                    .get(key)
                    .filter(|v| !v.is_null())
                    .cloned()
                    .unwrap_or_else(|| {
                        let mut event = row["body"].clone();
                        event["when"] = when;
                        event
                    });
                // Mail uses the actual event values for this occurrence.
                invitations::notify(db, id, &previous, true, Some(key), false).await?;
                Value::Null
            } else {
                if body["calendarId"] != row["body"]["calendarId"] {
                    return Err(error(422, "A single occurrence must stay on its calendar"));
                }
                invitations::notify(db, id, body, false, Some(key), false).await?;
                body.clone()
            };
            q!(
                db,
                "INSERT INTO event_exception VALUES($1,$2,$3) ON CONFLICT(event_id,instance_key) DO UPDATE SET replacement=excluded.replacement",
                id,
                key,
                replacement
            );
            return Ok(if m == "DELETE" {
                Value::Null
            } else {
                with_id(replacement, id)
            });
        }
        if scope == "following" {
            if m == "PUT" {
                check_stop(&row, body)?;
            }
            if index == 0 {
                invitations::notify(db, id, &row["body"], true, None, false).await?;
            } else {
                let mut old = row["body"].clone();
                old["when"] = when;
                invitations::notify(db, id, &old, true, Some(key), true).await?;
                q!(db, "UPDATE event SET stop_key=$2 WHERE id=$1", id, key);
            }
            q!(
                db,
                "DELETE FROM event_exception WHERE event_id=$1 AND instance_key >= $2",
                id,
                key
            );
            if m == "DELETE" {
                if index == 0 {
                    q!(db, "DELETE FROM event WHERE id=$1", id);
                }
                return Ok(Value::Null);
            }
            if let Some(rule) = body["repeat"]["rrule"].as_str()
                && row["body"]["repeat"]["rrule"] == rule
            {
                static COUNT: LazyLock<Regex> =
                    LazyLock::new(|| Regex::new(r"COUNT=(\d+)").unwrap());
                body["repeat"]["rrule"] =
                    json!(COUNT.replace(rule, |caps: &regex::Captures<'_>| {
                        format!(
                            "COUNT={}",
                            caps[1]
                                .parse::<usize>()
                                .unwrap_or(usize::MAX)
                                .saturating_sub(index)
                                .max(1)
                        )
                    }));
            }
            let next = q!(db, "INSERT INTO event(calendar_id,organizer_id,body,stop_key) SELECT $2,organizer_id,$3,$4 FROM event WHERE id=$1 RETURNING id",
                id, body["calendarId"], body, row["stop_key"]).first().unwrap();
            let next = text(&next["id"]);
            let mut pending = BTreeMap::new();
            for (old_key, mut replacement) in exceptions {
                if old_key.as_str() >= key
                    && let Some((_, old_index)) = original(&row, &old_key, &mut budget)?
                {
                    if !replacement.is_null() {
                        replacement["calendarId"] = body["calendarId"].clone();
                        replacement["guests"] = body["guests"].clone();
                    }
                    pending.insert(old_index - index, replacement);
                }
            }
            if let Some((&last, _)) = pending.last_key_value() {
                let mut moved = Vec::new();
                time::instances(body, FAR_END, |when, ordinal| {
                    let new_key = time::key(&when).unwrap();
                    if past_stop(&row, &new_key) {
                        return false;
                    }
                    if let Some(r) = pending.remove(&ordinal) {
                        moved.push((new_key, r));
                    }
                    ordinal < last
                })?;
                for (key, replacement) in moved {
                    q!(
                        db,
                        "INSERT INTO event_exception VALUES($1,$2,$3)",
                        next,
                        key,
                        replacement
                    );
                }
            }
            if index == 0 {
                q!(db, "DELETE FROM event WHERE id=$1", id);
            }
            invitations::notify(db, next, body, false, None, false).await?;
            return Ok(with_id(body.clone(), next));
        }
    }
    if m == "DELETE" {
        delete(db, id, &row["body"]).await?;
        return Ok(Value::Null);
    }
    check_stop(&row, body)?;
    let updated = json!({"body":body,"stop_key":row["stop_key"]});
    for key in exceptions.keys() {
        if original(&updated, key, &mut budget)?.is_none() {
            q!(
                db,
                "DELETE FROM event_exception WHERE event_id=$1 AND instance_key=$2",
                id,
                key
            );
        } else {
            q!(
                db,
                "UPDATE event_exception SET replacement=replacement || jsonb_build_object('calendarId',$3::text,'guests',$4::jsonb)
                 WHERE event_id=$1 AND instance_key=$2 AND jsonb_typeof(replacement)='object'",
                id,
                key,
                body["calendarId"],
                body["guests"]
            );
        }
    }
    invitations::notify(db, id, body, false, None, false).await?;
    q!(
        db,
        "UPDATE event SET calendar_id=$2,body=$3 WHERE id=$1",
        id,
        body["calendarId"],
        body
    );
    Ok(with_id(body.clone(), id))
}

fn check_stop(row: &Value, body: &Value) -> Result<()> {
    let Some(stop) = row["stop_key"].as_str() else {
        return Ok(());
    };
    if stop.contains('T') != body["when"]["start"].is_string() {
        return Err(error(422, "A truncated series must keep its time type"));
    }
    let mut has_occurrence = false;
    time::instances(body, FAR_END, |when, _| {
        has_occurrence = !past_stop(row, &time::key(&when).unwrap());
        false
    })?;
    if !has_occurrence {
        return Err(error(422, "The series must start before its last cut"));
    }
    Ok(())
}

fn past_stop(row: &Value, key: &str) -> bool {
    row["stop_key"].as_str().is_some_and(|s| key >= s)
}

pub async fn expand(
    db: &mut Db,
    row: &Value,
    window: std::ops::Range<i64>,
    budget: &mut time::ExpansionBudget,
    mut add: impl FnMut(&Value, &str) -> Result<()>,
) -> Result<()> {
    let exceptions = overrides(db, text(&row["id"])).await?;
    let mut event = row["body"].clone();
    let mut result = Ok(());
    time::instances_in(&row["body"], window.clone(), budget, |when, _| {
        let key = time::key(&when).unwrap();
        if past_stop(row, &key) {
            return false;
        }
        if !exceptions.contains_key(&key) {
            event["when"] = when;
            result = add(&event, &key);
        }
        result.is_ok()
    })?;
    result?;
    for (key, e) in exceptions {
        if !e.is_null() && !past_stop(row, &key) {
            let (start, end) = time::bounds(&e["when"])?;
            if start < window.end && end > window.start {
                budget.instance()?;
                add(&e, &key)?;
            }
        }
    }
    Ok(())
}

async fn reserve(db: &mut Db, id: &str) -> Result<()> {
    q!(db, "DELETE FROM reservation WHERE event_id=$1", id);
    let Some(row) = q!(db, "SELECT id,body,stop_key FROM event WHERE id=$1", id).first() else {
        return Ok(());
    };
    if items(&row["body"]["resourceIds"]).is_empty()
        && !overrides(db, id)
            .await?
            .values()
            .any(|v| !items(&v["resourceIds"]).is_empty())
    {
        return Ok(());
    }
    let first = time::bounds(&row["body"]["when"])?.0;
    let mut too_long = false;
    time::instances(&row["body"], FAR_END, |w, _| {
        if past_stop(&row, &time::key(&w).unwrap()) {
            return false;
        }
        too_long = time::bounds(&w).unwrap().0 - first > 366 * DAY;
        !too_long
    })?;
    if too_long {
        return Err(error(422, "Resource series must end within 366 days"));
    }
    let mut rows = Vec::new();
    expand(
        db,
        &row,
        i64::MIN..i64::MAX,
        &mut time::ExpansionBudget::default(),
        |e, _| {
            let (a, b) = time::bounds(&e["when"])?;
            for id in items(&e["resourceIds"]) {
                rows.push((id.clone(), iso(a)?, iso(b)?));
            }
            Ok(())
        },
    )
    .await?;
    for (resource, a, b) in rows {
        q!(
            db,
            "INSERT INTO reservation VALUES($1,$2,tstzrange($3,$4,'[)'))",
            resource,
            id,
            a,
            b
        );
    }
    Ok(())
}

pub fn busy(event: &Value) -> bool {
    flag(&event["busy"]) || event["kind"] == "outOfOffice"
}

pub fn merge(mut intervals: Vec<(i64, i64)>) -> Vec<(i64, i64)> {
    intervals.sort_unstable();
    let mut merged: Vec<(i64, i64)> = Vec::new();
    for (a, b) in intervals {
        if let Some(last) = merged.last_mut()
            && a <= last.1
        {
            last.1 = last.1.max(b);
        } else {
            merged.push((a, b));
        }
    }
    merged
}

fn fold_search(value: &str) -> String {
    value
        .nfd()
        .filter(|c| !is_combining_mark(*c))
        .map(|c| match c {
            'đ' | 'Đ' => 'd',
            _ => c,
        })
        .flat_map(char::to_lowercase)
        .collect()
}

pub const BIRTHDAYS_CALENDAR_ID: &str = "birthdays";

fn solar_month_days(year: i32, month: u32) -> u32 {
    match month {
        2 => {
            if (year % 4 == 0 && year % 100 != 0) || year % 400 == 0 {
                29
            } else {
                28
            }
        }
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

fn birthday_title(
    name: &str,
    cal: &str,
    month: i32,
    day: i32,
    leap: bool,
    age: Option<i32>,
) -> String {
    let mut notes = Vec::new();
    if let Some(a) = age.filter(|&a| a > 0) {
        notes.push(format!("{a} tuổi"));
    }
    if cal == "lunar" {
        let leap_suffix = if leap { "N" } else { "" };
        notes.push(format!("{day}/{month}{leap_suffix} âm lịch"));
    }
    if notes.is_empty() {
        format!("Sinh nhật {name}")
    } else {
        format!("Sinh nhật {name} ({})", notes.join(" · "))
    }
}

async fn project_birthdays(
    db: &mut Db,
    user: &str,
    window: std::ops::Range<i64>,
    search: &str,
    budget: &mut time::ExpansionBudget,
    response_bytes: &mut usize,
    out: &mut Vec<(i64, String, Value)>,
) -> Result<()> {
    let (start, end) = (window.start, window.end);
    let contacts = q!(
        db,
        r#"SELECT id,name,birthday_month,birthday_day,birthday_year,birthday_calendar,birthday_leap_month
           FROM contact WHERE owner_id=$1 AND birthday_month IS NOT NULL AND birthday_day IS NOT NULL
           ORDER BY name,id"#,
        user
    )
    .rows;
    if contacts.is_empty() {
        return Ok(());
    }
    let tz_name = q!(
        db,
        "SELECT settings->>'timezone' AS tz FROM app_user WHERE id=$1",
        user
    )
    .first()
    .and_then(|r| r["tz"].as_str().map(ToOwned::to_owned))
    .unwrap_or_else(|| "Asia/Ho_Chi_Minh".to_owned());
    let tz = time::zone(&tz_name)?;
    let first_day = time::local(start, tz)
        .date()
        .pred_opt()
        .unwrap_or_else(|| time::local(start, tz).date());
    let last_day = time::local(end, tz)
        .date()
        .succ_opt()
        .unwrap_or_else(|| time::local(end, tz).date());

    let mut day = first_day;
    while day <= last_day {
        if (1900..2100).contains(&day.year()) {
            let l = lunar::solar_to_lunar(day)?;
            let l_month_days = lunar::lunar_month_days(day)?;
            let next_day = day.succ_opt().unwrap_or(day);
            for c in &contacts {
                let b_month = int(&c["birthday_month"]) as i32;
                let b_day = int(&c["birthday_day"]) as i32;
                let b_year = c["birthday_year"].as_i64().map(|y| y as i32);
                let b_cal = c["birthday_calendar"].as_str().unwrap_or("solar");
                let b_leap = flag(&c["birthday_leap_month"]);

                let matched = if b_cal == "lunar" {
                    let expected_day = b_day.min(l_month_days);
                    let leap_matches = if b_leap {
                        if lunar::has_leap_month(l.year, b_month) {
                            l.leap
                        } else {
                            !l.leap
                        }
                    } else {
                        !l.leap
                    };
                    l.month == b_month && l.day == expected_day && leap_matches
                } else {
                    let expected_day =
                        (b_day as u32).min(solar_month_days(day.year(), b_month as u32));
                    day.month() == b_month as u32 && day.day() == expected_day
                };
                if !matched {
                    continue;
                }
                let when = json!({
                    "startDate": day.to_string(),
                    "endDate": next_day.to_string(),
                    "timezone": tz_name
                });
                let (a, b) = time::bounds(&when)?;
                if a >= end || b <= start {
                    continue;
                }
                let age = b_year.map(|y| {
                    if b_cal == "lunar" {
                        l.year - y
                    } else {
                        day.year() - y
                    }
                });
                let title = birthday_title(text(&c["name"]), b_cal, b_month, b_day, b_leap, age);
                if !search.is_empty() && !fold_search(&title).contains(search) {
                    continue;
                }
                budget.instance()?;
                *response_bytes += title.len() + 512;
                if *response_bytes > 8 * 1024 * 1024 {
                    return Err(error(422, "Occurrence response limit exceeded"));
                }
                let key = day.to_string();
                let event_id = format!("birthday:{}", text(&c["id"]));
                out.push((
                    a,
                    key.clone(),
                    json!({
                        "eventId": event_id,
                        "instanceKey": key,
                        "calendarId": BIRTHDAYS_CALENDAR_ID,
                        "title": title,
                        "kind": "event",
                        "busy": false,
                        "when": when
                    }),
                ));
            }
        }
        let Some(next) = day.succ_opt() else {
            break;
        };
        day = next;
    }
    Ok(())
}

pub async fn occurrences(db: &mut Db, user: &str, query: &Value) -> Result<Value> {
    let start = time::instant(text(&query["start"]))?;
    let end = time::instant(text(&query["end"]))?;
    if end <= start || end - start > 366 * DAY {
        return Err(error(400, "Invalid range"));
    }
    time::validate_window(start, end)?;
    let mut budget = time::ExpansionBudget::default();
    let search = fold_search(text(&query["search"]));
    let roles: HashMap<_, _> = calendars(db, user)
        .await?
        .into_iter()
        .map(|c| (text(&c["id"]).to_owned(), rank(&c["effectiveRole"])))
        .collect();
    let mut out = Vec::new();
    let mut response_bytes = 0;
    let mut seen = HashSet::new();
    for id in items(&query["calendarIds"])
        .iter()
        .map(text)
        .filter(|id| seen.insert(*id))
    {
        if id == BIRTHDAYS_CALENDAR_ID {
            project_birthdays(
                db,
                user,
                start..end,
                &search,
                &mut budget,
                &mut response_bytes,
                &mut out,
            )
            .await?;
            continue;
        }
        let cal = access(db, user, id, 1).await?;
        let role = rank(&cal["effectiveRole"]);
        if role == 1 && !search.is_empty() {
            continue;
        }
        let resource = q!(db, "SELECT id FROM resource WHERE calendar_id=$1", id).first();
        let resource = resource.as_ref().map(|r| text(&r["id"]));
        let mut intervals = Vec::new();
        for row in q!(db, "SELECT e.id,e.body,e.stop_key,e.calendar_id,a.answer FROM event e LEFT JOIN attendee a ON a.event_id=e.id
            AND a.user_id=$2 AND a.approval_status IN ('trusted', 'approved') WHERE calendar_id=$1 OR ($3 AND a.email IS NOT NULL)
            OR e.id IN (SELECT r.event_id FROM reservation r JOIN resource s ON s.id=r.resource_id WHERE s.calendar_id=$1)",
            id,user,flag(&cal["primary"]) && cal["ownerId"] == user).rows {
            let projected = resource.is_some() && row["calendar_id"] != id;
            let busy_only = role == 1 || (projected && roles.get(text(&row["calendar_id"])).copied().unwrap_or_default() < 2);
            if busy_only && !search.is_empty() { continue; }
            expand(db, &row, start..end, &mut budget, |e,key| {
                let (a,b) = time::bounds(&e["when"])?;
                if a >= end || b <= start || (projected && !items(&e["resourceIds"]).iter().any(|r| r.as_str() == resource)) { return Ok(()); }
                if busy_only {
                    if busy(e) { intervals.push((a.max(start),b.min(end))); }
                } else if search.is_empty() || ["title","description","location"].iter().any(|k| fold_search(text(&e[k])).contains(&search)) {
                    let reminders = if !projected && cal["ownerId"] == user {
                        e["reminders"].as_array()
                    } else {
                        None
                    };
                    response_bytes += text(&e["title"]).len() + 512
                        + reminders.map_or(0, |items| items.len() * 96);
                    if response_bytes > 8 * 1024 * 1024 {
                        return Err(error(422, "Occurrence response limit exceeded"));
                    }
                    out.push((a, key.to_owned(), clean(json!({"answer":row["answer"],"eventId":row["id"],"instanceKey":key,
                        "calendarId":id,"title":e["title"],"kind":e["kind"],"busy":e["busy"],"when":e["when"],"reminders":reminders}), &["answer","reminders"])));
                }
                Ok(())
            }).await?;
        }
        for (a, b) in merge(intervals) {
            response_bytes += 512;
            if response_bytes > 8 * 1024 * 1024 {
                return Err(error(422, "Occurrence response limit exceeded"));
            }
            let key = hex::encode(Sha256::digest(json!([id, a, b]).to_string()));
            out.push((a, key.clone(), json!({"eventId":key,"instanceKey":key,"calendarId":id,"title":"Bận","kind":"event","busy":true,
                "when":{"start":iso(a)?,"end":iso(b)?,"timezone":"UTC"}})));
        }
    }
    out.sort_by(|a, b| (&a.0, &a.1).cmp(&(&b.0, &b.1)));
    Ok(json!(
        out.into_iter().map(|(_, _, v)| v).collect::<Vec<_>>()
    ))
}

pub async fn delete(db: &mut Db, id: &str, body: &Value) -> Result<()> {
    invitations::notify(db, id, body, true, None, false).await?;
    alarms::invalidate(db, id).await?;
    q!(db, "DELETE FROM event WHERE id=$1", id);
    Ok(())
}

pub async fn delete_booking(db: &mut Db, id: &str) -> Result<()> {
    let row = required(
        q!(db, "SELECT body FROM event WHERE id=$1", id).first(),
        "Booking unavailable",
    )?;
    schedules::sync_event(db, id, "DELETE", &row["body"], "all", None).await?;
    delete(db, id, &row["body"]).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn birthday_title_formats_solar_lunar_and_age() {
        assert_eq!(
            birthday_title("Minh", "solar", 5, 10, false, None),
            "Sinh nhật Minh"
        );
        assert_eq!(
            birthday_title("Minh", "solar", 5, 10, false, Some(30)),
            "Sinh nhật Minh (30 tuổi)"
        );
        assert_eq!(
            birthday_title("Lan", "lunar", 8, 15, false, None),
            "Sinh nhật Lan (15/8 âm lịch)"
        );
        assert_eq!(
            birthday_title("Lan", "lunar", 5, 1, true, Some(28)),
            "Sinh nhật Lan (28 tuổi · 1/5N âm lịch)"
        );
    }

    #[test]
    fn solar_month_days_handles_leap_years() {
        assert_eq!(solar_month_days(2024, 2), 29);
        assert_eq!(solar_month_days(2025, 2), 28);
        assert_eq!(solar_month_days(2026, 4), 30);
        assert_eq!(solar_month_days(2026, 12), 31);
    }
}

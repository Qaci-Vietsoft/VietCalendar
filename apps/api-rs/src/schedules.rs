use crate::{
    availability::{GRID, busy_of, day_type, range},
    db::*,
    events,
    mail::public_url,
    routes::{access, changed},
    time::{self, DAY, MINUTE},
};
use chrono::Utc;
use regex::Regex;
use serde_json::{Value, json};
use std::{
    collections::{BTreeSet, HashMap},
    sync::LazyLock,
};

const FIELDS: &str = r#"s.id,s.title,s.slug,s.calendar_id AS "calendarId",s.timezone,s.windows,s.duration_minutes AS "durationMinutes",
    s.buffer_before AS "bufferBefore",s.buffer_after AS "bufferAfter",s.max_per_day AS "maxPerDay",s.enabled"#;

fn validate(s: &Value) -> Result<()> {
    static SLUG: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"^[a-z0-9][a-z0-9-]{0,62}$").unwrap());
    time::zone(text(&s["timezone"]))?;
    if text(&s["title"]).trim().is_empty()
        || !SLUG.is_match(text(&s["slug"]))
        || items(&s["windows"]).is_empty()
        || time::validate_hours(&s["windows"]).is_err()
        || !(5..=1440).contains(&int(&s["durationMinutes"]))
        || !(0..=1440).contains(&int(&s["bufferBefore"]))
        || !(0..=1440).contains(&int(&s["bufferAfter"]))
        || !(1..=i64::from(i32::MAX)).contains(&int(&s["maxPerDay"]))
    {
        return Err(error(422, "Invalid schedule"));
    }
    Ok(())
}

pub async fn route(db: &mut Db, user: &str, m: &str, id: &str, input: &Value) -> Result<Value> {
    if m == "GET" {
        return Ok(json!(
            q!(
                db,
                format!("SELECT {FIELDS} FROM schedule s WHERE owner_id=$1 ORDER BY title,id"),
                user
            )
            .rows
        ));
    }
    if m == "DELETE" {
        return changed(
            q!(
                db,
                "DELETE FROM schedule WHERE id=$1 AND owner_id=$2",
                id,
                user
            ),
            "Schedule unavailable",
        );
    }
    validate(input)?;
    access(db, user, text(&input["calendarId"]), 3).await?;
    let mut args = json!([
        text(&input["title"]).trim(),
        input["slug"],
        input["calendarId"],
        input["timezone"],
        input["windows"],
        input["durationMinutes"],
        input["bufferBefore"],
        input["bufferAfter"],
        input["maxPerDay"],
        input["enabled"],
        user
    ]);
    let sql = if id.is_empty() {
        format!("INSERT INTO schedule AS s(title,slug,calendar_id,timezone,windows,duration_minutes,buffer_before,buffer_after,max_per_day,enabled,owner_id)
            VALUES($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11) RETURNING {FIELDS}")
    } else {
        args.as_array_mut().unwrap().push(json!(id));
        format!("UPDATE schedule s SET title=$1,slug=$2,calendar_id=$3,timezone=$4,windows=$5,duration_minutes=$6,buffer_before=$7,buffer_after=$8,max_per_day=$9,enabled=$10
            WHERE owner_id=$11 AND id=$12 RETURNING {FIELDS}")
    };
    required(query(db, &sql, args).await?.first(), "Schedule unavailable")
}

async fn load(db: &mut Db, key: &str, public: bool) -> Result<Value> {
    let filter = if public {
        "s.enabled AND s.slug=$1"
    } else {
        "s.id=$1"
    };
    let schedule = required(q!(db, format!(r#"SELECT {FIELDS},s.owner_id AS "ownerId",u.email FROM schedule s JOIN app_user u ON u.id=s.owner_id WHERE {filter}"#),key).first(),
        "Schedule unavailable")?;
    if public {
        check_access(db, &schedule).await?;
    }
    Ok(schedule)
}

async fn check_access(db: &mut Db, schedule: &Value) -> Result<()> {
    access(
        db,
        text(&schedule["ownerId"]),
        text(&schedule["calendarId"]),
        3,
    )
    .await?;
    Ok(())
}

async fn slots(
    db: &mut Db,
    s: &Value,
    from: i64,
    end: i64,
    skip: Option<&Value>,
) -> Result<Vec<Value>> {
    time::validate_window(from, end)?;
    let start = from.max(Utc::now().timestamp_millis());
    if end <= start {
        return Ok(vec![]);
    }
    let duration = int(&s["durationMinutes"]) * MINUTE;
    let before = int(&s["bufferBefore"]) * MINUTE;
    let after = int(&s["bufferAfter"]) * MINUTE;
    let tz = time::zone(text(&s["timezone"]))?;
    let windows = time::working_windows(tz, &s["windows"], start, end, day_type(db).await?)?;
    let mut busy = busy_of(
        db,
        text(&s["ownerId"]),
        start - after,
        end + before,
        skip.and_then(|v| v["event_id"].as_str()),
        None,
        &mut time::ExpansionBudget::default(),
    )
    .await?;
    let bookings = q!(db, "SELECT lower(during) AS a,upper(during) AS b,schedule_id,local_date::text AS day FROM booking b JOIN schedule s ON s.id=b.schedule_id
        WHERE s.owner_id=$1 AND b.status='confirmed' AND b.id IS DISTINCT FROM $2", s["ownerId"], skip.and_then(|v| v["id"].as_str())).rows;
    let mut per_day = HashMap::new();
    for b in &bookings {
        busy.push((time::instant(text(&b["a"]))?, time::instant(text(&b["b"]))?));
        if b["schedule_id"] == s["id"] {
            *per_day.entry(time::date(text(&b["day"]))?).or_insert(0) += 1;
        }
    }
    let mut starts = BTreeSet::new();
    for (a, b) in windows {
        let mut t = a;
        while t + duration <= b {
            if t >= start
                && t + duration <= end
                && !busy
                    .iter()
                    .any(|(a, b)| *a < t + duration + after && *b > t - before)
                && per_day
                    .get(&time::local(t, tz).date())
                    .copied()
                    .unwrap_or_default()
                    < int(&s["maxPerDay"])
            {
                starts.insert(t);
            }
            t += GRID;
        }
    }
    starts.into_iter().map(|t| range(t, t + duration)).collect()
}

pub async fn public(db: &mut Db, slug: &str, query: Option<&Value>) -> Result<Value> {
    let s = load(db, slug, true).await?;
    let Some(query) = query else {
        return Ok(
            json!({"title":s["title"],"timezone":s["timezone"],"durationMinutes":s["durationMinutes"]}),
        );
    };
    let start = time::instant(text(&query["start"]))?;
    let end = time::instant(text(&query["end"]))?;
    if end <= start || end - start > 93 * DAY {
        return Err(error(422, "Invalid range"));
    }
    Ok(json!(slots(db, &s, start, end, None).await?))
}

fn event(s: &Value, name: &str, email: &str, start: i64) -> Result<Value> {
    Ok(
        json!({"calendarId":s["calendarId"],"title":format!("{} – {name}",text(&s["title"])),
        "when":{"start":iso(start)?,"end":iso(start + int(&s["durationMinutes"])*MINUTE)?,"timezone":s["timezone"]},
        "kind":"event","busy":true,"guests":[],"resourceIds":[],"reminders":[],"description":format!("{name} <{email}>")}),
    )
}

async fn send(
    db: &mut Db,
    s: &Value,
    booking: &Value,
    mut body: Value,
    method: &str,
    manage: Option<&str>,
) -> Result<()> {
    body = strip(body, &["description"]);
    body["title"] = s["title"].clone();
    q!(
        db,
        "DELETE FROM invitation_outbox WHERE payload->>'uid'=$1 AND recipient=$2 AND payload->>'booking'='true'",
        booking["uid"],
        booking["email"]
    );
    q!(
        db,
        "INSERT INTO invitation_outbox(recipient,payload) VALUES($1,$2)",
        booking["email"],
        clean(
            json!({"uid":booking["uid"],"sequence":booking["sequence"],"organizer":s["email"],"body":body,"method":method,"manage":manage,"booking":true}),
            &["manage"]
        )
    );
    Ok(())
}

async fn check(db: &mut Db, s: &Value, start: i64, skip: Option<&Value>) -> Result<()> {
    if slots(
        db,
        s,
        start,
        start + int(&s["durationMinutes"]) * MINUTE,
        skip,
    )
    .await?
    .is_empty()
    {
        return Err(error(409, "Slot unavailable"));
    }
    Ok(())
}

fn view(s: &Value, when: &Value, status: &str, token: &str) -> Result<Value> {
    Ok(
        json!({"title":s["title"],"when":when,"status":status,"manageUrl":public_url(&format!("/api/v1/bookings/{token}"))?,"slug":s["slug"]}),
    )
}

pub async fn book(db: &mut Db, slug: &str, input: &Value) -> Result<Value> {
    let s = load(db, slug, true).await?;
    let name = text(&input["name"]).trim();
    let email = text(&input["email"]).trim().to_lowercase();
    if name.is_empty() || !valid_email(&email) {
        return Err(error(422, "Name and email required"));
    }
    let start = time::instant(text(&input["start"]))?;
    check(db, &s, start, None).await?;
    let body = event(&s, name, &email, start)?;
    let event = q!(
        db,
        "INSERT INTO event(calendar_id,organizer_id,body) VALUES($1,$2,$3) RETURNING id,uid",
        s["calendarId"],
        s["ownerId"],
        body
    )
    .first()
    .unwrap();
    let token = token();
    let day = time::local(start, time::zone(text(&s["timezone"]))?)
        .date()
        .to_string();
    let booking = q!(db, "INSERT INTO booking(schedule_id,event_id,uid,digest,name,email,during,local_date)
        VALUES($1,$2,$3,digest($4::text,'sha256'),$5,$6,tstzrange($7,$8,'[)'),$9) RETURNING uid,sequence,email",
        s["id"],event["id"],event["uid"],token,name,email,body["when"]["start"],body["when"]["end"],day).first().unwrap();
    let result = view(&s, &body["when"], "confirmed", &token)?;
    send(db, &s, &booking, body, "REQUEST", Some(&token)).await?;
    Ok(result)
}

pub async fn sync_event(
    db: &mut Db,
    id: &str,
    method: &str,
    body: &Value,
    scope: &str,
    token: Option<&str>,
) -> Result<()> {
    let Some(booking) = q!(
        db,
        "SELECT id,schedule_id,uid,email,lower(during) AS a,upper(during) AS b
        FROM booking WHERE event_id=$1 AND status='confirmed'",
        id
    )
    .first() else {
        return Ok(());
    };
    if scope != "all" {
        return Err(error(422, "Bookings can only be changed as a whole event"));
    }
    let schedule = load(db, text(&booking["schedule_id"]), false).await?;
    if method == "DELETE" {
        cancel(db, &schedule, &booking).await?;
    } else {
        if body["repeat"].is_object() || body["when"]["start"].is_null() {
            return Err(error(422, "Bookings must be single timed events"));
        }
        let (a, b) = time::bounds(&body["when"])?;
        if a == time::instant(text(&booking["a"]))? && b == time::instant(text(&booking["b"]))? {
            return Ok(());
        }
        if q!(db, "SELECT b.id FROM booking b JOIN schedule s ON s.id=b.schedule_id
            WHERE s.owner_id=$1 AND b.id<>$2 AND b.status='confirmed' AND b.during && tstzrange($3,$4,'[)') LIMIT 1",
            schedule["ownerId"], booking["id"], body["when"]["start"], body["when"]["end"]).count > 0 {
            return Err(error(409, "Slot unavailable"));
        }
        let day = time::local(a, time::zone(text(&schedule["timezone"]))?)
            .date()
            .to_string();
        let booking = q!(
            db,
            "UPDATE booking SET during=tstzrange($2,$3,'[)'),local_date=$4,sequence=sequence+1
            WHERE id=$1 RETURNING uid,sequence,email",
            booking["id"],
            body["when"]["start"],
            body["when"]["end"],
            day
        )
        .first()
        .unwrap();
        send(db, &schedule, &booking, body.clone(), "REQUEST", token).await?;
    }
    Ok(())
}

async fn cancel(db: &mut Db, schedule: &Value, booking: &Value) -> Result<()> {
    let updated = q!(
        db,
        "UPDATE booking SET status='cancelled',sequence=sequence+1
        WHERE id=$1 AND status='confirmed' RETURNING uid,sequence,email",
        booking["id"]
    )
    .first();
    if let Some(updated) = updated {
        let body = json!({"when":{"start":booking["a"],"end":booking["b"],"timezone":schedule["timezone"]}});
        send(db, schedule, &updated, body, "CANCEL", None).await?;
    }
    Ok(())
}

pub async fn cancel_calendar(db: &mut Db, calendar: &str) -> Result<()> {
    for booking in q!(
        db,
        "SELECT b.id,b.schedule_id,lower(b.during) AS a,upper(b.during) AS b
        FROM booking b JOIN schedule s ON s.id=b.schedule_id LEFT JOIN event e ON e.id=b.event_id
        WHERE b.status='confirmed' AND (s.calendar_id=$1 OR e.calendar_id=$1)",
        calendar
    )
    .rows
    {
        let schedule = load(db, text(&booking["schedule_id"]), false).await?;
        cancel(db, &schedule, &booking).await?;
    }
    Ok(())
}

pub async fn manage(db: &mut Db, m: &str, token: &str, input: &Value) -> Result<Value> {
    let booking = required(q!(db, "SELECT b.id,b.schedule_id,b.event_id,b.status,lower(b.during) AS a,upper(b.during) AS b,
        e.body FROM booking b LEFT JOIN event e ON e.id=b.event_id WHERE digest=digest($1::text,'sha256')",
        token).first(), "Booking unavailable")?;
    let schedule = load(db, text(&booking["schedule_id"]), false).await?;
    if m == "GET" {
        let when =
            json!({"start":booking["a"], "end":booking["b"], "timezone":schedule["timezone"]});
        return view(&schedule, &when, text(&booking["status"]), token);
    }
    if booking["status"] != "confirmed" {
        return Err(error(409, "Booking cancelled"));
    }
    let id = text(&booking["event_id"]);
    let mut body = booking["body"].clone();
    let query = json!({"scope":"all"});
    if m == "DELETE" {
        // A visitor can cancel even if the host has since lost edit access.
        events::delete_booking(db, id).await?;
        return Ok(Value::Null);
    }
    if !flag(&schedule["enabled"]) {
        return Err(error(409, "Schedule unavailable"));
    }
    check_access(db, &schedule).await?;
    let owner = text(&schedule["ownerId"]);
    access(db, owner, text(&body["calendarId"]), 3).await?;
    let start = time::instant(text(&input["start"]))?;
    check(db, &schedule, start, Some(&booking)).await?;
    body["when"] = range(start, start + int(&schedule["durationMinutes"]) * MINUTE)?;
    body["when"]["timezone"] = schedule["timezone"].clone();
    events::change(db, owner, "PUT", id, &mut body, &query, Some(token)).await?;
    view(&schedule, &body["when"], "confirmed", token)
}

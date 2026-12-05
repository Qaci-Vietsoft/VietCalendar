use crate::{
    db::*,
    events::expand,
    time::{self, MINUTE},
};
use chrono::{Datelike, Utc};
use serde_json::{Value, json};
use sqlx::PgPool;
use std::time::Duration;

pub async fn invalidate(db: &mut Db, id: &str) -> Result<()> {
    q!(db, "WITH gone AS (DELETE FROM invitation_outbox WHERE payload->'reminder'->>'eventId'=$1 RETURNING payload->'reminder' AS r)
        DELETE FROM alarm_sent a USING gone WHERE a.event_id=$1 AND a.channel='email' AND a.instance_key=gone.r->>'instanceKey'
        AND a.start_at=(gone.r->>'startAt')::timestamptz AND a.minutes_before=(gone.r->>'minutes')::int AND a.user_id=gone.r->>'userId'", id);
    Ok(())
}

async fn tick(pool: &PgPool, now: i64) -> Result<()> {
    let mut conn = pool.acquire().await?;
    let db = &mut *conn;
    let rows = q!(db, "SELECT e.id,e.body,e.stop_key,e.sequence,c.owner_id,u.email,u.settings->>'timezone' AS zone
        FROM event e JOIN calendar c ON c.id=e.calendar_id JOIN app_user u ON u.id=c.owner_id
        WHERE e.body->'reminders' <> '[]'::jsonb OR EXISTS (
          SELECT FROM event_exception x WHERE x.event_id=e.id AND x.replacement->'reminders' <> '[]'::jsonb
        )").rows;
    drop(conn);
    for row in rows {
        if let Err(e) = process_event(pool, &row, now).await {
            eprintln!("Alarm skipped for event {}: {}", text(&row["id"]), e.1);
        }
    }
    let mut conn = pool.acquire().await?;
    let db = &mut *conn;
    q!(db, "WITH due AS (UPDATE task SET reminded=reminder WHERE NOT done AND reminder<=$1::timestamptz AND reminded IS DISTINCT FROM reminder
        RETURNING owner_id,title) INSERT INTO notification(user_id,message) SELECT owner_id,'Nhắc việc: '||title FROM due", iso(now)?);
    Ok(())
}

async fn process_event(pool: &PgPool, row: &Value, now: i64) -> Result<()> {
    let mut conn = pool.acquire().await?;
    let mut due = Vec::new();
    let mut due_bytes = 0;
    expand(
        &mut conn,
        row,
        now..now + time::MAX_REMINDER_MINUTES * MINUTE + 1,
        &mut time::ExpansionBudget::default(),
        |event, key| {
            let (a, b) = time::bounds(&event["when"])?;
            for r in items(&event["reminders"]) {
                if let Some(minutes) = time::reminder_minutes(&r["minutesBefore"])
                    && a - minutes * MINUTE <= now
                    && now < b
                {
                    let message = reminder_message(row, event, a)?;
                    due_bytes += message.len() + 256;
                    if due_bytes > 4 * 1024 * 1024 {
                        return Err(error(422, "Alarm batch limit exceeded"));
                    }
                    due.push(
                        json!({"instance_key":key,"start_at":iso(a)?,"minutes_before":minutes,
                        "channel":r["channel"],"message":message}),
                    );
                }
            }
            Ok(())
        },
    )
    .await?;
    drop(conn);
    if due.is_empty() {
        return Ok(());
    }
    // Each event commits independently. Check the revision after taking the
    // write lock so an edit racing with expansion cannot leave stale alarms.
    let mut tx = pool.begin().await?;
    let db = &mut *tx;
    q!(db, "SELECT pg_advisory_xact_lock(1341614676)::text AS lock");
    if q!(
        db,
        "SELECT e.id FROM event e JOIN calendar c ON c.id=e.calendar_id
        JOIN app_user u ON u.id=c.owner_id WHERE e.id=$1 AND e.sequence=$2
        AND c.owner_id=$3 AND u.settings->>'timezone'=$4",
        row["id"],
        row["sequence"],
        row["owner_id"],
        row["zone"]
    )
    .count
        == 0
    {
        return Ok(());
    }
    q!(
        db,
        "WITH due AS (
        SELECT * FROM jsonb_to_recordset($3::jsonb) AS r(instance_key text,start_at timestamptz,
            minutes_before integer,channel text,message text)
    ), sent AS (
        INSERT INTO alarm_sent(event_id,instance_key,start_at,minutes_before,channel,user_id)
        SELECT $1,instance_key,start_at,minutes_before,channel,$2 FROM due
        ON CONFLICT DO NOTHING RETURNING instance_key,start_at,minutes_before,channel
    ), deliveries AS (
        SELECT DISTINCT due.* FROM sent JOIN due USING(instance_key,start_at,minutes_before,channel)
    ), notifications AS (
        INSERT INTO notification(user_id,message,event_id)
        SELECT $2,message,$1 FROM deliveries WHERE channel='inApp'
    ) INSERT INTO invitation_outbox(recipient,payload)
      SELECT $4,jsonb_build_object('reminder',jsonb_build_object(
          'subject',message,'text',message,'eventId',$1,'instanceKey',instance_key,
          'startAt',start_at,'minutes',minutes_before,'userId',$2))
      FROM deliveries WHERE channel='email'",
        row["id"],
        row["owner_id"],
        due,
        row["email"]
    );
    tx.commit().await?;
    Ok(())
}

fn reminder_message(row: &Value, e: &Value, start: i64) -> Result<String> {
    let timed = e["when"].get("start").is_some();
    let timezone = if timed {
        text(&row["zone"])
    } else {
        text(&e["when"]["timezone"])
    };
    let local = time::local(start, time::zone(timezone)?);
    let weekday = [
        "Thứ Hai",
        "Thứ Ba",
        "Thứ Tư",
        "Thứ Năm",
        "Thứ Sáu",
        "Thứ Bảy",
        "Chủ Nhật",
    ][local.weekday().num_days_from_monday() as usize];
    let clock = if timed {
        format!("lúc {} ", local.format("%H:%M"))
    } else {
        String::new()
    };
    Ok(format!(
        "Nhắc lịch: {} – {clock}{weekday}, {} tháng {}, {}",
        text(&e["title"]),
        local.day(),
        local.month(),
        local.year()
    ))
}

pub async fn run(pool: PgPool, mut stopping: tokio::sync::watch::Receiver<()>) {
    let mut timer = tokio::time::interval(Duration::from_secs(15));
    timer.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
    timer.tick().await;
    loop {
        tokio::select! {
            biased;
            _ = stopping.changed() => break,
            _ = timer.tick() => {}
        }
        if let Err(e) = tick(&pool, Utc::now().timestamp_millis()).await {
            eprintln!("Alarms unavailable: {}", e.1);
        }
    }
}

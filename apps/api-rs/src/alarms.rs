use crate::{
    db::*,
    events::expand,
    time::{self, MINUTE},
};
use chrono::{Datelike, Utc};
use serde_json::json;
use sqlx::PgPool;
use std::time::Duration;

pub async fn invalidate(db: &mut Db, id: &str) -> Result<()> {
    q!(db, "WITH gone AS (DELETE FROM invitation_outbox WHERE payload->'reminder'->>'eventId'=$1 RETURNING payload->'reminder' AS r)
        DELETE FROM alarm_sent a USING gone WHERE a.event_id=$1 AND a.channel='email' AND a.instance_key=gone.r->>'instanceKey'
        AND a.start_at=(gone.r->>'startAt')::timestamptz AND a.minutes_before=(gone.r->>'minutes')::int AND a.user_id=gone.r->>'userId'", id);
    Ok(())
}

async fn tick(pool: &PgPool, now: i64) -> Result<()> {
    let mut tx = pool.begin().await?;
    let db = &mut *tx;
    q!(db, "SELECT pg_advisory_xact_lock(1341614676)::text AS lock");
    for row in q!(db, "SELECT e.id,e.body,e.stop_key,c.owner_id,u.email,u.settings->>'timezone' AS zone,
        greatest((SELECT max((r->>'minutesBefore')::int) FROM jsonb_array_elements(e.body->'reminders') r),
          (SELECT max((r->>'minutesBefore')::int) FROM event_exception x CROSS JOIN jsonb_array_elements(x.replacement->'reminders') r WHERE x.event_id=e.id)) AS most
        FROM event e JOIN calendar c ON c.id=e.calendar_id JOIN app_user u ON u.id=c.owner_id").rows {
        let Some(most) = row["most"].as_i64() else { continue; };
        let mut due = Vec::new();
        expand(db,&row,now+most*MINUTE+1,|e,key| {
            let (a,b) = time::bounds(&e["when"])?;
            for r in items(&e["reminders"]) {
                if a-int(&r["minutesBefore"])*MINUTE <= now && now < b {
                    due.push((e.clone(),key.to_owned(),a,r.clone()));
                }
            }
            Ok(())
        }).await?;
        for (e,key,start,r) in due {
            if q!(db, "INSERT INTO alarm_sent VALUES($1,$2,$3,$4,$5,$6) ON CONFLICT DO NOTHING",
                row["id"],key,iso(start),r["minutesBefore"],r["channel"],row["owner_id"]).count == 0 { continue; }
            let timed = e["when"].get("start").is_some();
            let timezone = if timed { text(&row["zone"]) } else { text(&e["when"]["timezone"]) };
            let local = time::local(start,time::zone(timezone)?);
            let weekday = ["Thứ Hai","Thứ Ba","Thứ Tư","Thứ Năm","Thứ Sáu","Thứ Bảy","Chủ Nhật"][local.weekday().num_days_from_monday() as usize];
            let clock = if timed { format!("lúc {} ",local.format("%H:%M")) } else { String::new() };
            let message = format!("Nhắc lịch: {} – {clock}{weekday}, {} tháng {}, {}",text(&e["title"]),local.day(),local.month(),local.year());
            if r["channel"] == "inApp" {
                q!(db, "INSERT INTO notification(user_id,message,event_id) VALUES($1,$2,$3)", row["owner_id"],message,row["id"]);
            } else {
                q!(db, "INSERT INTO invitation_outbox(recipient,payload) VALUES($1,$2)", row["email"],
                    json!({"reminder":{"subject":message,"text":message,"eventId":row["id"],"instanceKey":key,"startAt":iso(start),
                        "minutes":r["minutesBefore"],"userId":row["owner_id"]}}));
            }
        }
    }
    q!(db, "WITH due AS (UPDATE task SET reminded=reminder WHERE NOT done AND reminder<=$1::timestamptz AND reminded IS DISTINCT FROM reminder
        RETURNING owner_id,title) INSERT INTO notification(user_id,message) SELECT owner_id,'Nhắc việc: '||title FROM due", iso(now));
    tx.commit().await?;
    Ok(())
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

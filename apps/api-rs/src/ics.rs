use crate::db::*;
use chrono::Utc;
use serde_json::{Value, json};
pub use vietcal_core::ics::{describe, escape, lines, recurrence, time_prop, utc_stamp};

pub async fn export(db: &mut Db, calendar: &str) -> Result<String> {
    let stamp = Utc::now().timestamp_millis();
    let mut events = Vec::new();
    for row in q!(
        db,
        "SELECT id,uid,sequence,body,stop_key FROM event WHERE calendar_id=$1 ORDER BY uid",
        calendar
    )
    .rows
    {
        let exceptions = q!(db, "SELECT instance_key,replacement FROM event_exception WHERE event_id=$1 ORDER BY instance_key", row["id"]).rows;
        events.push(vietcal_core::ics::ExportEvent {
            uid: text(&row["uid"]).to_owned(),
            sequence: int(&row["sequence"]),
            body: row["body"].clone(),
            stop: row["stop_key"].as_str().map(str::to_owned),
            exceptions,
        });
    }
    Ok(vietcal_core::ics::serialize(&events, stamp)?)
}

pub async fn import(
    db: &mut Db,
    user: &str,
    calendar: &str,
    source: String,
    fallback: String,
) -> Result<Value> {
    let target = calendar.to_owned();
    let prepared = tokio::task::spawn_blocking(move || {
        vietcal_core::ics::parse_import(&source, &target, &fallback, token)
    })
    .await
    .map_err(internal)??;
    q!(db, "SELECT pg_advisory_xact_lock(1341614676)::text AS lock");
    crate::routes::access(db, user, calendar, 3).await?;
    let total = prepared.len();
    let input = json!(
        prepared
            .into_iter()
            .map(|(uid, body, exceptions)| json!({"uid":uid,"body":body,"exceptions":exceptions}))
            .collect::<Vec<_>>()
    );
    let inserted = q!(
        db,
        "WITH input AS (
        SELECT * FROM jsonb_to_recordset($3::jsonb) AS e(uid text,body jsonb,exceptions jsonb)
    ), inserted AS (
        INSERT INTO event(calendar_id,organizer_id,uid,body)
        SELECT $1,$2,uid,body FROM input
        ON CONFLICT (calendar_id,uid) DO NOTHING RETURNING id,uid
    ), exceptions AS (
        INSERT INTO event_exception(event_id,instance_key,replacement)
        SELECT inserted.id,entry.key,nullif(entry.value,'null'::jsonb)
        FROM inserted JOIN input USING(uid) CROSS JOIN LATERAL jsonb_each(input.exceptions) entry
    ) SELECT count(*) AS created FROM inserted",
        calendar,
        user,
        input
    )
    .first()
    .unwrap();
    let created = int(&inserted["created"]);
    Ok(json!({"created":created,"skipped":total as i64 - created}))
}

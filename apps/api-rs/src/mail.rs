use crate::{db::*, ics};
use chrono::Utc;
use lettre::{
    AsyncSmtpTransport, AsyncTransport, Message, Tokio1Executor,
    message::{Attachment, MultiPart, SinglePart, header::ContentType},
};
use serde_json::Value;
use sqlx::PgPool;
use std::{env, time::Duration};
use url::Url;

type Smtp = AsyncSmtpTransport<Tokio1Executor>;

pub fn public_url(path: &str) -> Result<String> {
    let base = env::var("PUBLIC_URL").unwrap_or_else(|_| "http://localhost:3000".into());
    Ok(Url::parse(&base)
        .and_then(|u| u.join(path))
        .map_err(internal)?
        .to_string())
}

fn calendar(m: &Value, recipient: &str) -> Result<String> {
    let body = &m["body"];
    let method = text(&m["method"]);
    let head = [
        "BEGIN:VEVENT".into(),
        format!("UID:{}", ics::escape(text(&m["uid"]))),
        format!("SEQUENCE:{}", int(&m["sequence"])),
        format!("DTSTAMP:{}", ics::utc_stamp(Utc::now().timestamp_millis())),
        format!("ORGANIZER:mailto:{}", text(&m["organizer"])),
        format!("ATTENDEE:mailto:{recipient}"),
    ];
    let mut out = vec![
        "BEGIN:VCALENDAR".into(),
        "VERSION:2.0".into(),
        "PRODID:-//VietCalendar//EN".into(),
        format!("METHOD:{method}"),
    ];
    out.extend(head.clone());
    ics::describe(body, &mut out)?;
    let zone = m["zone"]
        .as_str()
        .unwrap_or_else(|| text(&body["when"]["timezone"]));
    let stop = m["stop"].as_str();
    let exceptions: Vec<_> = m["exceptions"]
        .as_object()
        .into_iter()
        .flatten()
        .filter(|(key, _)| stop.is_none_or(|s| key.as_str() < s))
        .collect();
    if let Some(key) = m["key"].as_str() {
        let scope = if flag(&m["following"]) {
            ";RANGE=THISANDFUTURE"
        } else {
            ""
        };
        out.push(ics::time_prop(&format!("RECURRENCE-ID{scope}"), key, zone)?);
    } else if method == "REQUEST" {
        ics::recurrence(body, stop, &mut out)?;
        for (key, replacement) in &exceptions {
            if replacement.is_null() {
                out.push(ics::time_prop("EXDATE", key, zone)?);
            }
        }
    }
    if method == "CANCEL" {
        out.push("STATUS:CANCELLED".into());
    }
    out.push("END:VEVENT".into());
    if method == "REQUEST" && m["key"].is_null() {
        for (key, replacement) in exceptions {
            if !replacement.is_null() {
                out.extend(head.clone());
                out.push(ics::time_prop("RECURRENCE-ID", key, zone)?);
                ics::describe(replacement, &mut out)?;
                out.push("END:VEVENT".into());
            }
        }
    }
    out.push("END:VCALENDAR".into());
    Ok(ics::lines(out))
}

fn message(m: &Value, recipient: &str) -> Result<Message> {
    let to = recipient.parse().map_err(internal)?;
    if let Some(reminder) = m.get("reminder") {
        return Message::builder()
            .from(
                "VietCalendar <no-reply@vietcalendar.local>"
                    .parse()
                    .unwrap(),
            )
            .to(to)
            .subject(text(&reminder["subject"]))
            .singlepart(SinglePart::plain(text(&reminder["text"]).to_owned()))
            .map_err(internal);
    }
    let title = text(&m["body"]["title"]);
    let method = text(&m["method"]);
    let calendar = calendar(m, recipient)?;
    let mut content = format!("{method}\n{title}");
    if method == "REQUEST" && m["key"].is_null() && m["body"]["repeat"]["frequency"].is_string() {
        content.push_str("\nSự kiện lặp lại theo âm lịch. / This event repeats on the Vietnamese lunar calendar.");
    }
    let link = m["token"]
        .as_str()
        .map(|t| format!("/api/v1/invites/{t}"))
        .or_else(|| {
            m["manage"]
                .as_str()
                .map(|t| format!("/api/v1/bookings/{t}"))
        });
    if let Some(link) = link {
        content.push('\n');
        content.push_str(&public_url(&link)?);
    }
    let media = ContentType::parse(&format!("text/calendar; charset=utf-8; method={method}"))
        .map_err(internal)?;
    Message::builder()
        .from(text(&m["organizer"]).parse().map_err(internal)?)
        .to(to)
        .subject(title)
        .multipart(
            MultiPart::mixed()
                .singlepart(SinglePart::plain(content))
                .singlepart(Attachment::new("event.ics".into()).body(calendar, media)),
        )
        .map_err(internal)
}

async fn claim(pool: &PgPool) -> Result<Option<Value>> {
    let mut conn = pool.acquire().await?;
    Ok(q!(
        &mut *conn,
        "WITH pending AS (
        SELECT id FROM invitation_outbox WHERE next_attempt<=now()
        ORDER BY id LIMIT 1 FOR UPDATE SKIP LOCKED
    ) UPDATE invitation_outbox o SET attempts=attempts+1,next_attempt=now()+interval '30 seconds'
        FROM pending WHERE o.id=pending.id RETURNING o.id,o.recipient,o.payload,o.attempts"
    )
    .first())
}

async fn deliver(pool: &PgPool, smtp: &Smtp) -> Result<()> {
    for _ in 0..8 {
        let Some(row) = claim(pool).await? else { break };
        let delivered = match message(&row["payload"], text(&row["recipient"])) {
            Ok(message) => tokio::time::timeout(Duration::from_secs(12), smtp.send(message))
                .await
                .is_ok_and(|result| result.is_ok()),
            Err(_) => false,
        };
        let mut conn = pool.acquire().await?;
        let db = &mut *conn;
        if delivered {
            q!(
                db,
                "DELETE FROM invitation_outbox WHERE id=$1 AND attempts=$2",
                row["id"],
                row["attempts"]
            );
        } else {
            q!(db, "UPDATE invitation_outbox SET next_attempt=now()+interval '5 seconds'*least(attempts,60)
                WHERE id=$1 AND attempts=$2", row["id"], row["attempts"]);
        }
    }
    Ok(())
}

pub async fn run(pool: PgPool, mut stopping: tokio::sync::watch::Receiver<()>) {
    let host = env::var("SMTP_HOST").unwrap_or_else(|_| "127.0.0.1".into());
    let port = env::var("SMTP_PORT")
        .ok()
        .and_then(|p| p.parse().ok())
        .unwrap_or(1025);
    let smtp = Smtp::builder_dangerous(host)
        .port(port)
        .timeout(Some(Duration::from_secs(10)))
        .build();
    let mut timer = tokio::time::interval(Duration::from_millis(500));
    timer.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
    loop {
        tokio::select! {
            biased;
            _ = stopping.changed() => break,
            _ = timer.tick() => {}
        }
        if let Err(e) = deliver(&pool, &smtp).await {
            eprintln!("Outbox unavailable: {}", e.1);
        }
    }
}

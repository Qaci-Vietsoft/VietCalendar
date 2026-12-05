use crate::{db::*, ics, time};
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
    let w = &body["when"];
    let method = text(&m["method"]);
    let mut out = vec![
        "BEGIN:VCALENDAR".into(),
        "VERSION:2.0".into(),
        "PRODID:-//VietCalendar//EN".into(),
        format!("METHOD:{method}"),
        "BEGIN:VEVENT".into(),
        format!("UID:{}", text(&m["uid"])),
        format!("SEQUENCE:{}", int(&m["sequence"])),
        format!("DTSTAMP:{}", ics::utc_stamp(Utc::now().timestamp_millis())),
        format!("ORGANIZER:mailto:{}", text(&m["organizer"])),
        format!("ATTENDEE:mailto:{recipient}"),
    ];
    if let Some(start) = w["start"].as_str() {
        out.push(format!("DTSTART:{}", ics::utc_stamp(time::instant(start)?)));
        out.push(format!(
            "DTEND:{}",
            ics::utc_stamp(time::instant(text(&w["end"]))?)
        ));
    } else {
        out.push(format!(
            "DTSTART;VALUE=DATE:{}",
            text(&w["startDate"]).replace('-', "")
        ));
        out.push(format!(
            "DTEND;VALUE=DATE:{}",
            text(&w["endDate"]).replace('-', "")
        ));
    }
    if let Some(key) = m["key"].as_str() {
        let scope = if flag(&m["following"]) {
            ";RANGE=THISANDFUTURE"
        } else {
            ""
        };
        let value = if key.contains('T') {
            format!(":{}", ics::utc_stamp(time::instant(key)?))
        } else {
            format!(";VALUE=DATE:{}", key.replace('-', ""))
        };
        out.push(format!("RECURRENCE-ID{scope}{value}"));
    } else if let Some(rule) = body["repeat"]["rrule"].as_str() {
        out.push(format!("RRULE:{rule}"));
    }
    if method == "CANCEL" {
        out.push("STATUS:CANCELLED".into());
    }
    ics::details(body, &mut out);
    out.extend(["END:VEVENT".into(), "END:VCALENDAR".into()]);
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
    let link = m["token"]
        .as_str()
        .map(|t| format!("/invites/{t}"))
        .or_else(|| m["manage"].as_str().map(|t| format!("/bookings/{t}")));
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

async fn deliver(pool: &PgPool, smtp: &Smtp) -> Result<()> {
    let mut tx = pool.begin().await?;
    let db = &mut *tx;
    if let Some(row) = q!(
        db,
        "SELECT id,recipient,payload FROM invitation_outbox WHERE next_attempt<=now()
        ORDER BY id LIMIT 1 FOR UPDATE SKIP LOCKED"
    )
    .first()
    {
        let delivered = match message(&row["payload"], text(&row["recipient"])) {
            Ok(message) => smtp.send(message).await.map_err(internal).is_ok(),
            Err(_) => false,
        };
        if delivered {
            q!(db, "DELETE FROM invitation_outbox WHERE id=$1", row["id"]);
        } else {
            q!(
                db,
                "UPDATE invitation_outbox SET attempts=attempts+1,next_attempt=now()+interval '5 seconds'*least(attempts+1,60) WHERE id=$1",
                row["id"]
            );
        }
    }
    tx.commit().await?;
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

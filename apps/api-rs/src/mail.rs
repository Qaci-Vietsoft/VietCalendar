use crate::{db::*, ics};
use chrono::Utc;
use lettre::{
    AsyncSmtpTransport, AsyncTransport, Message, Tokio1Executor,
    message::{Attachment, Mailbox, MultiPart, SinglePart, header::ContentType},
    transport::smtp::authentication::Credentials,
};
use serde_json::Value;
use sqlx::PgPool;
use std::{env, time::Duration};
use url::Url;

mod mailjet;

use mailjet::Mailjet;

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
    let zone = m["zone"]
        .as_str()
        .unwrap_or_else(|| text(&body["when"]["timezone"]));
    let attendee_line = if method == "REPLY" {
        let partstat = match m["partstat"].as_str() {
            Some("yes") => "ACCEPTED",
            Some("no") => "DECLINED",
            Some("maybe") => "TENTATIVE",
            _ => "NEEDS-ACTION",
        };
        let guest = m["attendee"].as_str().unwrap_or(recipient);
        format!("ATTENDEE;PARTSTAT={partstat}:mailto:{guest}")
    } else if method == "CANCEL" {
        format!("ATTENDEE;PARTSTAT=DECLINED:mailto:{recipient}")
    } else {
        format!(
            "ATTENDEE;CUTYPE=INDIVIDUAL;ROLE=REQ-PARTICIPANT;PARTSTAT=NEEDS-ACTION;RSVP=TRUE:mailto:{recipient}"
        )
    };
    let mut head = vec![
        "BEGIN:VEVENT".into(),
        format!("UID:{}", ics::escape(text(&m["uid"]))),
        format!("SEQUENCE:{}", int(&m["sequence"])),
        format!("DTSTAMP:{}", ics::utc_stamp(Utc::now().timestamp_millis())),
        format!("ORGANIZER:mailto:{}", text(&m["organizer"])),
        attendee_line,
    ];
    if method == "REQUEST" {
        head.push("STATUS:CONFIRMED".into());
    }
    let mut out = vec![
        "BEGIN:VCALENDAR".into(),
        "VERSION:2.0".into(),
        "PRODID:-//VietCalendar//EN".into(),
        "CALSCALE:GREGORIAN".into(),
        format!("METHOD:{method}"),
    ];
    if let Some(vtz) = vietcal_core::ics::vtimezone_block(zone) {
        out.extend(vtz);
    }
    out.extend(head.clone());
    ics::describe(body, &mut out)?;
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

fn invitation_text(m: &Value) -> Result<String> {
    let title = text(&m["body"]["title"]);
    let method = text(&m["method"]);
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
    Ok(content)
}

fn message(m: &Value, recipient: &str, sender: Option<&Mailbox>) -> Result<Message> {
    let to = recipient.parse().map_err(internal)?;
    if let Some(reminder) = m.get("reminder") {
        return Message::builder()
            .from(sender.cloned().unwrap_or_else(|| {
                "VietCalendar <no-reply@vietcalendar.local>"
                    .parse()
                    .unwrap()
            }))
            .to(to)
            .subject(text(&reminder["subject"]))
            .singlepart(SinglePart::plain(text(&reminder["text"]).to_owned()))
            .map_err(internal);
    }
    let method = text(&m["method"]);
    let calendar = calendar(m, recipient)?;
    let calendar_type =
        ContentType::parse(&format!("text/calendar; charset=utf-8; method={method}"))
            .map_err(internal)?;
    let attachment_type =
        ContentType::parse("application/ics; name=\"invite.ics\"").map_err(internal)?;
    Message::builder()
        .from(match sender {
            Some(sender) => sender.clone(),
            None => text(&m["organizer"]).parse().map_err(internal)?,
        })
        .to(to)
        .subject(text(&m["body"]["title"]))
        .multipart(
            MultiPart::mixed()
                .multipart(
                    MultiPart::alternative()
                        .singlepart(SinglePart::plain(invitation_text(m)?))
                        .singlepart(
                            SinglePart::builder()
                                .header(calendar_type)
                                .body(calendar.clone()),
                        ),
                )
                .singlepart(Attachment::new("invite.ics".into()).body(calendar, attachment_type)),
        )
        .map_err(internal)
}

enum Transport {
    Smtp(Smtp, Option<Mailbox>),
    Mailjet(Mailjet),
}

pub struct Mailer {
    transport: Transport,
    max_attempts: i32,
}

impl Mailer {
    pub fn from_env() -> anyhow::Result<Self> {
        use anyhow::{Context, ensure};

        let sender = env::var("SMTP_FROM")
            .ok()
            .map(|value| value.parse())
            .transpose()
            .context("Invalid SMTP_FROM mailbox")?;
        let max_attempts = env::var("SMTP_MAX_ATTEMPTS")
            .map_or(Ok(6), |value| value.parse())
            .context("Invalid SMTP_MAX_ATTEMPTS")?;
        ensure!(
            (1..=20).contains(&max_attempts),
            "SMTP_MAX_ATTEMPTS must be 1–20"
        );
        let transport = match env::var("MAIL_TRANSPORT") {
            Err(env::VarError::NotPresent) => Self::smtp(sender)?,
            Ok(value) if value == "smtp" => Self::smtp(sender)?,
            Ok(value) if value == "mailjet" => {
                let sender = sender.context("SMTP_FROM is required with Mailjet")?;
                Transport::Mailjet(Mailjet::from_env(sender)?)
            }
            _ => anyhow::bail!("MAIL_TRANSPORT must be smtp or mailjet"),
        };
        Ok(Self {
            transport,
            max_attempts,
        })
    }

    fn smtp(sender: Option<Mailbox>) -> anyhow::Result<Transport> {
        use anyhow::{Context, ensure};

        let host = env::var("SMTP_HOST").unwrap_or_else(|_| "127.0.0.1".into());
        let security = env::var("SMTP_SECURITY").unwrap_or_else(|_| "starttls".into());
        let (builder, default_port) = match security.as_str() {
            "starttls" => (Smtp::starttls_relay(&host)?, 587),
            "tls" => (Smtp::relay(&host)?, 465),
            "plain" => (Smtp::builder_dangerous(&host), 1025),
            _ => anyhow::bail!("SMTP_SECURITY must be starttls, tls, or plain"),
        };
        let port: u16 = env::var("SMTP_PORT")
            .map_or(Ok(default_port), |value| value.parse())
            .context("Invalid SMTP_PORT")?;
        let builder = match (env::var("SMTP_USER").ok(), env::var("SMTP_PASS").ok()) {
            (None, None) if security == "plain" => builder,
            (Some(user), Some(pass))
                if !user.is_empty() && !pass.is_empty() && security != "plain" =>
            {
                ensure!(
                    sender.is_some(),
                    "SMTP_FROM is required with authenticated SMTP"
                );
                builder.credentials(Credentials::new(user, pass))
            }
            _ => anyhow::bail!(
                "Use SMTP_USER and SMTP_PASS together with TLS, or explicitly select plain development SMTP without credentials"
            ),
        };
        Ok(Transport::Smtp(
            builder
                .port(port)
                .timeout(Some(Duration::from_secs(10)))
                .build(),
            sender,
        ))
    }

    async fn claim(&self, pool: &PgPool) -> Result<Option<Value>> {
        let mut conn = pool.acquire().await?;
        let db = &mut *conn;
        q!(
            db,
            "UPDATE invitation_outbox
            SET failed_at=now(),last_error='Delivery interrupted on the last attempt'
            WHERE failed_at IS NULL AND next_attempt<=now() AND attempts >= $1",
            self.max_attempts
        );
        Ok(q!(db, "WITH pending AS (
            SELECT id FROM invitation_outbox
            WHERE failed_at IS NULL AND next_attempt<=now() AND attempts < $1
            ORDER BY id LIMIT 1 FOR UPDATE SKIP LOCKED
        ) UPDATE invitation_outbox o SET attempts=attempts+1,next_attempt=now()+interval '30 seconds'
            FROM pending WHERE o.id=pending.id RETURNING o.id,o.recipient,o.payload,o.attempts",
            self.max_attempts).first())
    }

    async fn send(&self, row: &Value) -> std::result::Result<(), DeliveryFailure> {
        let payload = &row["payload"];
        let recipient = text(&row["recipient"]);
        match &self.transport {
            Transport::Smtp(smtp, sender) => {
                let message = message(payload, recipient, sender.as_ref())
                    .map_err(|_| DeliveryFailure::new("Invalid email payload", true))?;
                match tokio::time::timeout(Duration::from_secs(12), smtp.send(message)).await {
                    Ok(Ok(_)) => Ok(()),
                    Ok(Err(error)) => Err(smtp_failure(&error)),
                    Err(_) => Err(DeliveryFailure::new("SMTP delivery timed out", false)),
                }
            }
            Transport::Mailjet(mailjet) => mailjet.send(payload, recipient).await,
        }
    }

    async fn deliver(&self, pool: &PgPool) -> Result<()> {
        for _ in 0..8 {
            let Some(row) = self.claim(pool).await? else {
                break;
            };
            let outcome = self.send(&row).await;
            let mut conn = pool.acquire().await?;
            let db = &mut *conn;
            match outcome {
                Ok(()) => {
                    q!(
                        db,
                        "DELETE FROM invitation_outbox WHERE id=$1 AND attempts=$2",
                        row["id"],
                        row["attempts"]
                    );
                }
                Err(failure) => {
                    let attempts = int(&row["attempts"]);
                    let delay = retry_seconds(attempts, self.max_attempts, failure.permanent);
                    q!(
                        db,
                        "UPDATE invitation_outbox SET last_error=$3,
                        failed_at=CASE WHEN $4::bigint IS NULL THEN now() ELSE NULL END,
                        next_attempt=now()+interval '1 second'*coalesce($4::bigint, 0)
                        WHERE id=$1 AND attempts=$2",
                        row["id"],
                        row["attempts"],
                        failure.error,
                        delay
                    );
                }
            }
        }
        Ok(())
    }

    pub async fn run(self, pool: PgPool, mut stopping: tokio::sync::watch::Receiver<()>) {
        let mut timer = tokio::time::interval(Duration::from_millis(500));
        timer.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
        loop {
            tokio::select! {
                biased;
                _ = stopping.changed() => break,
                _ = timer.tick() => {}
            }
            if let Err(e) = self.deliver(&pool).await {
                eprintln!("Outbox unavailable: {}", e.1);
            }
        }
    }
}

struct DeliveryFailure {
    error: String,
    permanent: bool,
}

impl DeliveryFailure {
    fn new(error: impl Into<String>, permanent: bool) -> Self {
        Self {
            error: error.into(),
            permanent,
        }
    }
}

fn smtp_failure(error: &lettre::transport::smtp::Error) -> DeliveryFailure {
    DeliveryFailure::new(
        error.status().map_or_else(
            || "SMTP transport error".into(),
            |code| format!("SMTP {code}"),
        ),
        error.is_permanent(),
    )
}

fn retry_seconds(attempts: i64, max_attempts: i32, permanent: bool) -> Option<i64> {
    (!permanent && attempts < i64::from(max_attempts))
        .then(|| 5 * (1_i64 << (attempts - 1).clamp(0, 10)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{io::Write, net::TcpListener};

    #[test]
    fn transient_backoff_is_exponential_and_permanent_errors_stop_immediately() {
        assert_eq!(retry_seconds(1, 4, false), Some(5));
        assert_eq!(retry_seconds(2, 4, false), Some(10));
        assert_eq!(retry_seconds(3, 4, false), Some(20));
        assert_eq!(retry_seconds(4, 4, false), None);
        assert_eq!(retry_seconds(1, 4, true), None);
    }

    #[tokio::test]
    async fn smtp_rejection_updates_the_outbox_and_stops_claiming_failed_rows() {
        let Ok(url) = env::var("VIETCAL_TEST_DATABASE_URL") else {
            return;
        };
        use sqlx::postgres::{PgConnectOptions, PgPoolOptions};

        let pool = PgPool::connect(&url).await.unwrap();
        let namespace = format!("mail_test_{:016x}", rand::random::<u64>());
        sqlx::query(&format!("CREATE SCHEMA {namespace}"))
            .execute(&pool)
            .await
            .unwrap();
        let opts = url
            .parse::<PgConnectOptions>()
            .unwrap()
            .options([("search_path", &namespace)]);
        let db = PgPoolOptions::new().connect_with(opts).await.unwrap();
        crate::db::migrate(&db, false).await.unwrap();

        // Reject immediately at greeting, before any message or credentials are sent.
        for (code, attempts, failed) in [(450, 0, false), (450, 1, true), (550, 0, true)] {
            let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
            let port = listener.local_addr().unwrap().port();
            let peer = std::thread::spawn(move || {
                let (mut stream, _) = listener.accept().unwrap();
                write!(stream, "{code} test rejection\r\n").unwrap();
            });
            let mailer = Mailer {
                transport: Transport::Smtp(
                    Smtp::builder_dangerous("127.0.0.1").port(port).build(),
                    None,
                ),
                max_attempts: 2,
            };
            let id: i64 = sqlx::query_scalar(
                "INSERT INTO invitation_outbox(recipient,payload,attempts) VALUES($1,$2,$3) RETURNING id",
            )
            .bind("calendar@example.test")
            .bind(serde_json::json!({"reminder":{"subject":"Nhắc sự kiện","text":"Đến giờ"}}))
            .bind(attempts)
            .fetch_one(&db).await.unwrap();
            mailer.deliver(&db).await.unwrap();
            peer.join().unwrap();
            let state: (i32, bool, String, bool) = sqlx::query_as(
                "SELECT attempts,failed_at IS NOT NULL,last_error,next_attempt>now()
                 FROM invitation_outbox WHERE id=$1",
            )
            .bind(id)
            .fetch_one(&db)
            .await
            .unwrap();
            assert_eq!(
                state,
                (attempts + 1, failed, format!("SMTP {code}"), !failed)
            );
            assert!(mailer.claim(&db).await.unwrap().is_none());
            sqlx::query("DELETE FROM invitation_outbox WHERE id=$1")
                .bind(id)
                .execute(&db)
                .await
                .unwrap();
        }
        db.close().await;
        sqlx::query(&format!("DROP SCHEMA {namespace} CASCADE"))
            .execute(&pool)
            .await
            .unwrap();
    }

    #[test]
    fn outbound_imip_request_and_reply_match_gmail_requirements() {
        let req_payload = serde_json::json!({
            "uid": "vc-gmail-test-1",
            "sequence": 1,
            "organizer": "linh@vietcalendar.local",
            "method": "REQUEST",
            "zone": "Asia/Ho_Chi_Minh",
            "token": "abc123",
            "body": {
                "title": "Họp với đối tác Gmail",
                "when": {
                    "start": "2026-12-20T02:00:00Z",
                    "end": "2026-12-20T03:00:00Z",
                    "timezone": "Asia/Ho_Chi_Minh"
                },
                "busy": true,
                "kind": "event"
            }
        });
        let cal_req = calendar(&req_payload, "guest@gmail.com")
            .unwrap()
            .replace("\r\n ", "");
        assert!(cal_req.contains("METHOD:REQUEST"));
        assert!(cal_req.contains("BEGIN:VTIMEZONE"));
        assert!(cal_req.contains("TZID:Asia/Ho_Chi_Minh"));
        assert!(cal_req.contains("ORGANIZER:mailto:linh@vietcalendar.local"));
        assert!(cal_req.contains(
            "ATTENDEE;CUTYPE=INDIVIDUAL;ROLE=REQ-PARTICIPANT;PARTSTAT=NEEDS-ACTION;RSVP=TRUE:mailto:guest@gmail.com"
        ));
        assert!(cal_req.contains("STATUS:CONFIRMED"));

        let mime = String::from_utf8_lossy(
            &message(&req_payload, "guest@gmail.com", None)
                .unwrap()
                .formatted(),
        )
        .into_owned();
        assert!(mime.contains("multipart/alternative"));
        assert!(mime.contains("text/calendar; charset=utf-8; method=REQUEST"));
        assert!(mime.contains("invite.ics"));

        let reply_payload = serde_json::json!({
            "uid": "gcal-123@google.com",
            "sequence": 0,
            "organizer": "alice@gmail.com",
            "attendee": "linh@vietcalendar.local",
            "partstat": "yes",
            "method": "REPLY",
            "zone": "Asia/Ho_Chi_Minh",
            "body": req_payload["body"]
        });
        let cal_reply = calendar(&reply_payload, "alice@gmail.com").unwrap();
        assert!(cal_reply.contains("METHOD:REPLY"));
        assert!(cal_reply.contains("ATTENDEE;PARTSTAT=ACCEPTED:mailto:linh@vietcalendar.local"));
    }
}

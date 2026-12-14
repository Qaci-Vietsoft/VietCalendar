use super::{DeliveryFailure, calendar, invitation_text};
use crate::db::text;
use anyhow::{Context, ensure};
use base64::{Engine, engine::general_purpose::STANDARD};
use lettre::{Address, message::Mailbox};
use reqwest::{Client, StatusCode};
use serde_json::{Value, json};
use std::{env, time::Duration};

pub(super) struct Mailjet {
    client: Client,
    endpoint: String,
    api_key: String,
    secret_key: String,
    sender: Mailbox,
}

impl Mailjet {
    pub(super) fn from_env(sender: Mailbox) -> anyhow::Result<Self> {
        let api_key = env::var("MAILJET_API_KEY").context("MAILJET_API_KEY is required")?;
        let secret_key =
            env::var("MAILJET_SECRET_KEY").context("MAILJET_SECRET_KEY is required")?;
        ensure!(!api_key.trim().is_empty(), "MAILJET_API_KEY is empty");
        ensure!(!secret_key.trim().is_empty(), "MAILJET_SECRET_KEY is empty");
        Ok(Self {
            client: Client::builder()
                .timeout(Duration::from_secs(12))
                .redirect(reqwest::redirect::Policy::none())
                .build()?,
            endpoint: "https://api.mailjet.com/v3.1/send".into(),
            api_key,
            secret_key,
            sender,
        })
    }

    fn payload(&self, m: &Value, recipient: &str) -> crate::db::Result<Value> {
        let recipient: Address = recipient.parse().map_err(crate::db::internal)?;
        let mut from = json!({"Email": self.sender.email.to_string()});
        if let Some(name) = &self.sender.name {
            from["Name"] = json!(name);
        }
        let mut message = json!({
            "From": from,
            "To": [{"Email": recipient.to_string()}],
        });
        if let Some(reminder) = m.get("reminder") {
            message["Subject"] = json!(text(&reminder["subject"]));
            message["TextPart"] = json!(text(&reminder["text"]));
        } else {
            let method = text(&m["method"]);
            let content = invitation_text(m)?;
            let escape_html = |value: &str| {
                value
                    .replace('&', "&amp;")
                    .replace('<', "&lt;")
                    .replace('>', "&gt;")
                    .replace('"', "&quot;")
            };
            let html = content
                .lines()
                .map(|line| {
                    let escaped = escape_html(line);
                    if line.starts_with("https://") || line.starts_with("http://") {
                        format!("<a href=\"{escaped}\">{escaped}</a>")
                    } else {
                        escaped
                    }
                })
                .collect::<Vec<_>>()
                .join("<br>");
            message["Subject"] = json!(text(&m["body"]["title"]));
            message["TextPart"] = json!(content);
            message["HTMLPart"] = json!(format!("<p>{html}</p>"));
            message["Attachments"] = json!([{
                "ContentType": format!("text/calendar; method={method}"),
                "Filename": "invite.ics",
                "Base64Content": STANDARD.encode(calendar(m, &recipient.to_string())?),
            }]);
        }
        Ok(json!({"Messages": [message]}))
    }

    pub(super) async fn send(&self, m: &Value, recipient: &str) -> Result<(), DeliveryFailure> {
        let payload = self
            .payload(m, recipient)
            .map_err(|_| DeliveryFailure::new("Invalid email payload", true))?;
        let response = self
            .client
            .post(&self.endpoint)
            .basic_auth(&self.api_key, Some(&self.secret_key))
            .json(&payload)
            .send()
            .await
            .map_err(|_| DeliveryFailure::new("Mailjet transport error", false))?;
        let status = response.status();
        if !status.is_success() {
            return Err(DeliveryFailure::new(
                format!("Mailjet HTTP {}", status.as_u16()),
                matches!(
                    status,
                    StatusCode::BAD_REQUEST | StatusCode::UNPROCESSABLE_ENTITY
                ),
            ));
        }
        let result: Value = response
            .json()
            .await
            .map_err(|_| DeliveryFailure::new("Invalid Mailjet response", false))?;
        match result["Messages"][0]["Status"].as_str() {
            Some("success") => Ok(()),
            Some("error") => Err(DeliveryFailure::new("Mailjet rejected the message", true)),
            _ => Err(DeliveryFailure::new("Invalid Mailjet response", false)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::{Json, Router, http::HeaderMap, routing::post};
    use tokio::net::TcpListener;

    async fn mock(
        status: StatusCode,
        result: Value,
    ) -> (Mailjet, tokio::sync::mpsc::Receiver<Value>) {
        let (send, received) = tokio::sync::mpsc::channel(1);
        let app = Router::new().route(
            "/v3.1/send",
            post(
                move |headers: HeaderMap, Json(body): Json<Value>| async move {
                    assert_eq!(
                        headers["authorization"],
                        "Basic dGVzdC1rZXk6dGVzdC1zZWNyZXQ="
                    );
                    send.send(body).await.unwrap();
                    (status, Json(result))
                },
            ),
        );
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let mailjet = Mailjet {
            client: Client::new(),
            endpoint: format!("http://{}/v3.1/send", listener.local_addr().unwrap()),
            api_key: "test-key".into(),
            secret_key: "test-secret".into(),
            sender: "VietCalendar <sender@example.test>".parse().unwrap(),
        };
        tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
        (mailjet, received)
    }

    #[tokio::test]
    async fn sends_calendar_methods_and_message_bodies() {
        for method in ["REQUEST", "CANCEL", "REPLY"] {
            let (mailjet, mut received) =
                mock(StatusCode::OK, json!({"Messages": [{"Status": "success"}]})).await;
            let invitation = json!({
                "uid": "event-1", "sequence": 1, "organizer": "host@example.test",
                "method": method, "partstat": "yes", "body": {
                    "title": "Họp & <review>", "busy": true, "kind": "event",
                    "when": {"start": "2026-12-20T02:00:00Z", "end": "2026-12-20T03:00:00Z",
                        "timezone": "Asia/Ho_Chi_Minh"}
                }
            });
            assert!(
                mailjet
                    .send(&invitation, "guest@example.test")
                    .await
                    .is_ok()
            );
            let payload = received.recv().await.unwrap();
            let message = &payload["Messages"][0];
            assert_eq!(
                message["From"],
                json!({"Email":"sender@example.test","Name":"VietCalendar"})
            );
            assert_eq!(message["To"][0]["Email"], "guest@example.test");
            assert_eq!(message["Subject"], "Họp & <review>");
            assert_eq!(message["TextPart"], format!("{method}\nHọp & <review>"));
            assert_eq!(
                message["HTMLPart"],
                format!("<p>{method}<br>Họp &amp; &lt;review&gt;</p>")
            );
            let file = &message["Attachments"][0];
            assert_eq!(file["Filename"], "invite.ics");
            assert_eq!(
                file["ContentType"],
                format!("text/calendar; method={method}")
            );
            let bytes = STANDARD
                .decode(file["Base64Content"].as_str().unwrap())
                .unwrap();
            let ics = String::from_utf8(bytes).unwrap();
            assert!(ics.contains(&format!("METHOD:{method}\r\n")));
            assert!(ics.contains("UID:event-1\r\n"));
            assert!(ics.contains("mailto:guest@example.test"));
        }
    }

    #[tokio::test]
    async fn rejects_http_and_message_errors_without_exposing_response_content() {
        for (status, result, error, permanent) in [
            (StatusCode::FOUND, json!({}), "Mailjet HTTP 302", false),
            (
                StatusCode::TOO_MANY_REQUESTS,
                json!({}),
                "Mailjet HTTP 429",
                false,
            ),
            (StatusCode::BAD_REQUEST, json!({}), "Mailjet HTTP 400", true),
            (
                StatusCode::BAD_GATEWAY,
                json!({}),
                "Mailjet HTTP 502",
                false,
            ),
            (
                StatusCode::OK,
                json!({"Messages": [{"Status":"error", "Errors":["private details"]}]}),
                "Mailjet rejected the message",
                true,
            ),
        ] {
            let (mailjet, mut received) = mock(status, result).await;
            let reminder = json!({"reminder":{"subject":"Reminder","text":"Meeting soon"}});
            let failure = mailjet
                .send(&reminder, "guest@example.test")
                .await
                .unwrap_err();
            assert_eq!(failure.error, error);
            assert_eq!(failure.permanent, permanent);
            let message = &received.recv().await.unwrap()["Messages"][0];
            assert_eq!(message["TextPart"], "Meeting soon");
            assert!(message.get("Attachments").is_none());
        }
    }
}

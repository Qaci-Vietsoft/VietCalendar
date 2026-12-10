//! Read-only iCalendar (.ics) feed subscriptions with periodic snapshot refresh.

use crate::db::*;
use serde_json::{Value, json};
use sqlx::PgPool;
use std::time::Duration;
use tokio::sync::watch;

const MAX_FEED_BYTES: usize = 5 * 1024 * 1024;
const DEFAULT_COLOR: &str = "#2b6cb0";

async fn authenticate(pool: &PgPool, token: &str) -> Result<(String, String)> {
    let mut conn = pool.acquire().await?;
    let row = q!(
        &mut *conn,
        "SELECT id, settings FROM app_user JOIN session ON user_id=id WHERE token=digest($1::text,'sha256') AND expires>now()",
        token
    )
    .first()
    .ok_or_else(|| error(401, "Sign in required"))?;
    let uid = text(&row["id"]).to_owned();
    let tz = row["settings"]["timezone"]
        .as_str()
        .unwrap_or("Asia/Ho_Chi_Minh")
        .to_owned();
    Ok((uid, tz))
}

fn format_row(row: Value) -> Value {
    clean(row, &["lastRefreshedAt", "lastError"])
}

pub async fn list(db: &mut Db, user: &str) -> Result<Value> {
    let rows = q!(
        db,
        r#"SELECT s.calendar_id AS "calendarId", c.name, c.color, s.url,
        s.refresh_interval_minutes AS "refreshIntervalMinutes",
        to_char(s.last_refreshed_at AT TIME ZONE 'UTC', 'YYYY-MM-DD"T"HH24:MI:SS"Z"') AS "lastRefreshedAt",
        s.last_status AS "lastStatus", s.last_error AS "lastError"
        FROM calendar_subscription s
        JOIN calendar c ON c.id = s.calendar_id
        WHERE s.owner_id = $1
        ORDER BY c.name, s.calendar_id"#,
        user
    )
    .rows
    .into_iter()
    .map(format_row)
    .collect::<Vec<_>>();
    Ok(json!(rows))
}

async fn get_one(pool: &PgPool, calendar_id: &str) -> Result<Value> {
    let mut conn = pool.acquire().await?;
    let row = q!(
        &mut *conn,
        r#"SELECT s.calendar_id AS "calendarId", c.name, c.color, s.url,
        s.refresh_interval_minutes AS "refreshIntervalMinutes",
        to_char(s.last_refreshed_at AT TIME ZONE 'UTC', 'YYYY-MM-DD"T"HH24:MI:SS"Z"') AS "lastRefreshedAt",
        s.last_status AS "lastStatus", s.last_error AS "lastError"
        FROM calendar_subscription s
        JOIN calendar c ON c.id = s.calendar_id
        WHERE s.calendar_id = $1"#,
        calendar_id
    )
    .first()
    .ok_or_else(|| error(404, "Subscription unavailable"))?;
    Ok(format_row(row))
}

pub async fn create(pool: &PgPool, token: &str, input: &Value) -> Result<Value> {
    let (uid, tz) = authenticate(pool, token).await?;
    let name = text(&input["name"]).trim();
    if name.is_empty() {
        return Err(error(422, "Subscription name required"));
    }
    let url = vietcal_core::meeting::validate_meeting_url(text(&input["url"]))
        .map_err(|e| error(422, e.to_string()))?;
    let color = input["color"]
        .as_str()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or(DEFAULT_COLOR);
    let interval = input["refreshIntervalMinutes"]
        .as_i64()
        .unwrap_or(60)
        .clamp(5, 1440);

    let mut tx = pool.begin().await?;
    let cal_id = q!(
        &mut *tx,
        "INSERT INTO calendar(owner_id,name,color,org_default,is_primary) VALUES($1,$2,$3,'none'::permission,false) RETURNING id",
        uid,
        name,
        color
    )
    .first()
    .unwrap()["id"]
        .as_str()
        .unwrap()
        .to_owned();
    q!(
        &mut *tx,
        "INSERT INTO calendar_subscription(calendar_id,owner_id,url,refresh_interval_minutes) VALUES($1,$2,$3,$4::int)",
        cal_id,
        uid,
        url,
        interval
    );
    tx.commit().await?;

    let _ = refresh_by_id(pool, &cal_id, &tz).await;
    get_one(pool, &cal_id).await
}

pub async fn refresh_one(pool: &PgPool, token: &str, calendar_id: &str) -> Result<Value> {
    let (uid, tz) = authenticate(pool, token).await?;
    {
        let mut conn = pool.acquire().await?;
        let exists = q!(
            &mut *conn,
            "SELECT calendar_id FROM calendar_subscription WHERE calendar_id=$1 AND owner_id=$2",
            calendar_id,
            uid
        )
        .count;
        if exists == 0 {
            return Err(error(404, "Subscription unavailable"));
        }
    }
    let _ = refresh_by_id(pool, calendar_id, &tz).await;
    get_one(pool, calendar_id).await
}

pub async fn delete(db: &mut Db, user: &str, calendar_id: &str) -> Result<Value> {
    let exists = q!(
        db,
        "SELECT calendar_id FROM calendar_subscription WHERE calendar_id=$1 AND owner_id=$2",
        calendar_id,
        user
    )
    .count;
    if exists == 0 {
        return Err(error(404, "Subscription unavailable"));
    }
    q!(db, "DELETE FROM event WHERE calendar_id=$1", calendar_id);
    q!(db, "DELETE FROM calendar WHERE id=$1", calendar_id);
    Ok(Value::Null)
}

async fn fetch_feed(url: &str) -> std::result::Result<String, String> {
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(15))
        .build()
        .map_err(|e| format!("HTTP client error: {e}"))?;
    let resp = client
        .get(url)
        .header("Accept", "text/calendar, text/plain, */*")
        .send()
        .await
        .map_err(|e| format!("Không thể tải feed: {e}"))?;
    if !resp.status().is_success() {
        return Err(format!(
            "Máy chủ trả về mã lỗi HTTP {}",
            resp.status().as_u16()
        ));
    }
    let bytes = resp
        .bytes()
        .await
        .map_err(|e| format!("Lỗi đọc nội dung feed: {e}"))?;
    if bytes.len() > MAX_FEED_BYTES {
        return Err("Nội dung feed vượt quá giới hạn 5 MB".into());
    }
    String::from_utf8(bytes.to_vec()).map_err(|_| "Nội dung feed không phải UTF-8 hợp lệ".into())
}

/// Refreshes a single subscription. On fetch or parse failure, preserves the previous snapshot
/// and records `last_status = 'error'` with `last_error`.
pub async fn refresh_by_id(pool: &PgPool, calendar_id: &str, fallback_tz: &str) -> Result<()> {
    let (owner_id, url) = {
        let mut conn = pool.acquire().await?;
        let Some(row) = q!(
            &mut *conn,
            "SELECT owner_id, url FROM calendar_subscription WHERE calendar_id=$1",
            calendar_id
        )
        .first() else {
            return Ok(());
        };
        (
            text(&row["owner_id"]).to_owned(),
            text(&row["url"]).to_owned(),
        )
    };

    let fetched = match fetch_feed(&url).await {
        Ok(source) => source,
        Err(msg) => {
            record_error(pool, calendar_id, &msg).await?;
            return Ok(());
        }
    };

    let target = calendar_id.to_owned();
    let tz = fallback_tz.to_owned();
    let parsed = tokio::task::spawn_blocking(move || {
        vietcal_core::ics::parse_import(&fetched, &target, &tz, token)
    })
    .await
    .map_err(internal)?;

    let items = match parsed {
        Ok(items) => items,
        Err(e) => {
            record_error(
                pool,
                calendar_id,
                &format!("Dữ liệu iCalendar không hợp lệ: {e}"),
            )
            .await?;
            return Ok(());
        }
    };

    let mut tx = pool.begin().await?;
    sqlx::query("SELECT pg_advisory_xact_lock(1341614676)")
        .execute(&mut *tx)
        .await?;

    let mut seen_uids: Vec<String> = Vec::with_capacity(items.len());
    for (uid, body, exceptions) in items {
        seen_uids.push(uid.clone());
        let row = q!(
            &mut *tx,
            "INSERT INTO event(calendar_id, organizer_id, uid, body)
             VALUES($1, $2, $3, $4)
             ON CONFLICT (calendar_id, uid) DO UPDATE
             SET body = EXCLUDED.body, sequence = event.sequence + 1
             RETURNING id",
            calendar_id,
            owner_id,
            uid,
            body
        )
        .first()
        .unwrap();
        let event_id = text(&row["id"]).to_owned();
        q!(
            &mut *tx,
            "DELETE FROM event_exception WHERE event_id=$1",
            event_id
        );
        for (instance_key, replacement) in exceptions {
            let rep = if replacement.is_null() {
                Value::Null
            } else {
                replacement
            };
            q!(
                &mut *tx,
                "INSERT INTO event_exception(event_id, instance_key, replacement) VALUES($1, $2, nullif($3, 'null'::jsonb))",
                event_id,
                instance_key,
                rep
            );
        }
    }

    if seen_uids.is_empty() {
        q!(
            &mut *tx,
            "DELETE FROM event WHERE calendar_id=$1",
            calendar_id
        );
    } else {
        let uid_json = json!(seen_uids);
        q!(
            &mut *tx,
            "DELETE FROM event WHERE calendar_id=$1 AND uid <> ALL(SELECT jsonb_array_elements_text($2::jsonb))",
            calendar_id,
            uid_json
        );
    }

    q!(
        &mut *tx,
        "UPDATE calendar_subscription SET last_refreshed_at=now(), last_status='ok', last_error=NULL WHERE calendar_id=$1",
        calendar_id
    );
    tx.commit().await?;
    Ok(())
}

async fn record_error(pool: &PgPool, calendar_id: &str, message: &str) -> Result<()> {
    let mut conn = pool.acquire().await?;
    q!(
        &mut *conn,
        "UPDATE calendar_subscription SET last_status='error', last_error=$2 WHERE calendar_id=$1",
        calendar_id,
        message
    );
    Ok(())
}

async fn refresh_due(pool: &PgPool) -> Result<()> {
    let due = {
        let mut conn = pool.acquire().await?;
        q!(
            &mut *conn,
            "SELECT s.calendar_id, COALESCE(u.settings->>'timezone', 'Asia/Ho_Chi_Minh') AS tz
             FROM calendar_subscription s
             JOIN app_user u ON u.id = s.owner_id
             WHERE s.last_refreshed_at IS NULL
                OR s.last_refreshed_at + (s.refresh_interval_minutes * interval '1 minute') <= now()"
        )
        .rows
    };
    for row in due {
        let cid = text(&row["calendar_id"]).to_owned();
        let tz = text(&row["tz"]).to_owned();
        let _ = refresh_by_id(pool, &cid, &tz).await;
    }
    Ok(())
}

/// Periodic background worker that refreshes due iCalendar feed subscriptions.
pub async fn run(pool: PgPool, mut stopping: watch::Receiver<()>) {
    let mut tick = tokio::time::interval(Duration::from_secs(60));
    loop {
        tokio::select! {
            _ = stopping.changed() => break,
            _ = tick.tick() => {
                let _ = refresh_due(&pool).await;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::{
        db,
        http::{ApiState, router},
    };
    use axum::{Router, http::StatusCode, routing::get};
    use std::sync::{Arc, Mutex};
    use tokio::net::TcpListener;
    use vietcal_client::{
        CalendarSubscriptionInput, Client, Error, EventInput, EventKind, Range, Register, Scope,
        Timed, TimetableImportInput, When,
    };

    fn status(err: Error) -> StatusCode {
        match err {
            Error::Http { status, .. } => status,
            other => panic!("unexpected error: {other:?}"),
        }
    }

    #[tokio::test]
    async fn subscription_subscribe_refresh_update_delete_and_retain_snapshot_on_error() {
        let Ok(database) = std::env::var("VIETCAL_TEST_DATABASE_URL") else {
            return;
        };
        let pool = sqlx::PgPool::connect(&database).await.unwrap();
        db::migrate(&pool, false).await.unwrap();

        let ics_v1 = "\
BEGIN:VCALENDAR\r\n\
VERSION:2.0\r\n\
PRODID:-//VietCalendar Test//EN\r\n\
BEGIN:VEVENT\r\n\
UID:feed-evt-1@test\r\n\
DTSTART:20261214T020000Z\r\n\
DTEND:20261214T030000Z\r\n\
SUMMARY:Lich thi Giai tich\r\n\
END:VEVENT\r\n\
BEGIN:VEVENT\r\n\
UID:feed-evt-2@test\r\n\
DTSTART:20261215T070000Z\r\n\
DTEND:20261215T080000Z\r\n\
SUMMARY:Lich thi Vat ly\r\n\
END:VEVENT\r\n\
END:VCALENDAR\r\n";

        let ics_v2 = "\
BEGIN:VCALENDAR\r\n\
VERSION:2.0\r\n\
PRODID:-//VietCalendar Test//EN\r\n\
BEGIN:VEVENT\r\n\
UID:feed-evt-1@test\r\n\
DTSTART:20261214T020000Z\r\n\
DTEND:20261214T030000Z\r\n\
SUMMARY:Lich thi Giai tich (Da doi phong)\r\n\
END:VEVENT\r\n\
BEGIN:VEVENT\r\n\
UID:feed-evt-3@test\r\n\
DTSTART:20261216T020000Z\r\n\
DTEND:20261216T030000Z\r\n\
SUMMARY:Lich thi Hoa hoc\r\n\
END:VEVENT\r\n\
END:VCALENDAR\r\n";

        let feed_state: Arc<Mutex<std::result::Result<String, StatusCode>>> =
            Arc::new(Mutex::new(Ok(ics_v1.to_string())));
        let feed_state_route = feed_state.clone();
        let feed_app = Router::new().route(
            "/schedule.ics",
            get(move || {
                let st = feed_state_route.lock().unwrap().clone();
                async move { st }
            }),
        );
        let feed_listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let feed_url = format!(
            "http://{}/schedule.ics",
            feed_listener.local_addr().unwrap()
        );
        let feed_server = tokio::spawn(async move {
            axum::serve(feed_listener, feed_app).await.unwrap();
        });

        let api_listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let api_url = format!("http://{}", api_listener.local_addr().unwrap());
        let app = router(ApiState {
            pool: pool.clone(),
            feco: None,
            local_auth: true,
            secure: false,
        })
        .unwrap();
        let api_server = tokio::spawn(async move {
            axum::serve(api_listener, app).await.unwrap();
        });

        let marker = &db::token()[..16];
        let client = Client::new(&api_url).unwrap();
        let auth = client
            .register(&Register {
                email: format!("sub-{marker}@example.com"),
                password: "password123".into(),
                name: "Người dùng thử".into(),
            })
            .await
            .unwrap();
        let authed = client.with_session(auth.access_token);

        // 1. Subscribe
        let sub = authed
            .create_subscription(&CalendarSubscriptionInput {
                name: "Lịch thi HK1".into(),
                url: feed_url.clone(),
                color: Some("#2b6cb0".into()),
                refresh_interval_minutes: Some(30),
            })
            .await
            .unwrap();
        assert_eq!(sub.last_status, "ok");
        assert!(sub.last_error.is_none());

        // Verify read-only calendar role is "details" and writes are rejected with 403
        let cals = authed.calendars().await.unwrap();
        let sub_cal = cals.iter().find(|c| c.id == sub.calendar_id).unwrap();
        assert_eq!(sub_cal.effective_role, vietcal_client::Permission::Details);
        let write_err = authed
            .create_event(&EventInput {
                calendar_id: sub.calendar_id.clone(),
                title: "Không được phép ghi".into(),
                when: When::Timed(Timed {
                    start: "2026-12-14T02:00:00Z".into(),
                    end: "2026-12-14T03:00:00Z".into(),
                    timezone: "Asia/Ho_Chi_Minh".into(),
                }),
                kind: EventKind::Event,
                busy: true,
                guests: vec![],
                resource_ids: vec![],
                reminders: vec![],
                repeat: None,
                description: None,
                location: None,
                meeting_url: None,
            })
            .await
            .unwrap_err();
        assert_eq!(status(write_err), StatusCode::FORBIDDEN);

        let range = Range {
            start: "2026-12-13T00:00:00Z".into(),
            end: "2026-12-20T00:00:00Z".into(),
        };
        let occs_v1 = authed
            .occurrences(&range, std::slice::from_ref(&sub.calendar_id), None)
            .await
            .unwrap();
        let titles_v1: Vec<&str> = occs_v1.iter().map(|o| o.title.as_str()).collect();
        assert_eq!(titles_v1, vec!["Lich thi Giai tich", "Lich thi Vat ly"]);

        // 2. Publisher updates evt-1, removes evt-2, adds evt-3 -> refresh without duplicates
        *feed_state.lock().unwrap() = Ok(ics_v2.to_string());
        let refreshed = authed.refresh_subscription(&sub.calendar_id).await.unwrap();
        assert_eq!(refreshed.last_status, "ok");
        let occs_v2 = authed
            .occurrences(&range, std::slice::from_ref(&sub.calendar_id), None)
            .await
            .unwrap();
        let titles_v2: Vec<&str> = occs_v2.iter().map(|o| o.title.as_str()).collect();
        assert_eq!(
            titles_v2,
            vec!["Lich thi Giai tich (Da doi phong)", "Lich thi Hoa hoc"]
        );

        // 3. Feed fails with HTTP 500 -> retains v2 snapshot and records error status
        *feed_state.lock().unwrap() = Err(StatusCode::INTERNAL_SERVER_ERROR);
        let failed_http = authed.refresh_subscription(&sub.calendar_id).await.unwrap();
        assert_eq!(failed_http.last_status, "error");
        assert!(failed_http.last_error.is_some());
        let occs_after_500 = authed
            .occurrences(&range, std::slice::from_ref(&sub.calendar_id), None)
            .await
            .unwrap();
        assert_eq!(
            occs_after_500
                .iter()
                .map(|o| o.title.as_str())
                .collect::<Vec<_>>(),
            titles_v2
        );

        // 4. Feed returns invalid ICS data -> still retains v2 snapshot and shows error
        *feed_state.lock().unwrap() = Ok("NOT A VALID ICS FILE".into());
        let failed_parse = authed.refresh_subscription(&sub.calendar_id).await.unwrap();
        assert_eq!(failed_parse.last_status, "error");
        assert!(failed_parse.last_error.is_some());
        let occs_after_bad = authed
            .occurrences(&range, std::slice::from_ref(&sub.calendar_id), None)
            .await
            .unwrap();
        assert_eq!(
            occs_after_bad
                .iter()
                .map(|o| o.title.as_str())
                .collect::<Vec<_>>(),
            titles_v2
        );

        // 5. Delete subscription
        authed.delete_subscription(&sub.calendar_id).await.unwrap();
        assert!(authed.subscriptions().await.unwrap().is_empty());

        feed_server.abort();
        api_server.abort();
    }

    #[tokio::test]
    async fn timetable_import_and_meeting_link_lifecycle() {
        let Ok(database) = std::env::var("VIETCAL_TEST_DATABASE_URL") else {
            return;
        };
        let pool = sqlx::PgPool::connect(&database).await.unwrap();
        db::migrate(&pool, false).await.unwrap();

        let api_listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let api_url = format!("http://{}", api_listener.local_addr().unwrap());
        let app = router(ApiState {
            pool: pool.clone(),
            feco: None,
            local_auth: true,
            secure: false,
        })
        .unwrap();
        let api_server = tokio::spawn(async move {
            axum::serve(api_listener, app).await.unwrap();
        });

        let marker = &db::token()[..16];
        let client = Client::new(&api_url).unwrap();
        let auth = client
            .register(&Register {
                email: format!("tt-{marker}@example.com"),
                password: "password123".into(),
                name: "Sinh viên".into(),
            })
            .await
            .unwrap();
        let authed = client.with_session(auth.access_token);
        let cal_id = authed
            .calendars()
            .await
            .unwrap()
            .into_iter()
            .find(|c| c.owner_id == auth.user.id)
            .unwrap()
            .id;

        // 1. Timetable import with 1 valid + 1 invalid (end before start)
        let csv = "\
Môn học,Thứ,Bắt đầu,Kết thúc,Từ ngày,Đến ngày,Phòng\n\
Giải tích 1,T2,07:30,09:30,2026-09-07,2026-09-28,B1-204\n\
Vật lý lỗi,T3,10:00,09:00,2026-09-07,2026-09-28,C1-102\n";
        let res = authed
            .import_timetable(
                &cal_id,
                &TimetableImportInput {
                    content: csv.into(),
                    default_term_start: None,
                    default_term_end: None,
                    timezone: Some("Asia/Ho_Chi_Minh".into()),
                    dry_run: Some(false),
                },
            )
            .await
            .unwrap();
        assert_eq!(res.created, 1);
        assert_eq!(res.skipped, 1);
        assert_eq!(res.valid_count, 1);
        assert_eq!(res.invalid_count, 1);
        assert!(!res.entries[1].valid);

        let occs = authed
            .occurrences(
                &Range {
                    start: "2026-09-01T00:00:00Z".into(),
                    end: "2026-10-15T00:00:00Z".into(),
                },
                std::slice::from_ref(&cal_id),
                None,
            )
            .await
            .unwrap();
        assert_eq!(occs.len(), 4);
        assert!(occs.iter().all(|o| o.title == "Giải tích 1"));

        // 2. Meeting link lifecycle: paste -> replace -> remove -> reject invalid
        let mut ev_in = EventInput {
            calendar_id: cal_id.clone(),
            title: "Họp trực tuyến".into(),
            when: When::Timed(Timed {
                start: "2026-12-15T02:00:00Z".into(),
                end: "2026-12-15T03:00:00Z".into(),
                timezone: "Asia/Ho_Chi_Minh".into(),
            }),
            kind: EventKind::Event,
            busy: true,
            guests: vec![],
            resource_ids: vec![],
            reminders: vec![],
            repeat: None,
            description: None,
            location: None,
            meeting_url: Some("https://meet.google.com/abc-defg-hij".into()),
        };
        let created = authed.create_event(&ev_in).await.unwrap();
        assert_eq!(
            created.meeting_url.as_deref(),
            Some("https://meet.google.com/abc-defg-hij")
        );

        // Replace with Teams link
        ev_in.meeting_url = Some("https://teams.microsoft.com/l/meetup-join/xyz".into());
        let replaced = authed
            .update_event(&created.id, Scope::All, None, &ev_in)
            .await
            .unwrap();
        assert_eq!(
            replaced.meeting_url.as_deref(),
            Some("https://teams.microsoft.com/l/meetup-join/xyz")
        );

        // Remove meeting link
        ev_in.meeting_url = None;
        let removed = authed
            .update_event(&created.id, Scope::All, None, &ev_in)
            .await
            .unwrap();
        assert!(removed.meeting_url.is_none());

        // Reject non-HTTP(S) link
        ev_in.meeting_url = Some("javascript:alert(1)".into());
        let bad = authed
            .update_event(&created.id, Scope::All, None, &ev_in)
            .await
            .unwrap_err();
        assert_eq!(status(bad), StatusCode::UNPROCESSABLE_ENTITY);

        api_server.abort();
    }
}

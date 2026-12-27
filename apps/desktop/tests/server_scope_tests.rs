//! What the V-Eco server receives when an occurrence of a series is edited or deleted.
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;
use vietcal_client::{Client, EventInput, Scope};
use vietcalendar_desktop::data::{CalendarSource, VietCalClientSource};

type Log = Arc<Mutex<Vec<(String, String, String)>>>;

fn series(start: &str, end: &str, title: &str) -> String {
    serde_json::json!({
        "id": "e1", "calendarId": "c1", "title": title,
        "when": {"start": start, "end": end, "timezone": "Asia/Ho_Chi_Minh"},
        "kind": "event", "busy": true, "guests": [], "resourceIds": [], "reminders": [],
        "repeat": {"rrule": "FREQ=DAILY"}
    })
    .to_string()
}

async fn server(log: Log) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    tokio::spawn(async move {
        while let Ok((mut socket, _)) = listener.accept().await {
            let mut data = Vec::new();
            let mut buf = [0u8; 4096];
            let (head, body) = loop {
                let n = socket.read(&mut buf).await.unwrap();
                data.extend_from_slice(&buf[..n]);
                let text = String::from_utf8_lossy(&data).into_owned();
                if let Some((head, body)) = text.split_once("\r\n\r\n") {
                    let length = head
                        .lines()
                        .find_map(|l| {
                            l.to_ascii_lowercase()
                                .strip_prefix("content-length:")
                                .and_then(|v| v.trim().parse::<usize>().ok())
                        })
                        .unwrap_or(0);
                    if body.len() >= length || n == 0 {
                        break (head.to_string(), body.to_string());
                    }
                }
            };
            let mut first = head.lines().next().unwrap().split_whitespace();
            let method = first.next().unwrap().to_string();
            let path = first.next().unwrap().to_string();
            // The stored series starts on the 22nd; the clicked occurrence is on the 28th.
            let reply = if method == "GET" && path.contains("instanceKey") {
                series(
                    "2026-12-28T19:00:00+07:00",
                    "2026-12-28T20:00:00+07:00",
                    "Họp",
                )
            } else {
                series(
                    "2026-12-22T19:00:00+07:00",
                    "2026-12-22T20:00:00+07:00",
                    "Họp",
                )
            };
            log.lock().unwrap().push((method, path, body));
            let response = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{reply}",
                reply.len()
            );
            socket.write_all(response.as_bytes()).await.unwrap();
        }
    });
    url
}

/// The form as it looks after opening the 28th and changing the given fields.
fn form(start: &str, end: &str, title: &str) -> EventInput {
    serde_json::from_str(&series(start, end, title)).unwrap()
}

fn mutate(edit: impl FnOnce(&mut VietCalClientSource, &egui::Context)) -> (String, String) {
    let rt = tokio::runtime::Runtime::new().unwrap();
    let log = Log::default();
    let url = rt.block_on(server(log.clone()));
    let dir = tempfile_dir();
    let ctx = egui::Context::default();
    let mut source = VietCalClientSource::new_with_cache_dir(
        Client::new(&url).unwrap(),
        "u-server-scope".into(),
        rt.handle().clone(),
        &ctx,
        Some(&dir),
    );
    edit(&mut source, &ctx);
    let deadline = Instant::now() + Duration::from_secs(10);
    let found = loop {
        source.poll();
        let found = log
            .lock()
            .unwrap()
            .iter()
            .find(|(method, ..)| method != "GET")
            .map(|(_, path, body)| (path.clone(), body.clone()));
        if let Some(found) = found {
            break found;
        }
        assert!(Instant::now() < deadline, "no write reached the server");
        std::thread::sleep(Duration::from_millis(20));
    };
    let _ = std::fs::remove_dir_all(dir);
    found
}

fn tempfile_dir() -> std::path::PathBuf {
    static NEXT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let n = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!("vietcal-scope-{}-{n}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn title_only_change_to_all_keeps_the_series_start_and_sends_no_instance_key() {
    let input = form(
        "2026-12-28T19:00:00+07:00",
        "2026-12-28T20:00:00+07:00",
        "Họp mới",
    );
    let (path, body) = mutate(|source, ctx| {
        source.update_event("e1", Scope::All, Some("e1:2026-12-28"), input, None, ctx);
    });
    assert!(!path.contains("instanceKey"), "{path}");
    let body: serde_json::Value = serde_json::from_str(&body).unwrap();
    assert_eq!(body["title"], "Họp mới");
    assert_eq!(body["when"]["start"], "2026-12-22T19:00:00+07:00");
}

#[test]
fn time_change_to_all_shifts_the_series_by_the_difference() {
    let input = form(
        "2026-12-28T20:00:00+07:00",
        "2026-12-28T21:00:00+07:00",
        "Họp",
    );
    let (_, body) = mutate(|source, ctx| {
        source.update_event("e1", Scope::All, Some("e1:2026-12-28"), input, None, ctx);
    });
    let body: serde_json::Value = serde_json::from_str(&body).unwrap();
    let start = chrono::DateTime::parse_from_rfc3339(body["when"]["start"].as_str().unwrap());
    let expected = chrono::DateTime::parse_from_rfc3339("2026-12-22T20:00:00+07:00");
    assert_eq!(start.unwrap(), expected.unwrap());
    assert_eq!(body["when"]["timezone"], "Asia/Ho_Chi_Minh");
}

#[test]
fn deleting_all_sends_no_instance_key() {
    let (path, _) = mutate(|source, ctx| {
        source.delete_event("e1", Scope::All, Some("e1:2026-12-28"), None, ctx);
    });
    assert!(!path.contains("instanceKey"), "{path}");
}

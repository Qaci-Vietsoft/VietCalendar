//! What the V-Eco server receives when an occurrence of a series is edited or deleted.
use chrono::{Local, NaiveDate, TimeZone};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;
use vietcal_client::{Client, EventInput, Scope, When as When_};
use vietcalendar_desktop::data::{CalendarSource, VietCalClientSource, When};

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
            let reply = if path.starts_with("/api/v1/calendars") {
                r##"[{"id":"c1","name":"Lịch","color":"#0f6e5c","orgDefault":"busy","effectiveRole":"manage","ownerId":"u"}]"##.to_string()
            } else if path.starts_with("/api/v1/occurrences") {
                let occurrences: Vec<_> = [22, 23, 28]
                    .map(|d| {
                        serde_json::json!({
                            "eventId": "e1", "instanceKey": format!("2026-12-{d}T12:00:00.000Z"),
                            "calendarId": "c1", "title": "Họp", "kind": "event", "busy": true,
                            "when": {"start": format!("2026-12-{d}T19:00:00+07:00"),
                                     "end": format!("2026-12-{d}T20:00:00+07:00"),
                                     "timezone": "Asia/Ho_Chi_Minh"}
                        })
                    })
                    .into();
                serde_json::to_string(&occurrences).unwrap()
            } else if method == "GET" && path.contains("instanceKey") {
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
        source.update_event("e1", Scope::All, Some(LAST), input, None, ctx);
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
        source.update_event("e1", Scope::All, Some(LAST), input, None, ctx);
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
        source.delete_event("e1", Scope::All, Some(LAST), None, ctx);
    });
    assert!(!path.contains("instanceKey"), "{path}");
}

const LAST: &str = "2026-12-28T12:00:00.000Z";

/// A source that has loaded three occurrences and read the 28th, then lost the network.
fn offline(check: impl FnOnce(&mut VietCalClientSource, &egui::Context)) {
    offline_with(true, |source, ctx, _| check(source, ctx));
}

fn offline_with(
    read_first: bool,
    check: impl FnOnce(&mut VietCalClientSource, &egui::Context, &Log),
) {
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
    let (from, to) = (day(1), day(31));
    let deadline = Instant::now() + Duration::from_secs(10);
    let mut read = false;
    loop {
        source.poll();
        source.ensure_range(from, to, &ctx);
        if source.list_occurrences(from, to).len() == 3 {
            if !read_first {
                break;
            }
            if !read {
                source.fetch_event("e1", Some(LAST), &ctx);
                read = true;
            }
            if source.take_fetched_event().is_some() {
                break;
            }
        }
        assert!(Instant::now() < deadline, "the source did not load");
        std::thread::sleep(Duration::from_millis(20));
    }
    source.set_offline_simulated(true);
    check(&mut source, &ctx, &log);
    let _ = std::fs::remove_dir_all(dir);
}

fn day(d: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(2026, 12, d).unwrap()
}

/// (start instant, title) of each occurrence, independent of the machine's zone.
fn listed(source: &VietCalClientSource) -> Vec<(String, String)> {
    source
        .list_occurrences(day(1), day(31))
        .into_iter()
        .map(|o| {
            let When::Timed { start, .. } = o.when else {
                panic!("timed")
            };
            let utc = Local.from_local_datetime(&start).unwrap().to_utc();
            (utc.format("%d %H:%M").to_string(), o.title)
        })
        .collect()
}

#[test]
fn offline_title_change_to_all_keeps_every_date() {
    offline(|source, ctx| {
        let input = form(
            "2026-12-28T19:00:00+07:00",
            "2026-12-28T20:00:00+07:00",
            "Mới",
        );
        source.update_event("e1", Scope::All, Some(LAST), input, None, ctx);
        let expected = ["22 12:00", "23 12:00", "28 12:00"].map(|d| (d.into(), "Mới".into()));
        assert_eq!(listed(source), expected);
    });
}

#[test]
fn offline_time_change_to_all_shifts_each_date_and_holds_back_further_changes() {
    offline(|source, ctx| {
        let input = form(
            "2026-12-28T20:00:00+07:00",
            "2026-12-28T21:00:00+07:00",
            "Họp",
        );
        source.update_event("e1", Scope::All, Some(LAST), input.clone(), None, ctx);
        let expected = ["22 13:00", "23 13:00", "28 13:00"].map(|d| (d.into(), "Họp".into()));
        assert_eq!(listed(source), expected);
        // The queued change will rename the occurrences on the server.
        source.update_event("e1", Scope::All, Some(LAST), input, None, ctx);
        source.delete_event("e1", Scope::This, Some(LAST), None, ctx);
        assert_eq!(source.pending_mutations_count(), 1);
        assert_eq!(listed(source), expected);
        assert!(source.error().is_some());
    });
}

#[test]
fn an_occurrence_opened_offline_carries_its_own_date() {
    offline(|source, ctx| {
        let key = "2026-12-23T12:00:00.000Z";
        source.fetch_event("e1", Some(key), ctx);
        source.poll();
        let (event, asked) = source.take_fetched_event().expect("read from the cache");
        assert_eq!(asked.as_deref(), Some(key));
        assert!(event.repeat.is_some());
        let When_::Timed(when) = event.when else {
            panic!("timed")
        };
        let start = chrono::DateTime::parse_from_rfc3339(&when.start).unwrap();
        assert_eq!(start.to_utc().to_rfc3339(), "2026-12-23T12:00:00+00:00");
    });
}

#[test]
fn an_event_never_read_is_edited_offline_without_touching_the_rest_of_its_series() {
    offline_with(false, |source, ctx, log| {
        let key = "2026-12-23T12:00:00.000Z";
        source.fetch_event("e1", Some(key), ctx);
        let (shown, _) = source.take_fetched_event().expect("what the grid knows");
        // It might be a series: deleting it now is refused.
        source.delete_event("e1", Scope::All, Some(key), None, ctx);
        assert_eq!(source.pending_mutations_count(), 0);
        assert!(source.error().is_some());
        let mut input: EventInput =
            serde_json::from_value(serde_json::to_value(&shown).unwrap()).unwrap();
        input.title = "Mới".into();
        source.update_event("e1", Scope::All, Some(key), input, None, ctx);
        assert_eq!(source.pending_mutations_count(), 1);

        source.set_offline_simulated(false);
        let deadline = Instant::now() + Duration::from_secs(10);
        while source.pending_mutations_count() > 0 {
            source.sync_pending(ctx);
            source.poll();
            assert!(Instant::now() < deadline, "not replayed");
            std::thread::sleep(Duration::from_millis(20));
        }
        let writes: Vec<_> = log
            .lock()
            .unwrap()
            .iter()
            .filter(|(method, ..)| method != "GET" && method != "POST")
            .cloned()
            .collect();
        assert_eq!(writes.len(), 1);
        let (_, path, body) = &writes[0];
        assert!(path.contains("scope=this"), "{path}");
        let body: serde_json::Value = serde_json::from_str(body).unwrap();
        assert_eq!(body["title"], "Mới");
        assert_eq!(body["repeat"]["rrule"], "FREQ=DAILY");
    });
}

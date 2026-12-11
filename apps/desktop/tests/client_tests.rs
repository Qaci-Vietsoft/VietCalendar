use chrono::{NaiveDate, NaiveTime};
use egui_kittest::{Harness, kittest::Queryable};
use std::sync::{
    Arc,
    atomic::{AtomicUsize, Ordering},
};
use std::time::{Duration, Instant};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;
use vietcalendar_desktop::VietCalendarApp;
use vietcalendar_desktop::auth::{InMemoryTokenStore, TokenStore};

async fn spawn_mock_server<F>(handler: F) -> String
where
    F: Fn(&str, &str) -> (u16, Vec<(&'static str, &'static str)>, String) + Send + Sync + 'static,
{
    let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
    let addr = listener.local_addr().expect("local_addr");
    let handler = Arc::new(handler);
    tokio::spawn(async move {
        loop {
            let Ok((mut socket, _)) = listener.accept().await else {
                break;
            };
            let handler = handler.clone();
            tokio::spawn(async move {
                let mut buf = vec![0u8; 8192];
                let Ok(n) = socket.read(&mut buf).await else {
                    return;
                };
                if n == 0 {
                    return;
                }
                let req = String::from_utf8_lossy(&buf[..n]);
                let first_line = req.lines().next().unwrap_or("");
                let mut parts = first_line.split_whitespace();
                let method = parts.next().unwrap_or("GET");
                let path = parts.next().unwrap_or("/");
                let (status, extra_headers, body) = handler(method, path);
                let reason = match status {
                    200 => "OK",
                    401 => "Unauthorized",
                    409 => "Conflict",
                    _ => "Internal Server Error",
                };
                let mut resp = format!(
                    "HTTP/1.1 {status} {reason}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n",
                    body.len()
                );
                for (k, v) in extra_headers {
                    resp.push_str(&format!("{k}: {v}\r\n"));
                }
                resp.push_str("\r\n");
                resp.push_str(&body);
                let _ = socket.write_all(resp.as_bytes()).await;
            });
        }
    });
    format!("http://{addr}")
}

fn run_until(harness: &mut Harness<'_, VietCalendarApp>, pred: impl Fn(&VietCalendarApp) -> bool) {
    let deadline = Instant::now() + Duration::from_secs(5);
    while Instant::now() < deadline {
        harness.step();
        if pred(harness.state()) {
            return;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    panic!(
        "condition not met within timeout: signed_in={}, loading={}, cals={}, auth_err={:?}, src_err={:?}",
        harness.state().is_signed_in(),
        harness.state().is_loading(),
        harness.state().calendar_count(),
        harness.state().auth_error(),
        harness.state().source_error(),
    );
}

#[test]
fn dev_login_loads_calendars_and_occurrences_from_mock_server() {
    let rt = tokio::runtime::Runtime::new().unwrap();
    vietcalendar_desktop::cache::wipe_account_cache(None, "u-dev-login");
    let server_url = rt.block_on(spawn_mock_server(|method, path| {
        if method == "POST" && path == "/api/v1/auth/login" {
            return (
                200,
                vec![("Set-Cookie", "vc_session=mock-vc-token; Path=/; HttpOnly")],
                r#"{"id":"u-dev-login","name":"Nguyễn Minh An","email":"admin@vietcalendar.local","orgRole":"admin"}"#
                    .to_string(),
            );
        }
        if method == "GET" && path == "/api/v1/calendars" {
            return (
                200,
                vec![],
                r##"[
                    {"id":"c1","name":"Lịch cá nhân","color":"#0f6e5c","orgDefault":"busy","effectiveRole":"manage","ownerId":"u-dev-login"},
                    {"id":"c2","name":"Nhóm Sản phẩm","color":"#4b55b8","orgDefault":"details","effectiveRole":"edit","ownerId":"u2"}
                ]"##
                .to_string(),
            );
        }
        if method == "GET" && path.starts_with("/api/v1/occurrences") {
            return (
                200,
                vec![],
                r#"[{
                    "answer":"yes",
                    "eventId":"e1",
                    "instanceKey":"e1:2026-12-09",
                    "calendarId":"c1",
                    "title":"Họp giao ban trực tiếp",
                    "when":{"start":"2026-12-09T09:00:00+07:00","end":"2026-12-09T10:00:00+07:00","timezone":"Asia/Ho_Chi_Minh"},
                    "kind":"event",
                    "busy":true
                }]"#
                .to_string(),
            );
        }
        (404, vec![], r#"{"code":"not_found","message":"Not found"}"#.to_string())
    }));

    let today = NaiveDate::from_ymd_opt(2026, 12, 9).unwrap();
    let now_time = NaiveTime::from_hms_opt(10, 0, 0).unwrap();
    let token_store = Arc::new(InMemoryTokenStore::default());

    let mut harness = Harness::builder()
        .with_size(egui::vec2(1280.0, 800.0))
        .build_eframe(move |_cc| {
            let mut app = VietCalendarApp::live_with_options(
                today,
                now_time,
                server_url.clone(),
                token_store.clone(),
            );
            app.login_email = "admin@vietcalendar.local".to_string();
            app.login_password = "VietCalendarDemo".to_string();
            app
        });

    // Wait for startup auth check to land on SignIn screen
    run_until(&mut harness, |s| !s.is_signed_in());
    harness.get_by_label("Đăng nhập").click();

    run_until(&mut harness, |s| {
        s.is_signed_in() && s.calendar_count() == 2 && !s.is_loading()
    });
    assert!(harness.state().source_error().is_none());
}

#[test]
fn server_error_shows_vietnamese_error_and_retry_recovers() {
    let rt = tokio::runtime::Runtime::new().unwrap();
    vietcalendar_desktop::cache::wipe_account_cache(None, "u-srv-err");
    let cal_calls = Arc::new(AtomicUsize::new(0));
    let cal_calls_clone = cal_calls.clone();

    let server_url = rt.block_on(spawn_mock_server(move |method, path| {
        if method == "POST" && path == "/api/v1/auth/login" {
            return (
                200,
                vec![("Set-Cookie", "vc_session=mock-vc-token; Path=/; HttpOnly")],
                r#"{"id":"u-srv-err","name":"An","email":"an@example.test","orgRole":"member"}"#
                    .to_string(),
            );
        }
        if method == "GET" && path == "/api/v1/calendars" {
            let n = cal_calls_clone.fetch_add(1, Ordering::SeqCst);
            if n == 0 {
                return (
                    500,
                    vec![],
                    r#"{"code":"internal","message":"Database offline"}"#.to_string(),
                );
            }
            return (
                200,
                vec![],
                r##"[{"id":"c1","name":"Lịch chính","color":"#0f6e5c","orgDefault":"busy","effectiveRole":"manage","ownerId":"u-srv-err"}]"##
                    .to_string(),
            );
        }
        if method == "GET" && path.starts_with("/api/v1/occurrences") {
            return (200, vec![], "[]".to_string());
        }
        (404, vec![], "{}".to_string())
    }));

    let today = NaiveDate::from_ymd_opt(2026, 12, 9).unwrap();
    let now_time = NaiveTime::from_hms_opt(10, 0, 0).unwrap();
    let token_store = Arc::new(InMemoryTokenStore::default());

    let mut harness = Harness::builder()
        .with_size(egui::vec2(1280.0, 800.0))
        .build_eframe(move |_cc| {
            let mut app = VietCalendarApp::live_with_options(
                today,
                now_time,
                server_url.clone(),
                token_store.clone(),
            );
            app.login_email = "an@example.test".to_string();
            app.login_password = "pw".to_string();
            app
        });

    run_until(&mut harness, |s| !s.is_signed_in());
    harness.get_by_label("Đăng nhập").click();

    run_until(&mut harness, |s| {
        s.is_signed_in() && s.source_error().is_some()
    });
    assert!(
        harness
            .state()
            .source_error()
            .unwrap()
            .contains("Máy chủ trả về lỗi 500")
    );

    harness.get_by_label("Thử lại").click();
    run_until(&mut harness, |s| {
        s.calendar_count() == 1 && !s.is_loading() && s.source_error().is_none()
    });
}

// OpenSpec Scenario (egui-desktop-client): Khởi chạy từ F-Launcher với mã khởi chạy
#[test]
fn feco_exchange_and_keychain_store_work_against_mock_server() {
    let rt = tokio::runtime::Runtime::new().unwrap();
    let server_url = rt.block_on(spawn_mock_server(|method, path| {
        if method == "POST" && path == "/api/v1/auth/feco/exchange" {
            return (
                200,
                vec![],
                r#"{"accessToken":"vc-session-from-feco","user":{"id":"u-feco","name":"Trần Bình","email":"binh@feco.vn","orgRole":"member"}}"#
                    .to_string(),
            );
        }
        if method == "GET" && path == "/api/v1/calendars" {
            return (
                200,
                vec![],
                r##"[{"id":"c-feco","name":"Lịch F-Eco","color":"#0f6e5c","orgDefault":"busy","effectiveRole":"manage","ownerId":"u-feco"}]"##
                    .to_string(),
            );
        }
        (404, vec![], "{}".to_string())
    }));

    let store = InMemoryTokenStore::default();
    store.save_refresh_token("rt-feco-123");
    assert_eq!(store.load_refresh_token().as_deref(), Some("rt-feco-123"));

    rt.block_on(async {
        let client = vietcal_client::Client::new(&server_url).unwrap();
        let session = client
            .exchange_feco("feco-access-xyz", false)
            .await
            .unwrap();
        assert_eq!(session.user.name, "Trần Bình");
        let authed = client.with_session(session.access_token);
        let cals = authed.calendars().await.unwrap();
        assert_eq!(cals.len(), 1);
        assert_eq!(cals[0].name, "Lịch F-Eco");
    });
}

#[test]
#[ignore = "requires isolated local VietCalendar compose server (e.g. http://127.0.0.1:3161)"]
fn live_e2e_week_view_screenshot() {
    let server_url = std::env::var("VIETCALENDAR_E2E_URL")
        .unwrap_or_else(|_| "http://127.0.0.1:3161".to_string());
    let now = chrono::Local::now();
    let token_store = Arc::new(InMemoryTokenStore::default());

    let mut harness = Harness::builder()
        .with_size(egui::vec2(1280.0, 800.0))
        .build_eframe(move |_cc| {
            let mut app = VietCalendarApp::live_with_options(
                now.date_naive(),
                now.time(),
                server_url.clone(),
                token_store.clone(),
            );
            app.login_email = "admin@vietcalendar.local".to_string();
            app.login_password = "VietCalendarDemo".to_string();
            app
        });

    run_until(&mut harness, |s| !s.is_signed_in());
    harness.get_by_label("Đăng nhập").click();
    run_until(&mut harness, |s| {
        s.is_signed_in() && s.calendar_count() > 0 && !s.is_loading()
    });
    assert!(harness.state().source_error().is_none());
    harness.step();
    harness.step();

    let out_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("screenshots");
    std::fs::create_dir_all(&out_dir).expect("create screenshots dir");
    let img = harness.render().expect("render live week view");
    img.save(out_dir.join("week-live.png"))
        .expect("save week-live.png");
}

#[test]
#[ignore = "requires isolated local VietCalendar compose server (e.g. http://127.0.0.1:3171)"]
fn live_e2e_d2_quick_create_and_undo() {
    let server_url = std::env::var("VIETCALENDAR_E2E_URL")
        .unwrap_or_else(|_| "http://127.0.0.1:3171".to_string());
    let now = chrono::Local::now();
    let today = now.date_naive();
    let token_store = Arc::new(InMemoryTokenStore::default());

    let mut harness = Harness::builder()
        .with_size(egui::vec2(1280.0, 800.0))
        .build_eframe(move |_cc| {
            let mut app = VietCalendarApp::live_with_options(
                today,
                now.time(),
                server_url.clone(),
                token_store.clone(),
            );
            app.login_email = "admin@vietcalendar.local".to_string();
            app.login_password = "VietCalendarDemo".to_string();
            app
        });

    run_until(&mut harness, |s| !s.is_signed_in());
    harness.get_by_label("Đăng nhập").click();
    run_until(&mut harness, |s| {
        s.is_signed_in() && s.calendar_count() > 0 && !s.is_loading()
    });
    assert!(harness.state().source_error().is_none());

    // Dismiss first-run tour if open
    if harness.state().tour.open {
        harness.key_press(egui::Key::Escape);
        harness.run();
    }

    let initial_count = harness.state().occurrence_count(today, today);

    // Quick-create via C + Vietnamese title + Enter
    harness.key_press(egui::Key::C);
    harness.run();
    harness
        .input_mut()
        .events
        .push(egui::Event::Text("Kiểm thử D2 E2E".to_string()));
    harness.run();
    harness.key_press(egui::Key::Enter);
    run_until(&mut harness, |s| {
        !s.is_loading() && s.occurrence_count(today, today) == initial_count + 1
    });
    assert!(harness.state().source_error().is_none());
    assert_eq!(harness.state().undo_count(), 1);

    // Undo via "Hoàn tác" snackbar button
    harness.get_by_label("Hoàn tác").click();
    run_until(&mut harness, |s| {
        !s.is_loading() && s.occurrence_count(today, today) == initial_count
    });
    assert!(harness.state().source_error().is_none());
}

#[test]
#[ignore = "requires isolated local VietCalendar compose server (e.g. http://127.0.0.1:3181)"]
fn live_e2e_d3_collaboration_and_ics() {
    let server_url = std::env::var("VIETCALENDAR_E2E_URL")
        .unwrap_or_else(|_| "http://127.0.0.1:3181".to_string());
    let now = chrono::Local::now();
    let today = now.date_naive();
    let token_store = Arc::new(InMemoryTokenStore::default());

    let mut harness = Harness::builder()
        .with_size(egui::vec2(1280.0, 800.0))
        .build_eframe(move |_cc| {
            let mut app = VietCalendarApp::live_with_options(
                today,
                now.time(),
                server_url.clone(),
                token_store.clone(),
            );
            app.login_email = "admin@vietcalendar.local".to_string();
            app.login_password = "VietCalendarDemo".to_string();
            app
        });

    run_until(&mut harness, |s| !s.is_signed_in());
    harness.get_by_label("Đăng nhập").click();
    run_until(&mut harness, |s| {
        s.is_signed_in() && s.calendar_count() > 0 && !s.is_loading()
    });
    assert!(harness.state().source_error().is_none());

    if harness.state().tour.open {
        harness.key_press(egui::Key::Escape);
        harness.run();
    }

    // Export .ics from live server and verify VCALENDAR header
    let temp_ics = std::env::temp_dir().join(format!("vietcal-live-d3-{}.ics", std::process::id()));
    let _ = std::fs::remove_file(&temp_ics);

    harness.get_by_label("Cài đặt").click();
    harness.run();
    harness.get_by_label("Nhập / xuất .ics").click();
    harness.run();
    harness.state_mut().ics_dialog.pending_export_path = Some(temp_ics.clone());
    harness.get_by_label("Xuất .ics").click();
    run_until(&mut harness, |s| {
        s.ics_dialog.status.is_some() || s.ics_dialog.error.is_some()
    });
    assert!(harness.state().ics_dialog.error.is_none());
    let exported = std::fs::read_to_string(&temp_ics).expect("live exported ics");
    assert!(exported.contains("BEGIN:VCALENDAR"));
    let _ = std::fs::remove_file(&temp_ics);

    harness.key_press(egui::Key::Escape);
    harness.run();
}

// OpenSpec Scenario (egui-desktop-client): Tạo và sửa ngoại tuyến rồi kết nối lại
#[test]
fn offline_queue_replay_and_409_conflict_resolution() {
    let rt = tokio::runtime::Runtime::new().unwrap();
    let put_calls = Arc::new(AtomicUsize::new(0));
    let put_calls_srv = put_calls.clone();

    let server_url = rt.block_on(spawn_mock_server(move |method, path| {
        if method == "POST" && path == "/api/v1/auth/login" {
            return (
                200,
                vec![("Set-Cookie", "vc_session=mock-d4-token; Path=/; HttpOnly")],
                r#"{"id":"u-d4-conflict","name":"An D4","email":"an@vietcalendar.local","orgRole":"member"}"#
                    .to_string(),
            );
        }
        if method == "GET" && path == "/api/v1/calendars" {
            return (
                200,
                vec![],
                r##"[{"id":"c1","name":"Lịch cá nhân","color":"#0f6e5c","orgDefault":"busy","effectiveRole":"manage","ownerId":"u-d4-conflict"}]"##
                    .to_string(),
            );
        }
        if method == "GET" && path.starts_with("/api/v1/occurrences") {
            return (
                200,
                vec![],
                r#"[{
                    "answer":"yes",
                    "eventId":"e1",
                    "instanceKey":"e1:2026-12-09",
                    "calendarId":"c1",
                    "title":"Họp D4",
                    "when":{"start":"2026-12-09T16:00:00+07:00","end":"2026-12-09T17:00:00+07:00","timezone":"Asia/Ho_Chi_Minh"},
                    "kind":"event",
                    "busy":true
                }]"#
                .to_string(),
            );
        }
        if method == "GET" && path.starts_with("/api/v1/events/e1") {
            return (
                200,
                vec![],
                r#"{"id":"e1","calendarId":"c1","title":"Họp D4","when":{"start":"2026-12-09T16:00:00+07:00","end":"2026-12-09T17:00:00+07:00","timezone":"Asia/Ho_Chi_Minh"},"kind":"event","busy":true,"guests":[],"resourceIds":[],"reminders":[]}"#
                    .to_string(),
            );
        }
        if method == "PUT" && path.starts_with("/api/v1/events/e1") {
            let n = put_calls_srv.fetch_add(1, Ordering::SeqCst);
            if n == 0 {
                return (
                    409,
                    vec![],
                    r#"{"code":"conflict","message":"Event modified on server"}"#.to_string(),
                );
            }
            return (
                200,
                vec![],
                r#"{"id":"e1","calendarId":"c1","title":"Họp D4 (Đã sửa ngoại tuyến)","when":{"start":"2026-12-09T16:00:00+07:00","end":"2026-12-09T17:00:00+07:00","timezone":"Asia/Ho_Chi_Minh"},"kind":"event","busy":true,"guests":[],"resourceIds":[],"reminders":[]}"#
                    .to_string(),
            );
        }
        (200, vec![], "[]".to_string())
    }));

    // Clean any prior cache for u-d4-conflict
    vietcalendar_desktop::cache::wipe_account_cache(None, "u-d4-conflict");

    let today = NaiveDate::from_ymd_opt(2026, 12, 9).unwrap();
    let now_time = NaiveTime::from_hms_opt(8, 30, 0).unwrap();
    let token_store = Arc::new(InMemoryTokenStore::default());

    let mut harness = Harness::builder()
        .with_size(egui::vec2(1280.0, 800.0))
        .build_eframe(move |_cc| {
            let mut app =
                VietCalendarApp::live_with_options(today, now_time, server_url, token_store);
            app.login_email = "an@vietcalendar.local".to_string();
            app.login_password = "demo".to_string();
            app.tour.open = false;
            app
        });

    run_until(&mut harness, |s| !s.is_signed_in());
    harness.get_by_label("Đăng nhập").click();
    run_until(&mut harness, |s| {
        s.is_signed_in() && s.calendar_count() == 1 && !s.is_loading()
    });
    run_until(&mut harness, |s| s.occurrence_count(today, today) >= 1);

    // Go offline and edit "Họp D4" -> queued in SQLite
    harness.state_mut().set_offline_simulated(true);
    harness.run();
    harness.get_by_label("Họp D4").click();
    harness.run();
    harness.get_by_label("Sửa").click();
    harness.run();
    harness.run();
    if let Some(ed) = &mut harness.state_mut().event_editor {
        ed.title = "Họp D4 (Đã sửa ngoại tuyến)".to_string();
    }
    harness.get_by_label("Lưu").click();
    harness.run();
    assert_eq!(harness.state().pending_mutations_count(), 1);
    assert!(
        harness
            .query_by_label("Ngoại tuyến · 1 thay đổi chờ đồng bộ")
            .is_some()
    );

    // Reconnect -> FIFO replay hits 409 -> Vietnamese conflict dialog opens
    harness.state_mut().set_offline_simulated(false);
    run_until(&mut harness, |s| {
        s.pending_mutations_count() == 1 && put_calls.load(Ordering::SeqCst) >= 1
    });
    harness.run();
    assert!(harness.query_by_label("Giữ bản cục bộ").is_some());

    // Keep local -> retries PUT -> succeeds -> queue empty
    harness.get_by_label("Giữ bản cục bộ").click();
    run_until(&mut harness, |s| s.pending_mutations_count() == 0);
    assert_eq!(put_calls.load(Ordering::SeqCst), 2);

    vietcalendar_desktop::cache::wipe_account_cache(None, "u-d4-conflict");
}

#[test]
#[ignore = "requires local VietCalendar docker compose server (VIETCALENDAR_E2E_URL) and GPU/wgpu"]
fn live_e2e_design_system_screenshots() {
    use vietcalendar_desktop::theme::ThemeMode;
    use vietcalendar_desktop::views::CalendarView;

    let server_url = std::env::var("VIETCALENDAR_E2E_URL")
        .unwrap_or_else(|_| "http://127.0.0.1:3000".to_string());
    let out_dir = std::env::var("VIETCALENDAR_SHOT_DIR")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|_| std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("screenshots"));
    std::fs::create_dir_all(&out_dir).expect("create screenshots dir");

    let now = chrono::Local::now();
    let token_store = Arc::new(InMemoryTokenStore::default());

    let mut harness = Harness::builder()
        .with_size(egui::vec2(1280.0, 800.0))
        .build_eframe(move |_cc| {
            let mut app = VietCalendarApp::live_with_options(
                now.date_naive(),
                now.time(),
                server_url.clone(),
                token_store.clone(),
            );
            app.login_email = "admin@vietcalendar.local".to_string();
            app.login_password = "VietCalendarDemo".to_string();
            app.tour.open = false;
            app
        });

    run_until(&mut harness, |s| !s.is_signed_in());
    harness.get_by_label("Đăng nhập").click();
    run_until(&mut harness, |s| {
        s.is_signed_in() && s.calendar_count() > 0 && !s.is_loading()
    });
    assert!(harness.state().source_error().is_none());
    harness.step();
    harness.step();

    // 1. Week Light
    harness.state_mut().view = CalendarView::Week;
    harness.state_mut().theme_mode = ThemeMode::Light;
    harness.step();
    harness.step();
    harness
        .render()
        .expect("render week-light")
        .save(out_dir.join("week-light.png"))
        .expect("save week-light.png");

    // 2. Week Dark
    harness.state_mut().theme_mode = ThemeMode::Dark;
    harness.step();
    harness.step();
    harness
        .render()
        .expect("render week-dark")
        .save(out_dir.join("week-dark.png"))
        .expect("save week-dark.png");

    // 3. Month Light
    harness.state_mut().theme_mode = ThemeMode::Light;
    harness.state_mut().view = CalendarView::Month;
    harness.step();
    harness.step();
    harness
        .render()
        .expect("render month-light")
        .save(out_dir.join("month-light.png"))
        .expect("save month-light.png");

    // 4. Event Editor Light
    harness.state_mut().view = CalendarView::Week;
    harness.step();
    harness.key_press(egui::Key::C);
    harness.step();
    harness.get_by_label("Thêm tùy chọn").click();
    harness.step();
    harness.step();
    harness
        .render()
        .expect("render editor-light")
        .save(out_dir.join("editor-light.png"))
        .expect("save editor-light.png");
    harness.state_mut().event_editor = None;
    harness.step();

    // 5. Dialog (.ics import/export) Light
    harness.get_by_label("Cài đặt").click();
    harness.run();
    harness.get_by_label("Nhập / xuất .ics").click();
    harness.run();
    harness
        .render()
        .expect("render dialog-ics-light")
        .save(out_dir.join("dialog-ics-light.png"))
        .expect("save dialog-ics-light.png");
}

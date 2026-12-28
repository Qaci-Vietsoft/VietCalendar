//! Without a configured server the app makes no request (change `update-local-without-server`).
//! This binary holds one test because it sets process environment variables.

use chrono::{NaiveDate, NaiveTime};
use egui_kittest::{Harness, kittest::Queryable};
use std::io::Write;
use std::net::TcpListener;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use vietcalendar_desktop::VietCalendarApp;
use vietcalendar_desktop::auth::{InMemoryTokenStore, TokenStore, default_server_url};

/// Counts connections and drops them.
fn trap() -> (String, Arc<AtomicUsize>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    let hits = Arc::new(AtomicUsize::new(0));
    let seen = hits.clone();
    std::thread::spawn(move || {
        for mut stream in listener.incoming().flatten() {
            seen.fetch_add(1, Ordering::SeqCst);
            let _ = stream.write_all(b"HTTP/1.1 503 Service Unavailable\r\n\r\n");
        }
    });
    (url, hits)
}

#[test]
fn fresh_and_upgraded_profiles_call_no_server_even_from_the_launcher() {
    let (proxy, proxied) = trap();
    let (identity, identity_hits) = trap();
    let root = std::env::temp_dir().join(format!("vietcal-noserver-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    // Every non-local request goes to the proxy trap, so nothing can reach a real host.
    // SAFETY: the only test in this binary; no other thread reads the environment yet.
    unsafe {
        for key in ["HTTP_PROXY", "HTTPS_PROXY", "ALL_PROXY"] {
            std::env::set_var(key, &proxy);
            std::env::set_var(key.to_lowercase(), &proxy);
        }
        std::env::set_var("NO_PROXY", "");
        std::env::set_var("no_proxy", "");
        std::env::set_var("FECO_APP_DATA_DIR", &root);
        std::env::set_var("FECO_LAUNCH_CODE", "launch-code");
        std::env::set_var("FECO_CLIENT_ID", "vietcalendar");
        std::env::set_var("FECO_ISSUER_URL", &identity);
        std::env::set_var("FECO_SERVER_URL", &identity);
        std::env::remove_var("VIETCALENDAR_SERVER_URL");
        // The linked account's sign-in is looked up in the keychain; keep it off the desktop's.
        std::env::set_var("DBUS_SESSION_BUS_ADDRESS", "unix:path=/nonexistent");
    }

    for (profile, saved, feco_server) in [
        ("fresh", None, identity.as_str()),
        (
            "v0.1.3",
            Some("https://vietcalendar-api.onrender.com\n"),
            identity.as_str(),
        ),
        ("local-launcher", None, "http://127.0.0.1:8080/"),
    ] {
        let dir = root.join(profile);
        std::fs::create_dir_all(&dir).unwrap();
        // SAFETY: as above; the previous app has been dropped.
        unsafe {
            std::env::set_var("FECO_APP_DATA_DIR", &dir);
            std::env::set_var("FECO_SERVER_URL", feco_server);
        }
        let cache = dir.join("cache").join("unsent-edits");
        if let Some(saved) = saved {
            std::fs::write(dir.join("server-url.txt"), saved).unwrap();
            std::fs::create_dir_all(cache.parent().unwrap()).unwrap();
            std::fs::write(&cache, "kept").unwrap();
            // Also a linked Google account with edits still waiting.
            let db = rusqlite::Connection::open(dir.join("local-accounts.db")).unwrap();
            db.execute_batch(include_str!("../../../crates/vietcal-store/src/v0_1_3.sql"))
                .unwrap();
            db.execute_batch(include_str!(
                "../../../crates/vietcal-store/src/v0_1_3_linked.sql"
            ))
            .unwrap();
        }
        let tokens = Arc::new(InMemoryTokenStore::with_token("saved-refresh-token"));
        let server_url = default_server_url();
        assert_eq!(server_url, "", "{profile}");

        let (store, app_tokens) = (dir.clone(), tokens.clone());
        let mut harness = Harness::builder()
            .with_size(egui::vec2(1280.0, 800.0))
            .build_eframe(move |_cc| {
                VietCalendarApp::device_first_with_options(
                    NaiveDate::from_ymd_opt(2026, 12, 14).unwrap(),
                    NaiveTime::from_hms_opt(10, 0, 0).unwrap(),
                    server_url.clone(),
                    app_tokens.clone(),
                    Some(store.clone()),
                )
            });
        for _ in 0..50 {
            harness.step();
            std::thread::sleep(std::time::Duration::from_millis(20));
        }

        assert!(!harness.state().has_server_session());
        assert!(harness.query_by_label("Đăng nhập V-Eco").is_none());
        assert!(harness.query_by_label_contains("V-Eco").is_none());
        assert!(harness.query_by_label("Danh bạ").is_some());
        assert_eq!(
            tokens.load_refresh_token().as_deref(),
            Some("saved-refresh-token")
        );
        if let Some(saved) = saved {
            assert_eq!(std::fs::read_to_string(&cache).unwrap(), "kept");
            assert_eq!(harness.state().calendar_count(), 2);
            assert!(harness.query_by_label_contains("Giao ban tuần").is_some());
            assert!(harness.query_by_label_contains("Gặp khách").is_some());
            let db = rusqlite::Connection::open(dir.join("local-accounts.db")).unwrap();
            let queued: i64 = db
                .query_row("SELECT COUNT(*) FROM outbox WHERE failed=0", [], |row| {
                    row.get(0)
                })
                .unwrap();
            assert_eq!(queued, 3);
            assert_eq!(
                std::fs::read_to_string(dir.join("server-url.txt")).unwrap(),
                saved
            );
        }
    }

    assert_eq!(proxied.load(Ordering::SeqCst), 0, "a server was called");
    assert_eq!(
        identity_hits.load(Ordering::SeqCst),
        0,
        "identity was called"
    );
    let _ = std::fs::remove_dir_all(&root);
}

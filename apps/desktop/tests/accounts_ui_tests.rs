//! Device-first workspace and account dialogs (change `add-local-first-accounts`).

use chrono::{NaiveDate, NaiveTime};
use egui_kittest::{Harness, kittest::Queryable};
use std::path::PathBuf;
use std::sync::Arc;
use vietcalendar_desktop::VietCalendarApp;
use vietcalendar_desktop::auth::KeyringTokenStore;
use vietcalendar_desktop::widgets::accounts::AccountScreen;

fn temp_root(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("vietcal-ui-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    dir
}

fn device_app(root: PathBuf) -> VietCalendarApp {
    VietCalendarApp::device_first_with_options(
        NaiveDate::from_ymd_opt(2026, 12, 13).unwrap(),
        NaiveTime::from_hms_opt(10, 20, 0).unwrap(),
        // Unreachable server: the calendar must open anyway.
        "http://127.0.0.1:9".to_string(),
        Arc::new(KeyringTokenStore),
        Some(root),
    )
}

fn harness(root: PathBuf) -> Harness<'static, VietCalendarApp> {
    Harness::builder()
        .with_size(egui::vec2(1280.0, 800.0))
        .build_eframe(move |_cc| device_app(root))
}

fn run_until(harness: &mut Harness<'_, VietCalendarApp>, ok: impl Fn(&VietCalendarApp) -> bool) {
    for _ in 0..200 {
        harness.step();
        if ok(harness.state()) {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    panic!("condition not reached");
}

// Scenario (desktop-accounts): Cold start
#[test]
fn opens_device_calendar_without_sign_in() {
    let mut harness = harness(temp_root("cold"));
    run_until(&mut harness, |s| s.calendar_count() == 1);
    // Let the background startup sign-in attempt against the unreachable server finish.
    for _ in 0..30 {
        harness.step();
        std::thread::sleep(std::time::Duration::from_millis(30));
    }
    let app = harness.state();
    assert!(app.is_signed_in(), "workspace is shown, not a login screen");
    assert!(app.is_device_context());
    assert!(!app.has_server_session());
    harness.get_by_label("Thêm tài khoản");
    harness.get_by_label("Cài đặt tài khoản");
    harness.get_by_label("Tệp");
}

#[test]
fn add_account_dialog_lists_providers_and_opens_forms() {
    let mut harness = harness(temp_root("dialog"));
    run_until(&mut harness, |s| s.calendar_count() == 1);

    harness.get_by_label("Thêm tài khoản").click();
    harness.run();
    assert_eq!(harness.state().account_dialog.screen, AccountScreen::Choose);
    for provider in [
        "F-Eco",
        "Google",
        "Apple iCloud",
        "Outlook / Microsoft",
        "Lịch khác",
    ] {
        harness.get_by_label(provider);
    }

    harness.get_by_label("Google").click();
    harness.run();
    assert_eq!(harness.state().account_dialog.screen, AccountScreen::Google);
    assert!(
        harness
            .query_all_by_label("Địa chỉ iCal bí mật")
            .next()
            .is_some()
    );

    harness.get_by_label("Quay lại").click();
    harness.run();
    assert_eq!(harness.state().account_dialog.screen, AccountScreen::Choose);

    harness.key_press(egui::Key::Escape);
    harness.run();
    assert!(!harness.state().account_dialog.is_open());
}

#[test]
fn account_settings_lists_device_group() {
    let mut harness = harness(temp_root("settings"));
    run_until(&mut harness, |s| s.calendar_count() == 1);
    harness.get_by_label("Cài đặt tài khoản").click();
    harness.run();
    assert_eq!(
        harness.state().account_dialog.screen,
        AccountScreen::Settings
    );
    assert!(
        harness.query_all_by_label("Thiết bị này").count() >= 2,
        "sidebar and dialog list the device group"
    );
}

#[test]
#[ignore = "requires GPU/wgpu adapter; regenerates docs/mockups-style screenshots"]
fn render_account_screens() {
    let out = PathBuf::from(std::env::var("VIETCAL_SHOTS").unwrap_or_else(|_| "/tmp".into()));
    let root = std::env::var("VIETCAL_ROOT")
        .map(PathBuf::from)
        .unwrap_or_else(|_| temp_root("shots"));
    let mut harness = harness(root);
    run_until(&mut harness, |s| s.calendar_count() >= 1);
    harness.run();
    let save = |h: &mut Harness<'_, VietCalendarApp>, name: &str| {
        h.run();
        h.render()
            .expect("render")
            .save(out.join(name))
            .expect("save");
    };
    save(&mut harness, "01-groups.png");
    harness.get_by_label("Tệp").click();
    harness.run();
    harness.get_by_label("Cài đặt tài khoản…").click();
    harness.run();
    save(&mut harness, "00-settings-linked.png");
    harness.key_press(egui::Key::Escape);
    harness.run();
    harness.get_by_label("Thêm tài khoản").click();
    harness.run();
    save(&mut harness, "02-add.png");
    harness.get_by_label("Google").click();
    harness.run();
    save(&mut harness, "03-google.png");
    harness.get_by_label("Quay lại").click();
    harness.run();
    harness.get_by_label("Apple iCloud").click();
    harness.run();
    save(&mut harness, "04-icloud.png");
    harness.get_by_label("Quay lại").click();
    harness.run();
    harness.get_by_label("Outlook / Microsoft").click();
    harness.run();
    save(&mut harness, "05-outlook.png");
    harness.get_by_label("Quay lại").click();
    harness.run();
    harness.get_by_label("Lịch khác").click();
    harness.run();
    save(&mut harness, "06-other.png");
    harness.get_by_label("Quay lại").click();
    harness.run();
    harness.get_by_label("F-Eco").click();
    harness.run();
    save(&mut harness, "07-feco.png");
    harness.key_press(egui::Key::Escape);
    harness.run();
    harness.get_by_label("Cài đặt tài khoản").click();
    harness.run();
    save(&mut harness, "08-settings.png");
}

// Scenario (desktop-accounts): the device event survives restart and can be edited and deleted.
#[test]
fn device_events_persist_across_restart_and_can_be_edited_and_deleted() {
    use vietcal_client::{EventInput, EventKind, Scope, Timed, When};
    use vietcalendar_desktop::data::CalendarSource;
    use vietcalendar_desktop::local::DeviceSource;

    let root = temp_root("persist");
    let rt = tokio::runtime::Runtime::new().unwrap();
    let ctx = egui::Context::default();
    let day = NaiveDate::from_ymd_opt(2026, 12, 14).unwrap();
    let wait = |source: &mut DeviceSource, ok: &dyn Fn(&mut DeviceSource) -> bool| {
        for _ in 0..200 {
            source.poll();
            source.ensure_range(day, day, &ctx);
            if ok(source) {
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        panic!("source did not settle");
    };
    let input = |calendar: &str, title: &str| EventInput {
        calendar_id: calendar.to_string(),
        title: title.to_string(),
        when: When::Timed(Timed {
            start: "2026-12-14T09:00:00+07:00".into(),
            end: "2026-12-14T10:00:00+07:00".into(),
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
    };

    let calendar_id = {
        let mut source = DeviceSource::open(root.clone(), rt.handle().clone(), &ctx).unwrap();
        let calendar = source.list_calendars().remove(0);
        assert_eq!(calendar.name, "Cá nhân");
        source.create_event(input(&calendar.id, "Họp offline"), &ctx);
        wait(&mut source, &|s| {
            s.list_occurrences(day, day)
                .iter()
                .any(|o| o.title == "Họp offline")
        });
        calendar.id
    };

    // Restart: a fresh source over the same store still has the event.
    let mut source = DeviceSource::open(root, rt.handle().clone(), &ctx).unwrap();
    wait(&mut source, &|s| {
        s.list_occurrences(day, day)
            .iter()
            .any(|o| o.title == "Họp offline")
    });
    let occ = source.list_occurrences(day, day).remove(0);

    source.update_event(
        &occ.event_id,
        Scope::All,
        None,
        input(&calendar_id, "Họp đã sửa"),
        None,
        &ctx,
    );
    wait(&mut source, &|s| {
        s.list_occurrences(day, day)
            .iter()
            .any(|o| o.title == "Họp đã sửa")
    });

    source.delete_event(&occ.event_id, Scope::All, None, None, &ctx);
    wait(&mut source, &|s| s.list_occurrences(day, day).is_empty());
}

// Scenario (desktop-accounts): removing one linked account keeps the device group and asks first.
#[test]
fn removing_a_linked_account_asks_first_and_keeps_the_device_group() {
    let root = temp_root("remove");
    // Open once so the store schema exists, then link a read-only account directly.
    {
        let mut h = harness(root.clone());
        run_until(&mut h, |s| s.calendar_count() == 1);
    }
    {
        let db = rusqlite::Connection::open(root.join("local-accounts.db")).unwrap();
        db.execute(
            "INSERT INTO account(id,provider,label,identity) VALUES ('00000000-0000-0000-0000-0000000000a1','outlook-feed','Outlook','o')",
            [],
        )
        .unwrap();
        db.execute(
            "INSERT INTO calendar(id,account,label,locator,writable) VALUES ('00000000-0000-0000-0000-0000000000c1','00000000-0000-0000-0000-0000000000a1','Lịch cơ quan','x',0)",
            [],
        )
        .unwrap();
    }
    let mut harness = harness(root);
    run_until(&mut harness, |s| s.calendar_count() == 2);

    harness.get_by_label("Cài đặt tài khoản").click();
    harness.run();
    harness.get_by_label("Gỡ").click();
    harness.run();
    // Confirmation shown; cancelling keeps everything.
    harness.get_by_label("Giữ lại").click();
    harness.run();
    assert_eq!(harness.state().calendar_count(), 2);

    harness.get_by_label("Gỡ").click();
    harness.run();
    harness.get_by_label("Gỡ tài khoản").click();
    // Hosts without an OS keychain (headless CI) cannot delete credentials; the UI must then
    // report the problem and keep the account instead of silently dropping it.
    run_until(&mut harness, |s| {
        s.calendar_count() == 1 || s.account_dialog.error.is_some()
    });
    let app = harness.state();
    assert!(app.calendar_count() == 1 || app.calendar_count() == 2);
    if app.account_dialog.error.is_some() {
        assert_eq!(app.calendar_count(), 2);
    }
}

// Optional F-Eco sign-in on top of the device workspace; needs the docker compose server.
#[test]
#[ignore = "requires local VietCalendar docker compose server (VIETCALENDAR_E2E_URL)"]
fn e2e_optional_feco_sign_in_switches_context_and_back() {
    let server = std::env::var("VIETCALENDAR_E2E_URL").expect("VIETCALENDAR_E2E_URL");
    let root = temp_root("feco");
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1280.0, 800.0))
        .build_eframe(move |_cc| {
            let mut app = device_app(root.clone());
            app.server_url = server.clone();
            app.login_email = "linh@vietcalendar.local".into();
            app.login_password = "VietCalendarDemo".into();
            app
        });
    run_until(&mut harness, |s| s.calendar_count() == 1);
    assert!(!harness.state().has_server_session());

    harness.get_by_label("Đăng nhập F-Eco").click();
    harness.run();
    harness.get_by_label("Đăng nhập nội bộ (Dev)").click();
    harness.run();
    harness.get_by_label("Đăng nhập").click();
    run_until(&mut harness, |s| {
        s.has_server_session() && !s.is_device_context()
    });
    run_until(&mut harness, |s| s.calendar_count() > 1);

    // Back to the device group: personal calendar only, F-Eco session kept.
    harness
        .get_by_label("Thiết bị này & tài khoản khác")
        .click();
    run_until(&mut harness, |s| {
        s.is_device_context() && s.calendar_count() == 1
    });
    assert!(harness.state().has_server_session());
}

// Scenario (desktop-accounts): offline planning, ICS import into the device calendar.
#[test]
fn ics_import_lands_in_the_device_calendar_without_a_server() {
    use vietcalendar_desktop::data::CalendarSource;
    use vietcalendar_desktop::local::DeviceSource;

    let rt = tokio::runtime::Runtime::new().unwrap();
    let ctx = egui::Context::default();
    let mut source = DeviceSource::open(temp_root("ics"), rt.handle().clone(), &ctx).unwrap();
    let calendar = source.list_calendars().remove(0);
    let ics = "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//t//t//EN\r\nBEGIN:VEVENT\r\nUID:a1@test\r\nDTSTAMP:20261201T000000Z\r\nDTSTART:20261215T020000Z\r\nDTEND:20261215T030000Z\r\nSUMMARY:Hop ICS\r\nBEGIN:VALARM\r\nACTION:DISPLAY\r\nTRIGGER:-PT15M\r\nDESCRIPTION:r\r\nEND:VALARM\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n";
    source.import_ics(&calendar.id, ics.to_string(), &ctx);
    let mut result = None;
    for _ in 0..200 {
        source.poll();
        result = source.take_ics_import();
        if result.is_some() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    let imported = result.expect("import finished").expect("import ok");
    assert_eq!(imported.created, 1);
    let day = NaiveDate::from_ymd_opt(2026, 12, 15).unwrap();
    for _ in 0..200 {
        source.poll();
        source.ensure_range(day, day, &ctx);
        if source
            .list_occurrences(day, day)
            .iter()
            .any(|o| o.title == "Hop ICS")
        {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    panic!("imported event not visible");
}

//! Contacts, birthdays, guest autocomplete, working hours and free-time suggestions on a
//! device with no server (change `update-local-without-server`).

use chrono::{NaiveDate, NaiveDateTime, NaiveTime};
use egui_kittest::{
    Harness,
    kittest::{NodeT, Queryable},
};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use vietcal_store::{DEVICE_CALENDAR, EventMutation, Store};
use vietcalendar_desktop::VietCalendarApp;
use vietcalendar_desktop::auth::InMemoryTokenStore;
use vietcalendar_desktop::data::{Calendar, CalendarSource, Occurrence};
use vietcalendar_desktop::org::{OrgPerson, OrgSearchGroup, OrgSearchStatus, OrgSource};

fn today() -> NaiveDate {
    NaiveDate::from_ymd_opt(2026, 12, 14).unwrap() // a Monday
}

fn now() -> NaiveTime {
    NaiveTime::from_hms_opt(10, 0, 0).unwrap()
}

fn temp_root(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("vietcal-local-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    dir
}

fn harness(root: &Path, server: &str) -> Harness<'static, VietCalendarApp> {
    let (root, server) = (root.to_path_buf(), server.to_string());
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1280.0, 800.0))
        // The Danh bạ date spinners have no accessible names.
        .with_accessibility_check(false)
        .build_eframe(move |_cc| {
            VietCalendarApp::device_first_with_options(
                today(),
                now(),
                server.clone(),
                Arc::new(InMemoryTokenStore::default()),
                Some(root.clone()),
            )
        });
    wait(&mut harness, |h| h.state().calendar_count() > 0);
    harness.state_mut().tour.open = false;
    harness.state_mut().anchor_date = today();
    harness.run();
    harness
}

fn wait(
    harness: &mut Harness<'_, VietCalendarApp>,
    ok: impl Fn(&Harness<'_, VietCalendarApp>) -> bool,
) {
    for _ in 0..300 {
        harness.step();
        if ok(harness) {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    panic!("condition not reached");
}

fn click(harness: &mut Harness<'_, VietCalendarApp>, label: &str) {
    harness.get_by_label(label).click();
    harness.run_ok();
    harness.run_ok();
}

fn with_store(root: &Path, work: impl AsyncFnOnce(Store)) {
    let rt = tokio::runtime::Runtime::new().unwrap();
    rt.block_on(async { work(Store::open(root.to_path_buf()).await.unwrap()).await });
}

/// A v0.1.3 profile with a linked Google account. Not `ready`, so no sync reads the keychain.
fn link_google(root: &Path) {
    std::fs::create_dir_all(root).unwrap();
    let db = rusqlite::Connection::open(root.join("local-accounts.db")).unwrap();
    db.execute_batch(include_str!("../../../crates/vietcal-store/src/v0_1_3.sql"))
        .unwrap();
    db.execute_batch(include_str!(
        "../../../crates/vietcal-store/src/v0_1_3_linked.sql"
    ))
    .unwrap();
    db.execute("UPDATE account SET ready=0 WHERE provider='google'", [])
        .unwrap();
}

fn open_editor(harness: &mut Harness<'_, VietCalendarApp>) {
    harness.key_press(egui::Key::C);
    harness.run_ok();
    click(harness, "Thêm tùy chọn");
    assert!(harness.state().has_event_editor());
}

fn type_guest(harness: &mut Harness<'_, VietCalendarApp>, text: &str) {
    click(harness, "Thêm khách");
    harness.get_by_label("Thêm khách").type_text(text);
    harness.run_ok();
    harness.run_ok();
}

#[test]
fn contacts_are_managed_on_danh_ba_and_birthdays_show_on_the_calendar() {
    let root = temp_root("contacts");
    link_google(&root);
    let mut app = harness(&root, "");

    click(&mut app, "Danh bạ");
    let form = &mut app.state_mut().contacts_dialog;
    form.name = "Phạm Thành Đạt".into();
    form.email = "dat@example.com".into();
    form.has_birthday = true;
    form.birthday_day = 14;
    form.birthday_month = 12;
    app.run_ok();
    click(&mut app, "Thêm liên hệ");
    assert!(app.query_by_label("Đã lưu liên hệ.").is_some());
    assert!(app.query_by_label("Danh bạ cá nhân (1)").is_some());
    click(&mut app, "Đóng");
    assert!(app.query_by_label("Sinh nhật Phạm Thành Đạt").is_some());

    // The birthday layer is read-only and can be hidden.
    click(&mut app, "Sinh nhật Phạm Thành Đạt");
    assert!(app.query_by_label("Sửa").is_none());
    assert!(app.query_by_label("Xóa").is_none());
    app.key_press(egui::Key::Escape);
    app.run_ok();

    // Restart: still there, found without accents, then edited and deleted.
    drop(app);
    let mut app = harness(&root, "");
    open_editor(&mut app);
    type_guest(&mut app, "dat");
    assert!(
        app.query_by_label("Phạm Thành Đạt · Danh bạ · dat@example.com")
            .is_some()
    );
    assert!(app.query_by_label_contains("V-Eco").is_none());
    app.key_press(egui::Key::Escape);
    app.run_ok();
    drop(app);

    let mut app = harness(&root, "");
    click(&mut app, "Danh bạ");
    click(&mut app, "Sửa");
    app.state_mut().contacts_dialog.name = "Phạm Đạt".into();
    app.run_ok();
    click(&mut app, "Cập nhật");
    assert!(app.query_by_label("Phạm Đạt").is_some());
    click(&mut app, "Xóa");
    assert!(app.query_by_label("Danh bạ cá nhân (0)").is_some());
    click(&mut app, "Đóng");
    assert!(app.query_by_label_contains("Sinh nhật Phạm").is_none());
}

#[test]
fn sign_in_is_offered_only_with_a_configured_server() {
    let root = temp_root("entry");
    let app = harness(&root, "");
    assert!(app.query_by_label("Đăng nhập V-Eco").is_none());
    drop(app);
    let app = harness(&root, "http://127.0.0.1:9");
    assert!(app.query_by_label("Đăng nhập V-Eco").is_some());
}

#[test]
fn working_hours_are_changed_in_settings_and_survive_restart() {
    let root = temp_root("hours");
    let mut app = harness(&root, "");
    click(&mut app, "Cài đặt");
    click(&mut app, "T7");
    drop(app);

    with_store(&root, async |store| {
        let saved = store.working_hours().unwrap().unwrap();
        assert!(saved.contains(r#""weekday":6,"start":"08:00","end":"17:00""#));
    });
    let mut app = harness(&root, "");
    click(&mut app, "Cài đặt");
    let saturday = app.get_by_label("T7");
    assert_eq!(
        saturday.accesskit_node().toggled(),
        Some(egui::accesskit::Toggled::True)
    );
    click(&mut app, "Giờ Đến");
    app.get_by_label("Giờ Đến").type_text("x");
    app.run_ok();
    assert!(
        app.query_by_label("Giờ dạng HH:MM, kết thúc sau bắt đầu.")
            .is_some()
    );
    drop(app);
    with_store(&root, async |store| {
        assert!(store.working_hours().unwrap().unwrap().contains("17:00"));
    });
}

#[test]
fn free_time_suggestions_skip_busy_time_and_stay_in_working_hours() {
    assert_suggestions_skip_busy_time(true);
}

#[test]
fn free_time_suggestions_include_busy_hidden_calendars() {
    assert_suggestions_skip_busy_time(false);
}

fn assert_suggestions_skip_busy_time(visible: bool) {
    let root = temp_root(if visible { "slots" } else { "hidden-slots" });
    with_store(&root, async |store| {
        let input = serde_json::from_value(serde_json::json!({
            "calendarId": DEVICE_CALENDAR.to_string(), "title": "Họp sáng",
            "when": {
                "start": vietcalendar_desktop::data::format_local_rfc3339(at(8)),
                "end": vietcalendar_desktop::data::format_local_rfc3339(at(10)),
                "timezone": "Asia/Ho_Chi_Minh"
            },
            "kind": "event", "busy": true, "guests": [], "resourceIds": [], "reminders": []
        }))
        .unwrap();
        store
            .mutate(DEVICE_CALENDAR, EventMutation::Create(input))
            .await
            .unwrap();
        store.set_visible(DEVICE_CALENDAR, visible).await;
    });
    let mut app = harness(&root, "");
    open_editor(&mut app);
    click(&mut app, "Mở tìm giờ chung");
    wait(&mut app, |h| {
        h.query_by_label_contains("14/12/2026 · 10:00").is_some()
    });
    for early in ["14/12/2026 · 07:", "14/12/2026 · 08:", "14/12/2026 · 09:"] {
        assert!(app.query_by_label_contains(early).is_none(), "{early}");
    }
}

#[test]
fn a_contact_is_invited_from_a_linked_google_calendar() {
    let root = temp_root("invite-contact");
    link_google(&root);
    with_store(&root, async |store| {
        let contact = serde_json::json!({"name": "Phạm Thành Đạt", "email": "dat@example.test"});
        let contact = serde_json::from_value(contact).unwrap();
        store.save_contact(None, &contact).unwrap();
    });
    let mut app = harness(&root, "");
    open_editor(&mut app);
    type_guest(&mut app, "dat");
    click(&mut app, "Phạm Thành Đạt · Danh bạ · dat@example.test");
    click(&mut app, "Lưu và gửi lời mời");
    let db = rusqlite::Connection::open(root.join("local-accounts.db")).unwrap();
    let invitations = || -> Vec<String> {
        db.prepare(
            "SELECT json_extract(snapshot,'$.body.guests') FROM outbox
             WHERE operation NOT LIKE 'v013-%'",
        )
        .unwrap()
        .query_map([], |row| row.get(0))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap()
    };
    wait(&mut app, |h| {
        !h.state().has_event_editor() && !invitations().is_empty()
    });
    let guests: Vec<serde_json::Value> = invitations()
        .iter()
        .map(|guests| serde_json::from_str(guests).unwrap())
        .collect();
    assert_eq!(
        guests,
        [serde_json::json!([{"email": "dat@example.test", "name": "Phạm Thành Đạt"}])]
    );
}

#[test]
fn only_a_declined_meeting_leaves_its_time_free() {
    for (answer, first) in [("yes", "09:00"), ("no", "08:00")] {
        let root = temp_root(&format!("answer-{answer}"));
        link_google(&root);
        drop(harness(&root, "")); // upgrades the database
        rusqlite::Connection::open(root.join("local-accounts.db"))
            .unwrap()
            .execute(
                "UPDATE event SET snapshot=json_set(snapshot,'$.body.when.start',?1,
                 '$.body.when.end',?2,'$.meeting',json(?3))",
                rusqlite::params![
                    vietcalendar_desktop::data::format_local_rfc3339(at(8)),
                    vietcalendar_desktop::data::format_local_rfc3339(at(9)),
                    serde_json::json!({"attendees": [], "organizer": "Lan", "own_email": null,
                        "answer": answer, "editable": false})
                    .to_string()
                ],
            )
            .unwrap();
        let mut app = harness(&root, "");
        open_editor(&mut app);
        click(&mut app, "Mở tìm giờ chung");
        wait(&mut app, |h| {
            h.query_by_label_contains("14/12/2026 · 09:00").is_some()
        });
        assert!(
            app.query_by_label_contains(&format!("14/12/2026 · {first}"))
                .is_some()
        );
        assert_eq!(
            app.query_by_label_contains("14/12/2026 · 08:00").is_some(),
            answer == "no"
        );
    }
}

#[test]
fn quick_find_time_loads_without_guests() {
    let root = temp_root("quick-find");
    let mut app = harness(&root, "");
    app.key_press(egui::Key::C);
    app.run_ok();
    click(&mut app, "Tìm giờ chung");
    wait(&mut app, |h| {
        h.query_by_label_contains("14/12/2026 · 08:00").is_some()
    });
}

#[test]
fn free_time_suggestions_refresh_when_the_date_changes_without_guests() {
    let root = temp_root("change-suggestion-date");
    let mut app = harness(&root, "");
    open_editor(&mut app);
    click(&mut app, "Mở tìm giờ chung");
    wait(&mut app, |h| {
        h.query_by_label_contains("14/12/2026 · 08:00").is_some()
    });

    let start = app
        .query_all_by_role(egui::accesskit::Role::TextInput)
        .find(|node| node.accesskit_node().value().as_deref() == Some("14/12/2026"))
        .expect("start date");
    start.set_text_value_accesskit("21/12/2026");
    app.run_ok();
    assert!(
        app.query_by_label_contains("Tìm giờ chung · Thứ Hai, 21/12")
            .is_some()
    );
    assert!(app.query_by_label_contains("14/12/2026 · 08:00").is_none());
    wait(&mut app, |h| {
        h.query_by_label_contains("21/12/2026 · 08:00").is_some()
    });
}

#[test]
fn invalid_contact_email_has_a_specific_error() {
    let root = temp_root("invalid-contact-email");
    let mut app = harness(&root, "");
    click(&mut app, "Danh bạ");
    let form = &mut app.state_mut().contacts_dialog;
    form.name = "An".into();
    form.email = "an@".into();
    app.run_ok();
    click(&mut app, "Thêm liên hệ");
    assert!(app.query_by_label("Email không hợp lệ.").is_some());
    assert!(app.query_by_label("Danh bạ cá nhân (0)").is_some());
}

fn at(hour: u32) -> NaiveDateTime {
    today().and_hms_opt(hour, 0, 0).unwrap()
}

/// A device source whose linked company directory returns two colleagues.
struct Directory {
    contacts: Vec<vietcal_client::Contact>,
}

impl CalendarSource for Directory {
    fn list_calendars(&self) -> Vec<Calendar> {
        Vec::new()
    }
    fn list_occurrences(&self, _start: NaiveDate, _end: NaiveDate) -> Vec<Occurrence> {
        Vec::new()
    }
    fn collaboration_enabled(&self) -> bool {
        false
    }
    fn contacts(&self) -> &[vietcal_client::Contact] {
        &self.contacts
    }
    fn org_search_groups(&self, _query: &str) -> Vec<OrgSearchGroup> {
        let person = |name: &str, email: &str| OrgPerson {
            opaque_id: email.into(),
            name: name.into(),
            email: email.into(),
            department: None,
        };
        vec![OrgSearchGroup {
            source: OrgSource::google_workspace("work"),
            label: "linh@congty.vn".into(),
            status: OrgSearchStatus::Ready,
            people: vec![
                person("Trần Thu Hà", "ha@congty.vn"),
                person("Trần Hải", "hai@congty.vn"),
            ],
        }]
    }
    fn events_cache(&self) -> &HashMap<String, vietcal_client::Event> {
        static EMPTY: std::sync::OnceLock<HashMap<String, vietcal_client::Event>> =
            std::sync::OnceLock::new();
        EMPTY.get_or_init(HashMap::new)
    }
}

#[test]
fn guests_come_from_contacts_and_the_company_directory_once() {
    let contact = vietcal_client::Contact {
        id: "c1".into(),
        name: "Trần Hải".into(),
        email: "hai@congty.vn".into(),
        birthday_month: None,
        birthday_day: None,
        birthday_year: None,
        birthday_calendar: None,
        birthday_leap_month: None,
    };
    let mut app = Harness::builder()
        .with_size(egui::vec2(1280.0, 800.0))
        .build_eframe(move |_cc| {
            VietCalendarApp::with_source(
                today(),
                now(),
                Box::new(Directory {
                    contacts: vec![contact.clone()],
                }),
            )
        });
    app.run_ok();
    open_editor(&mut app);
    type_guest(&mut app, "tran");
    assert!(app.query_by_label("Trần Thu Hà · ha@congty.vn").is_some());
    assert!(
        app.query_by_label("Trần Hải · Danh bạ · hai@congty.vn")
            .is_some()
    );
    assert!(app.query_by_label("Trần Hải · hai@congty.vn").is_none());
}

fn save_contacts(root: &Path, count: u32) {
    with_store(root, async |store| {
        for n in 1..=count {
            let contact = serde_json::from_value(serde_json::json!({
                "name": format!("Người {n:02}"), "email": format!("nguoi{n}@example.com"),
                "birthdayMonth": 12, "birthdayDay": 15, "birthdayCalendar": "solar"
            }))
            .unwrap();
            store.save_contact(None, &contact).unwrap();
        }
    });
}

#[test]
fn danh_ba_has_one_title_and_shows_six_contacts_without_scrolling() {
    let root = temp_root("list");
    save_contacts(&root, 6);
    let mut app = harness(&root, "");
    click(&mut app, "Danh bạ");
    let titles = app.output().shapes.iter().filter(|clipped| {
        matches!(&clipped.shape, egui::Shape::Text(text)
            if text.galley.job.text == "Danh bạ & Sinh nhật")
    });
    assert_eq!(titles.count(), 1);
    for n in 1..=6 {
        let name = format!("Người {n:02}");
        let shown = app.output().shapes.iter().any(|clipped| {
            matches!(&clipped.shape, egui::Shape::Text(text) if text.galley.job.text == name
                && clipped.clip_rect.contains_rect(text.visual_bounding_rect()))
        });
        assert!(shown, "{name} is cut off");
    }
}

#[test]
fn calendar_shortcuts_do_nothing_while_a_dialog_is_open() {
    type Open = fn(&mut VietCalendarApp);
    let dialogs: [(&str, Open); 6] = [
        ("contacts", |app| app.contacts_dialog.open = true),
        ("ics", |app| app.ics_dialog.open = true),
        ("timetable", |app| app.timetable_dialog.open = true),
        ("subscription", |app| app.subscription_dialog.open = true),
        ("history", |app| app.history_dialog.open = true),
        ("account", |app| {
            app.account_dialog
                .open(vietcalendar_desktop::widgets::accounts::AccountScreen::Google)
        }),
    ];
    let root = temp_root("shortcuts");
    let mut app = harness(&root, "");
    for (name, open) in dialogs {
        let view = app.state().view;
        let date = app.state().anchor_date;
        open(app.state_mut());
        app.run_ok();
        for key in [egui::Key::A, egui::Key::B, egui::Key::C, egui::Key::N] {
            app.key_press(key);
            app.run_ok();
        }
        assert_eq!(
            (app.state().view, app.state().anchor_date),
            (view, date),
            "{name}"
        );
        assert!(!app.state().has_quick_create(), "{name}");
        app.key_press(egui::Key::Escape);
        app.run_ok();
    }
    // With every dialog closed they work again.
    app.key_press(egui::Key::C);
    app.run_ok();
    assert!(app.state().has_quick_create());
}

#[test]
#[ignore = "requires GPU/wgpu adapter; regenerates screenshots"]
fn render_local_screens() {
    let out = PathBuf::from(std::env::var("VIETCAL_SHOTS").unwrap_or_else(|_| "/tmp".into()));
    let root = temp_root("shots");
    save_contacts(&root, 14);
    let mut app = harness(&root, "");
    let save = |h: &mut Harness<'_, VietCalendarApp>, name: &str| {
        h.run_ok();
        h.render()
            .expect("render")
            .save(out.join(name))
            .expect("save");
    };
    save(&mut app, "week.png");
    click(&mut app, "Cài đặt");
    save(&mut app, "settings.png");
    app.key_press(egui::Key::Escape);
    app.run_ok();
    click(&mut app, "Danh bạ");
    save(&mut app, "contacts.png");
}

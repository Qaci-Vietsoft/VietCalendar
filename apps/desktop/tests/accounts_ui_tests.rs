//! Device-first workspace, account groups, add-calendar flow, event calendar picker and the
//! unsynced mark (change `add-local-first-accounts`).

use chrono::{Datelike, NaiveDate, NaiveTime};
use egui_kittest::{
    Harness,
    kittest::{NodeT, Queryable},
};
use std::path::PathBuf;
use std::str::FromStr;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use vietcal_store::{AccountId, SyncState};
use vietcalendar_desktop::VietCalendarApp;
use vietcalendar_desktop::auth::KeyringTokenStore;
use vietcalendar_desktop::data::{
    Calendar, CalendarGroup, CalendarSource, EffectiveRole, Occurrence,
};
use vietcalendar_desktop::local::{AccountGroup, GroupCalendar, ProviderKind};
use vietcalendar_desktop::widgets::accounts::AccountScreen;

fn temp_root(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("vietcal-ui-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    dir
}

fn today() -> NaiveDate {
    NaiveDate::from_ymd_opt(2026, 12, 13).unwrap()
}

fn device_app(root: PathBuf) -> VietCalendarApp {
    VietCalendarApp::device_first_with_options(
        today(),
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

// --- a fake source with a Google account of several calendars ---

#[derive(Clone, Default)]
struct Counters {
    retries: Arc<AtomicUsize>,
}

struct FakeSource {
    calendars: Vec<Calendar>,
    groups: Vec<AccountGroup>,
    failing: bool,
    counters: Counters,
}

fn cal(id: &str, name: &str, color: &str, writable: bool) -> Calendar {
    Calendar {
        id: id.into(),
        name: name.into(),
        color: color.into(),
        group: CalendarGroup::Mine,
        visible: true,
        effective_role: if writable {
            EffectiveRole::Edit
        } else {
            EffectiveRole::Details
        },
        owner_id: "owner".into(),
        resource_id: None,
    }
}

fn group(
    key: &str,
    label: &str,
    kind: ProviderKind,
    cals: &[(&str, bool)],
    unsynced: u32,
) -> AccountGroup {
    AccountGroup {
        key: key.into(),
        account: Some(AccountId::from_str(&format!("00000000-0000-0000-0000-{key:0>12}")).unwrap()),
        label: label.into(),
        kind,
        state: if unsynced > 0 {
            SyncState::Offline
        } else {
            SyncState::Idle
        },
        last_success: None,
        unsynced,
        calendars: cals
            .iter()
            .map(|(id, writable)| GroupCalendar {
                id: (*id).into(),
                name: (*id).into(),
                writable: *writable,
                selected: true,
            })
            .collect(),
    }
}

impl FakeSource {
    fn new(failing: bool, counters: Counters) -> Self {
        let mut calendars = vec![
            cal("Cá nhân", "Cá nhân", "#0f6e5c", true),
            cal("Linh Nguyễn", "Linh Nguyễn", "#4b55b8", true),
            cal("Gia đình", "Gia đình", "#a8501f", true),
            cal("Công việc", "Công việc", "#1d6a96", true),
            cal("Ngày lễ", "Ngày lễ", "#8e3f8c", false),
            cal("Lịch cơ quan", "Lịch cơ quan", "#c2410c", true),
        ];
        calendars[0].owner_id = "device".into();
        let mut device = group(
            "1",
            "Thiết bị này",
            ProviderKind::Device,
            &[("Cá nhân", true)],
            0,
        );
        device.state = SyncState::Local;
        Self {
            calendars,
            groups: vec![
                device,
                group(
                    "2",
                    "linh@gmail.com",
                    ProviderKind::Google,
                    &[
                        ("Linh Nguyễn", true),
                        ("Gia đình", true),
                        ("Công việc", true),
                        ("Ngày lễ", false),
                    ],
                    if failing { 2 } else { 0 },
                ),
                group(
                    "3",
                    "linh@congty.vn",
                    ProviderKind::Microsoft,
                    &[("Lịch cơ quan", true)],
                    0,
                ),
            ],
            failing,
            counters,
        }
    }
}

impl CalendarSource for FakeSource {
    fn list_calendars(&self) -> Vec<Calendar> {
        self.calendars.clone()
    }
    fn account_groups(&self) -> Vec<AccountGroup> {
        self.groups.clone()
    }
    fn list_occurrences(&self, _s: NaiveDate, _e: NaiveDate) -> Vec<Occurrence> {
        Vec::new()
    }
    fn sync_failure(&self) -> Option<String> {
        self.failing
            .then(|| "Chưa đồng bộ lên linh@gmail.com. Thay đổi được giữ trên máy.".to_string())
    }
    fn retry_sync(&mut self) {
        self.counters.retries.fetch_add(1, Ordering::SeqCst);
    }
    fn unsynced_count(&self, calendar_id: &str) -> usize {
        self.groups
            .iter()
            .find(|g| g.calendars.iter().any(|c| c.id == calendar_id))
            .map_or(0, |g| g.unsynced as usize)
    }
}

fn fake_harness(failing: bool, counters: Counters) -> Harness<'static, VietCalendarApp> {
    harness_with_source(FakeSource::new(failing, counters))
}

fn harness_with_source(source: FakeSource) -> Harness<'static, VietCalendarApp> {
    Harness::builder()
        .with_size(egui::vec2(1280.0, 800.0))
        .build_eframe(move |_cc| {
            VietCalendarApp::with_source(
                today(),
                NaiveTime::from_hms_opt(10, 20, 0).unwrap(),
                Box::new(source),
            )
        })
}

const LONG_ACCOUNT: &str = "calendar.operations.and.scheduling@extended-demo-workspace.example";
const LONG_CALENDAR: &str = "United States holidays and international office closures";
const LONG_PERSON: &str = "Nguyễn Thị Minh Anh – Nhóm Điều phối Lịch và Sự kiện";

fn long_names_harness() -> Harness<'static, VietCalendarApp> {
    let mut source = FakeSource::new(false, Counters::default());
    source.groups[1].unsynced = 2;
    source.groups[1].state = SyncState::Offline;
    source.groups[1].label = LONG_ACCOUNT.into();
    source.groups[2].label = "team@demo-workspace.example".into();
    source.groups[1].calendars[3].name = LONG_CALENDAR.into();
    source.calendars[4].name = LONG_CALENDAR.into();

    let mut harness = harness_with_source(source);
    harness.set_size(egui::vec2(1280.0, 960.0));
    harness
        .state_mut()
        .followed_people
        .push(vietcalendar_desktop::people::FollowedPerson {
            id: "demo-colleague".into(),
            name: LONG_PERSON.into(),
            email: "colleague@demo-workspace.example".into(),
            department_id: None,
            color_index: 2,
            shown: true,
        });
    harness.run();
    harness
}

fn assert_text_is_elided(
    harness: &Harness<'_, VietCalendarApp>,
    full_text: &str,
    bounds: std::ops::RangeInclusive<f32>,
) {
    let text = harness
        .output()
        .shapes
        .iter()
        .find_map(|shape| {
            if let egui::Shape::Text(text) = &shape.shape
                && text.galley.text() == full_text
                && text.galley.elided
                && text.pos.x >= *bounds.start()
            {
                Some(text)
            } else {
                None
            }
        })
        .unwrap_or_else(|| panic!("missing elided text: {full_text}"));
    assert_eq!(text.galley.rows.len(), 1);
    assert_eq!(
        text.galley.rows[0].glyphs.last().map(|glyph| glyph.chr),
        Some('…')
    );
    assert!(text.visual_bounding_rect().right() <= *bounds.end());
}

#[test]
fn long_account_and_calendar_names_fit_next_to_sidebar_and_picker_controls() {
    let mut harness = long_names_harness();
    let account = format!("{LONG_ACCOUNT} · chưa đồng bộ");
    let account_rect = harness.get_by_label(&account).rect();
    let calendar = harness.get_by_role_and_label(egui::Role::CheckBox, LONG_CALENDAR);
    let calendar_menu = harness
        .get_by_label(&format!("Tùy chọn lịch {LONG_CALENDAR}"))
        .rect();
    let person_rect = harness
        .get_by_role_and_label(egui::Role::CheckBox, LONG_PERSON)
        .rect();
    assert_text_is_elided(&harness, LONG_ACCOUNT, 0.0..=account_rect.right() - 38.0);
    assert_text_is_elided(&harness, LONG_CALENDAR, 0.0..=calendar_menu.left() - 14.0);
    assert_text_is_elided(&harness, LONG_PERSON, 0.0..=person_rect.right() - 25.0);

    calendar.hover();
    harness.run_steps(40);
    harness.get_by_role_and_label(egui::Role::Label, LONG_CALENDAR);
    harness.get_by_label(&account).hover();
    harness.run_steps(40);
    harness.get_by_role_and_label(egui::Role::Label, &account);

    harness.key_press(egui::Key::C);
    harness.run();
    harness.get_by_label("Thêm tùy chọn").click();
    harness.run();
    let picker = harness.get_by_role_and_label(egui::Role::ComboBox, "Lịch");
    let picker_rect = picker.rect();
    picker.click();
    harness.run();
    let read_only = format!("{LONG_CALENDAR} · chỉ đọc");
    assert_text_is_elided(
        &harness,
        LONG_ACCOUNT,
        picker_rect.left()..=picker_rect.right(),
    );
    assert_text_is_elided(
        &harness,
        &read_only,
        picker_rect.left()..=picker_rect.right() - 12.0,
    );
    assert!(
        harness
            .get_by_label(&read_only)
            .accesskit_node()
            .is_disabled()
    );
}

// Scenario (desktop-accounts): Cold start
#[test]
fn opens_device_calendar_without_sign_in() {
    let mut harness = harness(temp_root("cold"));
    run_until(&mut harness, |s| s.calendar_count() == 1);
    for _ in 0..30 {
        harness.step();
        std::thread::sleep(std::time::Duration::from_millis(30));
    }
    let app = harness.state();
    assert!(app.is_signed_in(), "workspace is shown, not a login screen");
    assert!(!app.has_server_session());
    harness.get_by_label("Cá nhân");
    // F-Eco is one small entry, explained in a line.
    harness.get_by_label("Đăng nhập V-Eco");
    harness.get_by_label("+ Thêm lịch");
}

// Scenario (desktop-accounts): Many calendars in one account / Filter the grid
#[test]
fn sidebar_groups_by_account_and_filters_with_checkboxes() {
    let mut harness = fake_harness(false, Counters::default());
    harness.run();
    for name in [
        "linh@gmail.com",
        "linh@congty.vn",
        "Linh Nguyễn",
        "Gia đình",
        "Công việc",
        "Lịch cơ quan",
    ] {
        harness.get_by_label(name);
    }
    assert_eq!(harness.state().calendar_visible("Gia đình"), Some(true));
    harness.get_by_label("Gia đình").click();
    harness.run();
    assert_eq!(harness.state().calendar_visible("Gia đình"), Some(false));
    assert_eq!(harness.state().calendar_visible("Công việc"), Some(true));

    // Collapsing the Google account hides its rows but keeps the choices.
    harness.get_by_label("linh@gmail.com").click();
    harness.run();
    assert!(harness.query_by_label("Công việc").is_none());
    assert_eq!(harness.state().calendar_visible("Gia đình"), Some(false));
    harness.get_by_label("linh@gmail.com").click();
    harness.run();
    harness.get_by_label("Công việc");
}

// Scenario (desktop-accounts): Add a calendar
#[test]
fn plus_button_opens_the_chooser_with_four_providers() {
    let mut harness = fake_harness(false, Counters::default());
    harness.run();
    harness.get_by_label("+ Thêm lịch").click();
    harness.run();
    assert_eq!(harness.state().account_dialog.screen, AccountScreen::Choose);
    for provider in ["Google", "Microsoft (Outlook)", "Apple (iCloud)", "Khác"] {
        harness.get_by_label(provider);
    }
    harness.get_by_label("Google").click();
    harness.run();
    assert_eq!(harness.state().account_dialog.screen, AccountScreen::Google);
    harness.get_by_label("Đăng nhập bằng Google");
}

// Scenario (desktop-accounts): Choose the event calendar
#[test]
fn event_calendar_picker_is_grouped_and_read_only_is_disabled() {
    let mut harness = fake_harness(false, Counters::default());
    harness.run();
    harness.key_press(egui::Key::C);
    harness.run();
    harness.get_by_label("Chọn lịch").click();
    harness.run();
    // Account headings inside the dropdown and a locked, disabled read-only calendar.
    assert!(harness.query_all_by_label("linh@gmail.com").count() >= 2);
    let locked = harness.get_by_label("Ngày lễ · chỉ đọc");
    assert!(locked.accesskit_node().is_disabled());
    assert!(
        harness
            .query_all_by_label("Công việc")
            .any(|n| !n.accesskit_node().is_disabled()),
        "a writable calendar can be chosen"
    );
}

// Scenario (desktop-accounts): Offline edit keeps the change and offers a retry
#[test]
fn unsynced_changes_show_a_retry_that_reaches_the_source() {
    let counters = Counters::default();
    let mut harness = fake_harness(true, counters.clone());
    harness.run();
    harness.get_by_label("Chưa đồng bộ");
    harness.get_by_label("Thử lại ngay").click();
    harness.run();
    assert!(counters.retries.load(Ordering::SeqCst) >= 1);
}

// Scenario (desktop-accounts): Account menu (sync now, choose calendars, remove)
#[test]
fn account_menu_checklist_and_remove_confirmation() {
    let mut harness = fake_harness(false, Counters::default());
    harness.run();
    harness.state_mut().account_dialog.menu = Some((
        vietcalendar_desktop::widgets::accounts::MenuTarget::Account("2".into()),
        egui::pos2(200.0, 200.0),
    ));
    harness.run();
    harness.get_by_label("Đồng bộ lại");
    harness.get_by_label("Gỡ tài khoản");
    harness.get_by_label("Chọn lịch…").click();
    harness.run();
    assert!(matches!(
        harness.state().account_dialog.screen,
        AccountScreen::Checklist(_)
    ));
    harness.get_by_label("Ngày lễ · chỉ đọc");
    harness.get_by_label("Xong").click();
    harness.run();
    assert!(!harness.state().account_dialog.is_open());
}

// Scenario (desktop-accounts): the device event survives restart and can be edited and deleted.
#[test]
fn device_events_persist_across_restart_and_can_be_edited_and_deleted() {
    use vietcal_client::{EventInput, EventKind, Scope, Timed, When};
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

// Scenario (desktop-accounts): offline planning, ICS import into the device calendar.
#[test]
fn ics_import_lands_in_the_device_calendar_without_a_server() {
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

// Scenario (desktop-accounts): removing one account keeps the device calendar.
#[test]
fn removing_an_account_keeps_the_device_group() {
    use vietcalendar_desktop::local::DeviceSource;

    let root = temp_root("remove");
    let rt = tokio::runtime::Runtime::new().unwrap();
    let ctx = egui::Context::default();
    drop(DeviceSource::open(root.clone(), rt.handle().clone(), &ctx).unwrap());
    {
        let db = rusqlite::Connection::open(root.join("local-accounts.db")).unwrap();
        db.execute(
            "INSERT INTO account(id,provider,label,identity) VALUES ('00000000-0000-0000-0000-0000000000a1','feed','Lịch thi','o')",
            [],
        )
        .unwrap();
        db.execute(
            "INSERT INTO calendar(id,account,label,locator,writable) VALUES ('00000000-0000-0000-0000-0000000000c1','00000000-0000-0000-0000-0000000000a1','Lịch thi học kỳ','x',0)",
            [],
        )
        .unwrap();
    }
    let mut source = DeviceSource::open(root, rt.handle().clone(), &ctx).unwrap();
    let groups = source.account_groups();
    assert_eq!(groups.len(), 2);
    let linked = groups.iter().find(|g| !g.is_device()).unwrap();
    assert!(!linked.calendars[0].writable, "read-only link is locked");
    source.remove_account(linked.account.unwrap());
    for _ in 0..200 {
        source.poll();
        if source.account_groups().len() == 1 {
            assert!(source.account_groups()[0].is_device());
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    panic!("account not removed");
}

// Optional F-Eco sign-in layered on the device workspace; needs the docker compose server.
#[test]
#[ignore = "requires local VietCalendar docker compose server (VIETCALENDAR_E2E_URL)"]
fn e2e_optional_feco_sign_in_adds_its_calendars_to_the_list() {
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

    harness.get_by_label("Đăng nhập V-Eco").click();
    harness.run();
    harness
        .get_by_label("Nâng cao · Máy chủ và mật khẩu")
        .click();
    harness.run();
    harness.get_by_label("Đăng nhập").click();
    run_until(&mut harness, |s| {
        s.has_server_session() && s.calendar_count() > 1
    });
    // The device calendar is still there next to the F-Eco calendars.
    assert_eq!(harness.state().calendar_visible("Cá nhân"), Some(true));
}

#[test]
fn grouped_sidebar_shows_mini_calendar_and_navigates() {
    let mut harness = fake_harness(true, Counters::default());
    harness.state_mut().view = vietcalendar_desktop::views::CalendarView::Month;
    harness.run();

    // Mini calendar controls and day buttons are present in the grouped sidebar
    assert!(harness.query_by_label("Tháng trước").is_some());
    assert!(harness.query_by_label("Tháng sau").is_some());
    assert!(harness.query_by_label("Lịch của tôi").is_some());

    // Clicking a date navigates anchor_date while preserving Month view
    let target_label = format!(
        "Ngày 15/{:02}/{}",
        harness.state().mini_month_date.month(),
        harness.state().mini_month_date.year()
    );
    harness.get_by_label(&target_label).click();
    harness.run();
    assert_eq!(harness.state().anchor_date.day(), 15);
    assert_eq!(
        harness.state().view,
        vietcalendar_desktop::views::CalendarView::Month
    );
}

#[test]
#[ignore = "requires GPU/wgpu adapter; regenerates screenshots"]
fn render_screens() {
    let out = PathBuf::from(std::env::var("VIETCAL_SHOTS").unwrap_or_else(|_| "/tmp".into()));
    let mut harness = fake_harness(true, Counters::default());
    harness.run();
    let save = |h: &mut Harness<'_, VietCalendarApp>, name: &str| {
        h.run();
        h.render()
            .expect("render")
            .save(out.join(name))
            .expect("save");
    };
    save(&mut harness, "main.png");
    harness.get_by_label("+ Thêm lịch").click();
    save(&mut harness, "chooser.png");
    harness.key_press(egui::Key::Escape);
    harness.run();
    harness.state_mut().account_dialog.menu = Some((
        vietcalendar_desktop::widgets::accounts::MenuTarget::Account("2".into()),
        egui::pos2(200.0, 330.0),
    ));
    save(&mut harness, "account-menu.png");
    harness.key_press(egui::Key::Escape);
    harness.run();
    harness.key_press(egui::Key::C);
    harness.run();
    harness.get_by_label("Chọn lịch").click();
    save(&mut harness, "event-picker.png");

    let mut long_names = long_names_harness();
    save(&mut long_names, "long-sidebar.png");
    long_names
        .get_by_role_and_label(egui::Role::CheckBox, LONG_CALENDAR)
        .hover();
    long_names.run_steps(40);
    save(&mut long_names, "long-sidebar-tooltip.png");
    long_names.key_press(egui::Key::C);
    long_names.run();
    long_names.get_by_label("Thêm tùy chọn").click();
    long_names.run();
    long_names
        .get_by_role_and_label(egui::Role::ComboBox, "Lịch")
        .click();
    save(&mut long_names, "long-event-picker.png");
}

//! UI tests for unified people search, busy-only overlays, "Họp với…",
//! "Tìm giờ chung", hidden server room booking, and "Chia sẻ lịch…" ACL editor
//! (change `add-org-calendars-for-linked-accounts`).

use chrono::{NaiveDate, NaiveDateTime, NaiveTime};
use egui_kittest::{Harness, kittest::Queryable};
use std::collections::HashMap;
use std::path::PathBuf;
use std::str::FromStr;
use std::sync::{Arc, Mutex};
use vietcal_client::{
    AvailabilityInput, Busy, Grant, GrantRole, Group, OrgRole, PrincipalType, Range, Resource,
    ResourceKind, User,
};
use vietcal_store::{AccountId, SyncState};
use vietcalendar_desktop::VietCalendarApp;
use vietcalendar_desktop::data::{
    AttendeeAnswer, Calendar, CalendarGroup, CalendarSource, EffectiveRole, EventKind, Occurrence,
    When,
};
use vietcalendar_desktop::local::{AccountGroup, GroupCalendar, ProviderKind};
use vietcalendar_desktop::org::{
    OrgPerson, OrgProvider, OrgSearchGroup, OrgSearchStatus, OrgSource, SubjectAvailability,
};
use vietcalendar_desktop::people::{FollowedPerson, PersonAccess, PersonOverlay, matches_vi};
use vietcalendar_desktop::views::CalendarView;
use vietcalendar_desktop::widgets::accounts::AccountScreen;

fn demo_day() -> NaiveDate {
    NaiveDate::from_ymd_opt(2026, 12, 15).unwrap()
}

fn demo_tuesday_time(h: u32, m: u32) -> NaiveDateTime {
    demo_day().and_hms_opt(h, m, 0).unwrap()
}

struct OrgDemoSource {
    calendars: Vec<Calendar>,
    account_groups: Vec<AccountGroup>,
    occurrences: Vec<Occurrence>,
    people: Vec<User>,
    groups: Vec<Group>,
    resources: Vec<Resource>,
    overlays: Vec<PersonOverlay>,
    search_groups_override: Option<Vec<OrgSearchGroup>>,
    free_busy_out: Option<HashMap<String, SubjectAvailability>>,
    grants: Arc<Mutex<HashMap<String, Vec<Grant>>>>,
    grants_feedback: Option<Result<String, String>>,
    availability: HashMap<String, Result<Vec<Busy>, String>>,
    suggestions: Option<Result<Vec<Range>, String>>,
}

impl OrgDemoSource {
    fn new(grants: Arc<Mutex<HashMap<String, Vec<Grant>>>>) -> Self {
        let calendars = vec![
            Calendar {
                id: "cal-device".into(),
                name: "Cá nhân".into(),
                color: "#0f6e5c".into(),
                group: CalendarGroup::Mine,
                visible: true,
                effective_role: EffectiveRole::Edit,
                owner_id: "device".into(),
                resource_id: None,
            },
            Calendar {
                id: "cal-work".into(),
                name: "Lịch cơ quan".into(),
                color: "#4b55b8".into(),
                group: CalendarGroup::Mine,
                visible: true,
                effective_role: EffectiveRole::Manage,
                owner_id: "owner-1".into(),
                resource_id: None,
            },
            Calendar {
                id: "cal-gmail".into(),
                name: "Gia đình".into(),
                color: "#a8501f".into(),
                group: CalendarGroup::Mine,
                visible: true,
                effective_role: EffectiveRole::Edit,
                owner_id: "google-1".into(),
                resource_id: None,
            },
        ];

        let account_groups = vec![
            AccountGroup {
                key: "device".into(),
                account: Some(AccountId::from_str("00000000-0000-0000-0000-000000000001").unwrap()),
                label: "Thiết bị này".into(),
                kind: ProviderKind::Device,
                state: SyncState::Local,
                last_success: None,
                unsynced: 0,
                calendars: vec![GroupCalendar {
                    id: "cal-device".into(),
                    name: "Cá nhân".into(),
                    writable: true,
                    selected: true,
                }],
            },
            AccountGroup {
                key: "google-personal".into(),
                account: Some(AccountId::from_str("00000000-0000-0000-0000-000000000002").unwrap()),
                label: "linh@gmail.com".into(),
                kind: ProviderKind::Google,
                state: SyncState::Idle,
                last_success: None,
                unsynced: 0,
                calendars: vec![GroupCalendar {
                    id: "cal-gmail".into(),
                    name: "Gia đình".into(),
                    writable: true,
                    selected: true,
                }],
            },
            AccountGroup {
                key: "feco".into(),
                account: None,
                label: "VietCalendar Demo".into(),
                kind: ProviderKind::FEco,
                state: SyncState::Idle,
                last_success: None,
                unsynced: 0,
                calendars: vec![GroupCalendar {
                    id: "cal-work".into(),
                    name: "Lịch cơ quan".into(),
                    writable: true,
                    selected: true,
                }],
            },
        ];

        let occurrences = vec![
            Occurrence {
                event_id: "ev-1".into(),
                instance_key: "ev-1".into(),
                calendar_id: "cal-work".into(),
                title: "Báo cáo tuần".into(),
                when: When::Timed {
                    start: demo_tuesday_time(8, 0),
                    end: demo_tuesday_time(8, 45),
                },
                kind: EventKind::Event,
                busy: true,
                location: None,
                is_invited: false,
                answer: AttendeeAnswer::Yes,
            },
            Occurrence {
                event_id: "ev-2".into(),
                instance_key: "ev-2".into(),
                calendar_id: "cal-device".into(),
                title: "Đón con".into(),
                when: When::Timed {
                    start: NaiveDate::from_ymd_opt(2026, 12, 18)
                        .unwrap()
                        .and_hms_opt(17, 0, 0)
                        .unwrap(),
                    end: NaiveDate::from_ymd_opt(2026, 12, 18)
                        .unwrap()
                        .and_hms_opt(17, 30, 0)
                        .unwrap(),
                },
                kind: EventKind::Event,
                busy: true,
                location: None,
                is_invited: false,
                answer: AttendeeAnswer::Yes,
            },
        ];

        let people = vec![
            User {
                id: "u-minh".into(),
                email: "minh@vietcalendar.example".into(),
                name: "Minh Trần".into(),
                org_role: OrgRole::Member,
                department_id: None,
            },
            User {
                id: "u-an".into(),
                email: "an@vietcalendar.example".into(),
                name: "An Lê".into(),
                org_role: OrgRole::Member,
                department_id: None,
            },
            User {
                id: "u-hoa".into(),
                email: "hoa@vietcalendar.example".into(),
                name: "Hoa Nguyễn".into(),
                org_role: OrgRole::Member,
                department_id: None,
            },
        ];

        let groups = vec![Group {
            id: "grp-all".into(),
            name: "Mọi người trong tổ chức".into(),
            member_ids: vec!["u-minh".into(), "u-an".into(), "u-hoa".into()],
        }];

        let resources = vec![Resource {
            id: "room-sen".into(),
            calendar_id: "cal-room-sen".into(),
            kind: ResourceKind::Room,
            name: "Sen".into(),
            floor: "Tầng 3".into(),
            capacity: 8,
            equipment: vec!["TV".into(), "Bảng trắng".into()],
        }];

        Self {
            calendars,
            account_groups,
            occurrences,
            people,
            groups,
            resources,
            overlays: Vec::new(),
            search_groups_override: None,
            free_busy_out: None,
            grants,
            grants_feedback: None,
            availability: HashMap::new(),
            suggestions: None,
        }
    }

    fn with_unavailable_sources(mut self) -> Self {
        self.search_groups_override = Some(vec![
            OrgSearchGroup {
                source: OrgSource::google_workspace("google-personal"),
                label: OrgProvider::GoogleWorkspace.display_label().to_string(),
                status: OrgSearchStatus::PersonalUnsupported {
                    account_email: "linh@gmail.com".into(),
                },
                people: Vec::new(),
            },
            OrgSearchGroup {
                source: OrgSource::microsoft_365("ms-personal"),
                label: OrgProvider::Microsoft365.display_label().to_string(),
                status: OrgSearchStatus::PersonalUnsupported {
                    account_email: "linh@outlook.com".into(),
                },
                people: Vec::new(),
            },
            OrgSearchGroup {
                source: OrgSource::microsoft_365("ms-work"),
                label: OrgProvider::Microsoft365.display_label().to_string(),
                status: OrgSearchStatus::ConsentRequired,
                people: Vec::new(),
            },
        ]);
        self
    }
}

impl CalendarSource for OrgDemoSource {
    fn list_calendars(&self) -> Vec<Calendar> {
        self.calendars.clone()
    }
    fn account_groups(&self) -> Vec<AccountGroup> {
        self.account_groups.clone()
    }
    fn list_occurrences(&self, _start: NaiveDate, _end: NaiveDate) -> Vec<Occurrence> {
        self.occurrences.clone()
    }
    fn collaboration_enabled(&self) -> bool {
        true
    }
    fn directory_people(&self) -> &[User] {
        &self.people
    }
    fn directory_groups(&self) -> &[Group] {
        &self.groups
    }
    fn resources(&self) -> &[Resource] {
        &self.resources
    }
    fn org_search_groups(&self, query: &str) -> Vec<OrgSearchGroup> {
        if let Some(ov) = &self.search_groups_override {
            return ov.clone();
        }
        let q = query.trim();
        let gw_people: Vec<OrgPerson> = self
            .people
            .iter()
            .filter(|u| q.is_empty() || matches_vi(q, &[&u.name, &u.email]))
            .map(|u| OrgPerson {
                opaque_id: u.id.clone(),
                name: u.name.clone(),
                email: u.email.clone(),
                department: None,
            })
            .collect();
        let ms_people: Vec<OrgPerson> = [OrgPerson {
            opaque_id: "ms-1".into(),
            name: "Minh Phạm".into(),
            email: "minh.pham@enterprise.vn".into(),
            department: None,
        }]
        .into_iter()
        .filter(|p| q.is_empty() || matches_vi(q, &[&p.name, &p.email]))
        .collect();

        vec![
            OrgSearchGroup {
                source: OrgSource::vietcalendar("owner-1"),
                label: OrgProvider::VietCalendar.display_label().to_string(),
                status: OrgSearchStatus::Ready,
                people: vec![OrgPerson {
                    opaque_id: "server-only".into(),
                    name: "Minh Máy Chủ".into(),
                    email: "server@vietcalendar.example".into(),
                    department: None,
                }],
            },
            OrgSearchGroup {
                source: OrgSource::google_workspace("gw-acc"),
                label: OrgProvider::GoogleWorkspace.display_label().to_string(),
                status: OrgSearchStatus::Ready,
                people: gw_people,
            },
            OrgSearchGroup {
                source: OrgSource::microsoft_365("ms-acc"),
                label: OrgProvider::Microsoft365.display_label().to_string(),
                status: OrgSearchStatus::Ready,
                people: ms_people,
            },
        ]
    }
    fn fetch_overlays(
        &mut self,
        people: &[FollowedPerson],
        _start: NaiveDate,
        _end: NaiveDate,
        _with_busy: bool,
        _ctx: &egui::Context,
    ) {
        self.overlays = people
            .iter()
            .map(|p| {
                if p.id == "u-minh" {
                    PersonOverlay {
                        person: p.clone(),
                        access: PersonAccess::Details,
                        events: vec![Occurrence {
                            event_id: "ov-minh-1".into(),
                            instance_key: "ov-minh-1".into(),
                            calendar_id: "cal-minh".into(),
                            title: "Minh · Họp sản phẩm".into(),
                            when: When::Timed {
                                start: demo_tuesday_time(9, 0),
                                end: demo_tuesday_time(10, 0),
                            },
                            kind: EventKind::Event,
                            busy: true,
                            location: None,
                            is_invited: false,
                            answer: AttendeeAnswer::Yes,
                        }],
                        busy: Vec::new(),
                    }
                } else if p.id == "u-an" {
                    PersonOverlay {
                        person: p.clone(),
                        access: PersonAccess::Busy,
                        events: Vec::new(),
                        busy: vec![(demo_tuesday_time(9, 0), demo_tuesday_time(10, 0))],
                    }
                } else {
                    PersonOverlay {
                        person: p.clone(),
                        access: PersonAccess::None,
                        events: Vec::new(),
                        busy: Vec::new(),
                    }
                }
            })
            .collect();
    }
    fn get_overlays(&self) -> &[PersonOverlay] {
        &self.overlays
    }
    fn org_free_busy(
        &mut self,
        _start: NaiveDateTime,
        _end: NaiveDateTime,
        subjects: &[String],
        _ctx: &egui::Context,
    ) {
        let mut map = HashMap::new();
        for email in subjects {
            if email.eq_ignore_ascii_case("minh@vietcalendar.example")
                || email.eq_ignore_ascii_case("an@vietcalendar.example")
            {
                map.insert(
                    email.clone(),
                    SubjectAvailability::Known(vec![(
                        demo_tuesday_time(9, 0),
                        demo_tuesday_time(10, 0),
                    )]),
                );
            } else if email.eq_ignore_ascii_case("hoa@vietcalendar.example") {
                map.insert(email.clone(), SubjectAvailability::Denied);
            } else {
                map.insert(
                    email.clone(),
                    SubjectAvailability::Unavailable("Không rõ lịch ngoài tổ chức".into()),
                );
            }
        }
        self.free_busy_out = Some(map);
    }
    fn org_take_free_busy(&mut self) -> Option<HashMap<String, SubjectAvailability>> {
        self.free_busy_out.take()
    }
    fn check_availability(&mut self, _input: AvailabilityInput, tag: String, _ctx: &egui::Context) {
        self.availability.insert(tag, Ok(Vec::new()));
    }
    fn take_availability(&mut self, tag: &str) -> Option<Result<Vec<Busy>, String>> {
        self.availability.remove(tag)
    }
    fn fetch_suggestions(&mut self, _input: AvailabilityInput, _ctx: &egui::Context) {
        self.suggestions = Some(Ok(vec![Range {
            start: "2026-12-15T10:00:00+07:00".into(),
            end: "2026-12-15T10:30:00+07:00".into(),
        }]));
    }
    fn take_suggestions(&mut self) -> Option<Result<Vec<Range>, String>> {
        self.suggestions.take()
    }
    fn fetch_calendar_grants(&mut self, calendar_id: &str, _ctx: &egui::Context) {
        self.grants
            .lock()
            .unwrap()
            .entry(calendar_id.to_string())
            .or_default();
    }
    fn get_calendar_grants(&self, calendar_id: &str) -> Option<Result<&[Grant], &str>> {
        // Store a leaked/static slice only? No — keep a local mirror; we can return Ok(&[]) when empty.
        let _ = calendar_id;
        Some(Ok(&[]))
    }
    fn update_calendar_grants(
        &mut self,
        calendar_id: &str,
        grants: Vec<Grant>,
        _ctx: &egui::Context,
    ) {
        self.grants
            .lock()
            .unwrap()
            .insert(calendar_id.to_string(), grants);
        self.grants_feedback = Some(Ok("Đã lưu quyền chia sẻ lịch.".to_string()));
    }
    fn take_grants_feedback(&mut self) -> Option<Result<String, String>> {
        self.grants_feedback.take()
    }
}

fn build_harness(source: OrgDemoSource) -> Harness<'static, VietCalendarApp> {
    Harness::builder()
        .with_size(egui::vec2(1280.0, 800.0))
        .build_eframe(move |_cc| {
            VietCalendarApp::with_source(
                demo_day(),
                NaiveTime::from_hms_opt(9, 30, 0).unwrap(),
                Box::new(source),
            )
        })
}

#[test]
fn search_groups_by_source_and_preserves_existing_controls() {
    let grants = Arc::new(Mutex::new(HashMap::new()));
    let mut harness = build_harness(OrgDemoSource::new(grants));
    harness.run();

    // Existing controls are preserved
    harness.get_by_label("+ Thêm lịch");
    harness.get_by_label("Tháng trước");
    harness.get_by_label("Tháng sau");
    harness.get_by_label("linh@gmail.com");
    harness.get_by_label("Lịch cơ quan");
    harness.get_by_label("Bật/tắt lịch âm (L)");
    harness.get_by_label("Đăng nhập V-Eco");

    // ONE "Tìm người" search field and NO separate "+ Thêm người" button
    assert!(harness.query_by_label("+ Thêm người").is_none());
    let search = harness.get_by_label("Tìm người");
    search.click();
    harness.run();
    harness.get_by_label("Tìm người").type_text("Minh");
    harness.run();

    // Results appear inline below, grouped by the two work sources with Thêm / Họp với…
    assert!(harness.query_by_label("Máy chủ VietCalendar").is_none());
    assert!(harness.query_by_label("Thêm Minh Máy Chủ").is_none());
    harness.get_by_label("Google Workspace");
    harness.get_by_label("Microsoft 365");
    harness.get_by_label("Thêm Minh Trần");
    harness.get_by_label("Họp với Minh Trần");
    harness.get_by_label("Thêm Minh Phạm");
    harness.get_by_label("Họp với Minh Phạm");
}

#[test]
fn search_explains_empty_and_unavailable_sources() {
    let grants = Arc::new(Mutex::new(HashMap::new()));
    let mut harness = build_harness(OrgDemoSource::new(grants).with_unavailable_sources());
    harness.run();

    harness.get_by_label("Tìm người").click();
    harness.run();
    harness.get_by_label("Tìm người").type_text("x");
    harness.run();

    for email in ["linh@gmail.com", "linh@outlook.com"] {
        harness.get_by_label(&format!(
            "{email} là tài khoản cá nhân. Tìm người cần tài khoản công ty Google Workspace hoặc Microsoft 365."
        ));
    }
    assert_eq!(
        harness
            .query_all_by_label("Thêm tài khoản công việc")
            .count(),
        2
    );
    harness.get_by_label("Bật tìm người");
}

#[test]
fn add_person_shows_checkbox_row_and_toggles_visibility() {
    let grants = Arc::new(Mutex::new(HashMap::new()));
    let mut harness = build_harness(OrgDemoSource::new(grants));
    harness.run();

    harness.get_by_label("Tìm người").click();
    harness.run();
    harness.get_by_label("Tìm người").type_text("Minh");
    harness.run();

    harness.get_by_label("Thêm Minh Trần").click();
    harness.run();

    assert_eq!(harness.state().followed_people.len(), 1);
    assert!(harness.state().followed_people[0].shown);
    let cb = harness.get_by_role_and_label(egui::Role::CheckBox, "Minh Trần");
    cb.click();
    harness.run();
    assert!(!harness.state().followed_people[0].shown);
}

#[test]
fn busy_only_person_renders_grey_ban_blocks_in_week_and_month_views() {
    let grants = Arc::new(Mutex::new(HashMap::new()));
    let mut harness = build_harness(OrgDemoSource::new(grants));
    harness.run();

    // Add An Lê (busy-only)
    harness.get_by_label("Tìm người").click();
    harness.run();
    harness.get_by_label("Tìm người").type_text("An");
    harness.run();
    harness.get_by_label("Thêm An Lê").click();
    harness.run();

    // Checkbox row indicates busy-only
    harness.get_by_label("An Lê · Chỉ xem bận");
    // Week view renders grey "Bận" block
    assert!(
        harness.query_all_by_label("Bận").next().is_some(),
        "Week view should render busy-only Bận block"
    );

    // Month view also renders grey "Bận" block
    harness.state_mut().view = CalendarView::Month;
    harness.run();
    assert!(
        harness.query_all_by_label("Bận").next().is_some(),
        "Month view should render busy-only Bận block"
    );
}

#[test]
fn meet_with_prefills_guest_and_shows_find_time_without_room_picker() {
    let grants = Arc::new(Mutex::new(HashMap::new()));
    let mut harness = build_harness(OrgDemoSource::new(grants));
    harness.run();

    harness.get_by_label("Tìm người").click();
    harness.run();
    harness.get_by_label("Tìm người").type_text("Minh");
    harness.run();

    harness.get_by_label("Họp với Minh Trần").click();
    harness.run();
    // Run one more pass so async/polled free_busy is consumed and rendered
    harness.run();

    let ed = harness
        .state()
        .event_editor
        .as_ref()
        .expect("meeting editor should open");
    assert_eq!(ed.guests.len(), 1);
    assert_eq!(ed.guests[0].email, "minh@vietcalendar.example");
    assert!(ed.suggestions_open);

    // Per-guest Tìm giờ chung comparison, hidden server room booking, and Lưu và gửi lời mời
    harness.get_by_label("09:00–10:00 · Bận");
    assert!(harness.query_by_label("Đặt phòng").is_none());
    assert!(harness.query_by_label("+ Chọn phòng").is_none());
    harness.get_by_label("Lưu và gửi lời mời");
}

#[test]
fn share_calendar_menu_opens_acl_editor_and_saves_grants() {
    let grants = Arc::new(Mutex::new(HashMap::new()));
    let mut harness = build_harness(OrgDemoSource::new(grants.clone()));
    harness.run();

    harness.get_by_label("Tùy chọn lịch Lịch cơ quan").click();
    harness.run();
    harness.get_by_label("Chia sẻ lịch…").click();
    harness.run();

    assert_eq!(
        harness.state().account_dialog.screen,
        AccountScreen::ShareCalendar("cal-work".into())
    );
    // Add a grant programmatically through the dialog state and click Lưu
    harness.state_mut().account_dialog.share_grants.push(Grant {
        principal_type: PrincipalType::User,
        principal_id: "u-minh".into(),
        role: GrantRole::Details,
    });
    harness.run();
    harness.get_by_label("Lưu").click();
    harness.run();

    let saved = grants.lock().unwrap();
    let cal_grants = saved.get("cal-work").expect("grants saved for cal-work");
    assert_eq!(cal_grants.len(), 1);
    assert_eq!(cal_grants[0].principal_id, "u-minh");
    assert_eq!(cal_grants[0].role, GrantRole::Details);
}

#[test]
#[ignore = "requires GPU/wgpu adapter; generates release screenshots with demo data"]
fn render_org_release_screenshots() {
    let out =
        PathBuf::from(std::env::var("VIETCAL_SHOTS").unwrap_or_else(|_| "screenshots".into()));
    std::fs::create_dir_all(&out).expect("create screenshots dir");

    let grants = Arc::new(Mutex::new(HashMap::new()));
    let mut harness = build_harness(OrgDemoSource::new(grants));
    harness.state_mut().view = CalendarView::Month;
    harness.run();

    // Add Minh Trần (details) and An Lê (busy-only) as followed people
    harness.get_by_label("Tìm người").click();
    harness.run();
    harness.get_by_label("Tìm người").type_text("Minh");
    harness.run();
    harness.get_by_label("Thêm Minh Trần").click();
    harness.run();

    // Clear and add An Lê
    harness.state_mut().followed_people.push(FollowedPerson {
        id: "u-an".into(),
        name: "An Lê".into(),
        email: "an@vietcalendar.example".into(),
        department_id: None,
        color_index: 1,
        shown: true,
    });
    harness.run();
    harness.run();

    // Screenshot 1: Sidebar with grouped "Tìm người" search results + followed overlays + existing controls
    harness
        .render()
        .expect("render sidebar search")
        .save(out.join("org-sidebar-search.png"))
        .expect("save org-sidebar-search.png");

    // Screenshot 2: Meeting dialog opened via "Họp với…" with Tìm giờ chung
    harness.get_by_label("Họp với Minh Trần").click();
    harness.run();
    harness.run();
    if let Some(ed) = harness.state_mut().event_editor.as_mut() {
        ed.guests.push(vietcal_client::Guest {
            email: "an@vietcalendar.example".into(),
            name: Some("An Lê".into()),
        });
    }
    harness.run();
    harness.run();
    harness
        .render()
        .expect("render meeting dialog")
        .save(out.join("org-meeting-dialog.png"))
        .expect("save org-meeting-dialog.png");
}

//! Nothing that changes a series may act before the clicked occurrence has been read.
use chrono::{NaiveDate, NaiveDateTime, NaiveTime};
use egui_kittest::{Harness, kittest::Queryable};
use std::sync::{Arc, Mutex};
use vietcal_client::{Event as ApiEvent, EventInput, Scope};
use vietcalendar_desktop::VietCalendarApp;
use vietcalendar_desktop::data::{
    AttendeeAnswer, Calendar, CalendarGroup, CalendarSource, EffectiveRole, Occurrence, When,
};

#[derive(Default)]
struct Shared {
    /// The answer to the next read is held back until this is set.
    release: bool,
    asked: Option<(String, Option<String>)>,
    deletes: Vec<(Scope, Option<String>)>,
    updates: Vec<(Scope, EventInput)>,
}

struct SlowSource(Arc<Mutex<Shared>>);

fn today() -> NaiveDate {
    NaiveDate::from_ymd_opt(2026, 12, 24).unwrap()
}

fn at(h: u32) -> NaiveDateTime {
    today().and_hms_opt(h, 0, 0).unwrap()
}

fn series() -> ApiEvent {
    serde_json::from_value(serde_json::json!({
        "id": "s1", "calendarId": "c1", "title": "Họp chuỗi",
        "when": {"start": "2026-12-24T10:00:00+07:00", "end": "2026-12-24T11:00:00+07:00", "timezone": "Asia/Ho_Chi_Minh"},
        "kind": "event", "busy": true, "guests": [], "resourceIds": [],
        "reminders": [{"channel": "inApp", "minutesBefore": 5}],
        "repeat": {"rrule": "FREQ=DAILY"}, "description": "Mang theo tài liệu"
    }))
    .unwrap()
}

impl CalendarSource for SlowSource {
    fn list_calendars(&self) -> Vec<Calendar> {
        vec![Calendar {
            id: "c1".into(),
            name: "Lịch".into(),
            color: "#0f6e5c".into(),
            group: CalendarGroup::Mine,
            visible: true,
            effective_role: EffectiveRole::Manage,
            owner_id: "me".into(),
            resource_id: None,
        }]
    }
    fn list_occurrences(&self, _s: NaiveDate, _e: NaiveDate) -> Vec<Occurrence> {
        vec![Occurrence {
            event_id: "s1".into(),
            instance_key: "s1:2026-12-24".into(),
            calendar_id: "c1".into(),
            title: "Họp chuỗi".into(),
            when: When::Timed {
                start: at(10),
                end: at(11),
            },
            kind: vietcalendar_desktop::data::EventKind::Event,
            busy: true,
            answer: AttendeeAnswer::Yes,
            is_invited: false,
            location: None,
        }]
    }
    fn fetch_event(&mut self, id: &str, key: Option<&str>, _ctx: &egui::Context) {
        self.0.lock().unwrap().asked = Some((id.into(), key.map(str::to_string)));
    }
    fn take_fetched_event(&mut self) -> Option<(ApiEvent, Option<String>)> {
        let mut shared = self.0.lock().unwrap();
        if !shared.release {
            return None;
        }
        shared.asked.take().map(|(_, key)| (series(), key))
    }
    fn delete_event(
        &mut self,
        _id: &str,
        scope: Scope,
        key: Option<&str>,
        _previous: Option<ApiEvent>,
        _ctx: &egui::Context,
    ) {
        let key = key.map(str::to_string);
        self.0.lock().unwrap().deletes.push((scope, key));
    }
    fn update_event(
        &mut self,
        _id: &str,
        scope: Scope,
        _key: Option<&str>,
        input: EventInput,
        _previous: Option<ApiEvent>,
        _ctx: &egui::Context,
    ) {
        self.0.lock().unwrap().updates.push((scope, input));
    }
}

fn harness() -> (Harness<'static, VietCalendarApp>, Arc<Mutex<Shared>>) {
    let shared = Arc::new(Mutex::new(Shared::default()));
    let source = SlowSource(shared.clone());
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1280.0, 800.0))
        .build_eframe(move |_cc| {
            VietCalendarApp::with_source(
                today(),
                NaiveTime::from_hms_opt(10, 0, 0).unwrap(),
                Box::new(source),
            )
        });
    harness.run();
    harness.get_by_label("Họp chuỗi").scroll_to_me();
    harness.run();
    (harness, shared)
}

fn open_popover(harness: &mut Harness<'static, VietCalendarApp>) {
    harness.get_by_label("Họp chuỗi").click();
    harness.run();
    assert!(harness.state().has_event_popover());
}

#[test]
fn delete_pressed_before_the_event_is_read_waits_and_then_asks_the_scope() {
    let (mut harness, shared) = harness();
    open_popover(&mut harness);
    harness.get_by_label("Xóa").click();
    harness.run();
    assert!(
        shared.lock().unwrap().deletes.is_empty(),
        "nothing deleted yet"
    );
    shared.lock().unwrap().release = true;
    harness.run();
    harness.run();
    assert!(harness.state().has_scope_dialog());
    assert!(shared.lock().unwrap().deletes.is_empty());
}

#[test]
fn edit_pressed_before_the_event_is_read_opens_the_full_event() {
    let (mut harness, shared) = harness();
    open_popover(&mut harness);
    harness.get_by_label("Sửa").click();
    harness.run();
    assert!(
        !harness.state().has_event_editor(),
        "no form with partial data"
    );
    shared.lock().unwrap().release = true;
    harness.run();
    harness.run();
    assert!(harness.state().has_event_editor());
}

#[test]
fn drag_before_the_event_is_read_keeps_its_other_fields() {
    let (mut harness, shared) = harness();
    let from = harness.get_by_label("Họp chuỗi").rect().center();
    let to = from + egui::vec2(0.0, 96.0);
    harness.drag_at(from);
    harness.step();
    harness.hover_at(from + egui::vec2(0.0, 48.0));
    harness.step();
    harness.hover_at(to);
    harness.step();
    harness.drop_at(to);
    harness.run();
    assert!(
        shared.lock().unwrap().updates.is_empty(),
        "waits for the event"
    );
    shared.lock().unwrap().release = true;
    harness.run();
    harness.run();
    let shared = shared.lock().unwrap();
    let (scope, input) = shared.updates.first().expect("moved after reading");
    assert_eq!(*scope, Scope::This);
    assert_eq!(input.reminders.len(), 1);
    assert_eq!(input.description.as_deref(), Some("Mang theo tài liệu"));
}

//! Pointer behaviour of the month view: an event chip opens that event, the rest of a day
//! opens the day.
use chrono::{NaiveDate, NaiveTime};
use egui::{Pos2, Rect, vec2};
use egui_kittest::{Harness, kittest::Queryable};
use std::sync::{Arc, Mutex};
use vietcalendar_desktop::VietCalendarApp;
use vietcalendar_desktop::data::{
    AttendeeAnswer, Calendar, CalendarGroup, CalendarSource, EffectiveRole, EventKind, Occurrence,
    When,
};
use vietcalendar_desktop::views::CalendarView;

/// Instance keys the app asked to read, in order.
type Asked = Arc<Mutex<Vec<String>>>;

struct Source(Asked);

const LONG: &str = "International New Year's Day celebration";

fn date(d: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(2026, 12, d).unwrap()
}

fn occurrence(key: &str, title: &str, when: When) -> Occurrence {
    Occurrence {
        event_id: title.into(),
        instance_key: key.into(),
        calendar_id: "c1".into(),
        title: title.into(),
        when,
        kind: EventKind::Event,
        busy: true,
        answer: AttendeeAnswer::Yes,
        is_invited: false,
        location: None,
    }
}

fn timed(key: &str, title: &str, day: u32, hour: u32) -> Occurrence {
    occurrence(
        key,
        title,
        When::Timed {
            start: date(day).and_hms_opt(hour, 0, 0).unwrap(),
            end: date(day).and_hms_opt(hour + 1, 0, 0).unwrap(),
        },
    )
}

fn all_day(key: &str, title: &str, first: u32, end: u32) -> Occurrence {
    occurrence(
        key,
        title,
        When::AllDay {
            start_date: date(first),
            end_date_exclusive: date(end),
        },
    )
}

impl CalendarSource for Source {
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
        let mut out = vec![
            timed("series-23", "Họp chuỗi", 23, 10),
            timed("series-24", "Họp chuỗi", 24, 10),
            all_day("holiday", "Nghỉ phép", 2, 3),
            all_day("trip", "Công tác", 15, 18),
            all_day("long", LONG, 26, 27),
        ];
        for hour in 8..14 {
            out.push(timed(
                &format!("busy-{hour}"),
                &format!("Việc {hour}"),
                9,
                hour,
            ));
        }
        out
    }
    fn fetch_event(&mut self, _id: &str, key: Option<&str>, _ctx: &egui::Context) {
        self.0.lock().unwrap().push(key.unwrap_or_default().into());
    }
}

fn month() -> (Harness<'static, VietCalendarApp>, Asked) {
    let asked = Asked::default();
    let source = Source(asked.clone());
    let mut harness = Harness::builder()
        .with_size(vec2(1280.0, 800.0))
        .build_eframe(move |_cc| {
            VietCalendarApp::with_source(
                date(24),
                NaiveTime::from_hms_opt(10, 0, 0).unwrap(),
                Box::new(source),
            )
        });
    harness.state_mut().view = CalendarView::Month;
    harness.run();
    (harness, asked)
}

/// Chips with this title, left to right.
fn chips(harness: &Harness<'_, VietCalendarApp>, title: &str) -> Vec<Rect> {
    let mut rects: Vec<_> = harness.get_all_by_label(title).map(|n| n.rect()).collect();
    rects.sort_by(|a, b| a.left().total_cmp(&b.left()));
    rects
}

fn click(harness: &mut Harness<'_, VietCalendarApp>, at: Pos2) {
    harness.hover_at(at);
    harness.step();
    harness.drag_at(at);
    harness.step();
    harness.drop_at(at);
    harness.run();
}

fn assert_opened(harness: &Harness<'_, VietCalendarApp>, asked: &Asked, key: &str) {
    assert_eq!(harness.state().view, CalendarView::Month);
    assert!(harness.state().has_event_popover(), "no popover");
    assert_eq!(asked.lock().unwrap().last().map(String::as_str), Some(key));
}

fn assert_day(harness: &Harness<'_, VietCalendarApp>, day: u32) {
    assert_eq!(harness.state().view, CalendarView::Day);
    assert_eq!(harness.state().anchor_date, date(day));
    assert!(!harness.state().has_event_popover());
}

#[test]
fn a_timed_chip_opens_its_own_occurrence() {
    let (mut harness, asked) = month();
    let at = chips(&harness, "Họp chuỗi")[1].center();
    click(&mut harness, at);
    assert_opened(&harness, &asked, "series-24");
}

#[test]
fn an_all_day_chip_opens_the_event() {
    let (mut harness, asked) = month();
    let at = chips(&harness, "Nghỉ phép")[0].center();
    click(&mut harness, at);
    assert_opened(&harness, &asked, "holiday");
}

#[test]
fn every_day_of_a_several_day_event_opens_it() {
    for day in 0..3 {
        let (mut harness, asked) = month();
        let rects = chips(&harness, "Công tác");
        assert_eq!(rects.len(), 3);
        click(&mut harness, rects[day].center());
        assert_opened(&harness, &asked, "trip");
    }
}

#[test]
fn the_day_number_and_the_free_part_of_a_day_open_the_day() {
    for offset in [-14.0, 60.0] {
        let (mut harness, _) = month();
        let chip = chips(&harness, "Họp chuỗi")[1];
        let at = if offset < 0.0 {
            chip.center_top() + vec2(0.0, offset)
        } else {
            chip.center() + vec2(0.0, offset)
        };
        click(&mut harness, at);
        assert_day(&harness, 24);
    }
}

#[test]
fn the_more_line_opens_the_day() {
    let (mut harness, _) = month();
    let shown: Vec<_> = (8..14)
        .filter_map(|h| {
            harness
                .query_by_label(&format!("Việc {h}"))
                .map(|n| n.rect())
        })
        .collect();
    assert!(shown.len() < 6, "the day must overflow");
    let at = shown.last().unwrap().center() + vec2(0.0, 22.0);
    click(&mut harness, at);
    assert_day(&harness, 9);
}

#[test]
fn a_chip_shows_a_pointing_hand_and_the_rest_of_the_day_does_not() {
    let (mut harness, _) = month();
    let chip = chips(&harness, "Họp chuỗi")[1];
    harness.hover_at(chip.center());
    harness.run();
    assert_eq!(
        harness.output().platform_output.cursor_icon,
        egui::CursorIcon::PointingHand
    );
    harness.hover_at(chip.center() + vec2(0.0, 60.0));
    harness.run();
    assert_eq!(
        harness.output().platform_output.cursor_icon,
        egui::CursorIcon::Default
    );
}

#[test]
fn dragging_a_chip_neither_opens_nor_moves_anything() {
    let (mut harness, asked) = month();
    let from = chips(&harness, "Họp chuỗi")[1].center();
    let to = from + vec2(-160.0, 0.0);
    harness.hover_at(from);
    harness.step();
    harness.drag_at(from);
    harness.step();
    harness.hover_at(to);
    harness.step();
    harness.drop_at(to);
    harness.run();
    assert_eq!(harness.state().view, CalendarView::Month);
    assert!(!harness.state().has_event_popover());
    assert!(asked.lock().unwrap().is_empty());
}

#[test]
fn a_double_click_on_a_chip_keeps_the_event_open() {
    let (mut harness, asked) = month();
    let at = chips(&harness, "Họp chuỗi")[1].center();
    click(&mut harness, at);
    click(&mut harness, at);
    assert_opened(&harness, &asked, "series-24");
}

#[test]
fn a_double_click_on_a_free_part_opens_the_day() {
    let (mut harness, _) = month();
    let at = chips(&harness, "Họp chuỗi")[1].center() + vec2(0.0, 60.0);
    harness.hover_at(at);
    harness.step();
    for _ in 0..2 {
        harness.drag_at(at);
        harness.step();
        harness.drop_at(at);
        harness.step();
    }
    harness.run();
    assert_day(&harness, 24);
}

/// Titles as drawn, with the right edge of their text.
fn drawn(harness: &Harness<'_, VietCalendarApp>, start: &str) -> Vec<(String, f32, f32)> {
    let shapes = harness.output().shapes.iter();
    shapes
        .filter_map(|clipped| match &clipped.shape {
            egui::Shape::Text(text) if text.galley.job.text.starts_with(start) => Some((
                text.galley.rows.iter().map(|row| row.text()).collect(),
                text.pos.x,
                text.pos.x + text.galley.size().x,
            )),
            _ => None,
        })
        .collect()
}

#[test]
fn a_long_all_day_title_ends_inside_its_box() {
    let (mut harness, _) = month();
    for view in [CalendarView::Month, CalendarView::Week] {
        harness.state_mut().view = view;
        harness.run();
        let boxes = chips(&harness, LONG);
        let titles = drawn(&harness, LONG);
        assert_eq!((boxes.len(), titles.len()), (1, 1), "{view:?}");
        let (text, left, right) = &titles[0];
        assert!(text.ends_with('…'), "{view:?}: {text}");
        assert!(boxes[0].left() < *left && *right < boxes[0].right());
    }
}

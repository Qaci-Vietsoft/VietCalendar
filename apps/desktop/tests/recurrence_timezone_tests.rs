//! Recurring-occurrence editing and event time zones, through the same path as the app:
//! event form, device store, expansion, grid occurrences, form again (change
//! `fix-recurrence-scope-timezone`). Results do not depend on the machine's time zone.

use chrono::{Duration, Local, NaiveDate, NaiveDateTime, TimeZone};
use std::path::PathBuf;
use vietcal_client::{Scope, When as ApiWhen};
use vietcalendar_desktop::data::{CalendarSource, MutationOutcome, Occurrence, When};
use vietcalendar_desktop::local::DeviceSource;
use vietcalendar_desktop::views::layout_day_timed_events;
use vietcalendar_desktop::widgets::editor::{EventEditorState, RepeatPreset};

struct World {
    source: DeviceSource,
    ctx: egui::Context,
    calendar: String,
    root: PathBuf,
    _rt: tokio::runtime::Runtime,
}

impl Drop for World {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

fn day(m: u32, d: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(if m < 6 { 2027 } else { 2026 }, m, d).unwrap()
}

/// The wall time the grid shows (machine zone) for a civil time in `zone`.
fn grid_time(zone: &str, date: NaiveDate, h: u32, min: u32) -> NaiveDateTime {
    let zone = vietcal_core::time::zone(zone).unwrap();
    let ms = vietcal_core::time::wall(date.and_hms_opt(h, min, 0).unwrap(), zone);
    Local.timestamp_millis_opt(ms).unwrap().naive_local()
}

const VN: &str = "Asia/Ho_Chi_Minh";

impl World {
    fn new(tag: &str) -> Self {
        let root = std::env::temp_dir().join(format!("vietcal-rec-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let rt = tokio::runtime::Runtime::new().unwrap();
        let ctx = egui::Context::default();
        let source = DeviceSource::open(root.clone(), rt.handle().clone(), &ctx).unwrap();
        let calendar = source.list_calendars()[0].id.clone();
        Self {
            source,
            ctx,
            calendar,
            root,
            _rt: rt,
        }
    }

    fn settle(&mut self) {
        let (start, end) = (day(10, 1), day(5, 1));
        for _ in 0..40 {
            std::thread::sleep(std::time::Duration::from_millis(15));
            self.source.poll();
            self.source.ensure_range(start, end, &self.ctx);
            assert_eq!(self.source.error(), None);
        }
    }

    fn grid(&mut self) -> Vec<Occurrence> {
        self.source.list_occurrences(day(10, 1), day(5, 1))
    }

    fn on(&mut self, date: NaiveDate) -> Vec<Occurrence> {
        self.grid()
            .into_iter()
            .filter(|o| o.intersects_day(date))
            .collect()
    }

    fn starts(&mut self) -> Vec<NaiveDateTime> {
        self.grid()
            .iter()
            .filter_map(|o| match o.when {
                When::Timed { start, .. } => Some(start),
                _ => None,
            })
            .collect()
    }

    fn outcome(&mut self) -> MutationOutcome {
        for _ in 0..400 {
            self.source.poll();
            assert_eq!(self.source.error(), None);
            if let Some(outcome) = self.source.take_mutation() {
                self.settle();
                return outcome;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        panic!("no mutation outcome");
    }

    /// A new event as typed in the form.
    fn create(&mut self, fill: impl FnOnce(&mut EventEditorState)) -> MutationOutcome {
        let qc = vietcalendar_desktop::widgets::popovers::QuickCreateState::new(
            day(12, 22),
            19 * 60,
            20 * 60,
            egui::Rect::NOTHING,
            self.calendar.clone(),
        );
        let mut form = EventEditorState::from_quick_create(&qc);
        form.timezone = VN.into();
        form.title = "Họp".into();
        form.start_date = "22/12/2026".into();
        form.end_date = "22/12/2026".into();
        form.start_time = "19:00".into();
        form.end_time = "20:00".into();
        fill(&mut form);
        let input = form.build_event_input().unwrap();
        self.source.create_event(input, &self.ctx);
        self.outcome()
    }

    fn daily(&mut self) {
        self.create(|f| f.repeat.preset = RepeatPreset::Daily);
    }

    /// Click the occurrence on `date` and choose "Sửa".
    fn open(&mut self, date: NaiveDate) -> EventEditorState {
        let occ = self.on(date).pop().expect("an occurrence on that day");
        self.source
            .fetch_event(&occ.event_id, Some(&occ.instance_key), &self.ctx);
        for _ in 0..400 {
            self.source.poll();
            if let Some((event, _)) = self.source.take_fetched_event() {
                return EventEditorState::from_event(&event, Some(occ.instance_key));
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        panic!("event not fetched");
    }

    fn save(&mut self, form: &EventEditorState, scope: Scope) -> MutationOutcome {
        let input = form.build_event_input().unwrap();
        self.source.update_event(
            form.editing_event_id.as_deref().unwrap(),
            scope,
            form.instance_key.as_deref(),
            input,
            form.original_event.clone(),
            &self.ctx,
        );
        self.outcome()
    }

    fn delete(&mut self, date: NaiveDate, scope: Scope) -> MutationOutcome {
        let occ = self.on(date).pop().unwrap();
        self.source.delete_event(
            &occ.event_id,
            scope,
            Some(&occ.instance_key),
            None,
            &self.ctx,
        );
        self.outcome()
    }

    fn title_on(&mut self, date: NaiveDate) -> String {
        let found = self.on(date);
        assert_eq!(found.len(), 1, "one occurrence on {date}: {found:?}");
        found[0].title.clone()
    }

    fn one_per_day(&mut self, from: NaiveDate, to: NaiveDate) {
        let mut date = from;
        while date <= to {
            self.title_on(date);
            date += Duration::days(1);
        }
    }
}

#[test]
fn title_only_edit_with_each_scope_keeps_dates_and_adds_nothing() {
    let mut w = World::new("scopes");
    w.daily();

    let mut form = w.open(day(12, 24));
    assert_eq!(form.start_date, "24/12/2026");
    assert_eq!(form.end_date, "24/12/2026");
    form.title = "Chỉ lần này".into();
    w.save(&form, Scope::This);
    w.one_per_day(day(12, 22), day(12, 31));
    assert_eq!(w.title_on(day(12, 24)), "Chỉ lần này");
    assert_eq!(w.title_on(day(12, 22)), "Họp");

    let mut form = w.open(day(12, 26));
    assert_eq!(form.start_date, "26/12/2026");
    form.title = "Từ lần này".into();
    w.save(&form, Scope::Following);
    w.one_per_day(day(12, 22), day(12, 31));
    assert_eq!(w.title_on(day(12, 25)), "Họp");
    assert_eq!(w.title_on(day(12, 26)), "Từ lần này");
    assert_eq!(w.title_on(day(12, 30)), "Từ lần này");

    let mut form = w.open(day(12, 28));
    assert_eq!(form.start_date, "28/12/2026");
    form.title = "Tất cả".into();
    w.save(&form, Scope::All);
    w.one_per_day(day(12, 22), day(12, 31));
    assert_eq!(w.title_on(day(12, 26)), "Tất cả");
    assert_eq!(w.title_on(day(12, 31)), "Tất cả");
    // The series that "all" does not reach stays as it was.
    assert_eq!(w.title_on(day(12, 24)), "Chỉ lần này");
    assert_eq!(w.title_on(day(12, 25)), "Họp");
}

#[test]
fn moving_the_whole_series_shifts_it_and_keeps_deleted_occurrences() {
    let mut w = World::new("shift");
    w.daily();
    w.delete(day(12, 25), Scope::This);

    let mut form = w.open(day(12, 28));
    form.start_date = "29/12/2026".into();
    form.end_date = "29/12/2026".into();
    form.start_time = "14:00".into();
    form.end_time = "15:30".into();
    w.save(&form, Scope::All);

    assert!(
        w.on(day(12, 22)).is_empty(),
        "series now starts on the 23rd"
    );
    assert!(
        w.on(day(12, 26)).is_empty(),
        "the deleted occurrence moved too"
    );
    for d in [23, 24, 25, 27, 30] {
        let found = w.on(day(12, d));
        assert_eq!(found.len(), 1, "day {d}");
        assert_eq!(
            found[0].when,
            When::Timed {
                start: grid_time(VN, day(12, d), 14, 0),
                end: grid_time(VN, day(12, d), 15, 30)
            }
        );
    }
}

#[test]
fn following_time_change_moves_only_later_occurrences() {
    let mut w = World::new("following-time");
    w.daily();
    let mut form = w.open(day(12, 26));
    form.start_time = "15:00".into();
    form.end_time = "16:00".into();
    w.save(&form, Scope::Following);
    w.one_per_day(day(12, 22), day(12, 30));
    let starts = w.starts();
    assert!(starts.contains(&grid_time(VN, day(12, 25), 19, 0)));
    assert!(starts.contains(&grid_time(VN, day(12, 26), 15, 0)));
    assert!(starts.contains(&grid_time(VN, day(12, 30), 15, 0)));
}

#[test]
fn an_exception_edited_twice_shows_its_own_values() {
    let mut w = World::new("twice");
    w.daily();
    let mut form = w.open(day(12, 24));
    form.title = "Lần một".into();
    form.start_time = "13:00".into();
    form.end_time = "14:00".into();
    w.save(&form, Scope::This);

    let mut form = w.open(day(12, 24));
    assert_eq!(
        (form.title.as_str(), form.start_time.as_str()),
        ("Lần một", "13:00")
    );
    assert_eq!(form.repeat.preset, RepeatPreset::Daily);
    form.location = "Phòng 2".into();
    w.save(&form, Scope::This);
    assert_eq!(w.title_on(day(12, 24)), "Lần một");
    assert_eq!(w.title_on(day(12, 25)), "Họp");
    w.one_per_day(day(12, 22), day(12, 30));

    // "All" from the exception applies only what changed there.
    let mut form = w.open(day(12, 24));
    form.location = "Phòng 3".into();
    w.save(&form, Scope::All);
    assert_eq!(w.title_on(day(12, 25)), "Họp");
    assert!(w.starts().contains(&grid_time(VN, day(12, 25), 19, 0)));
    assert!(w.starts().contains(&grid_time(VN, day(12, 24), 13, 0)));
    assert_eq!(w.open(day(12, 25)).location, "Phòng 3");
}

#[test]
fn delete_with_each_scope() {
    let mut w = World::new("delete");
    w.daily();
    w.delete(day(12, 24), Scope::This);
    assert!(w.on(day(12, 24)).is_empty());
    assert_eq!(w.on(day(12, 25)).len(), 1);
    w.delete(day(12, 28), Scope::Following);
    assert!(w.on(day(12, 28)).is_empty());
    assert!(w.on(day(12, 31)).is_empty());
    assert_eq!(w.on(day(12, 27)).len(), 1);
    w.delete(day(12, 26), Scope::All);
    assert!(w.grid().is_empty());
}

#[test]
fn all_day_weekly_monthly_and_lunar_series_edit_the_clicked_occurrence() {
    // (preset, date of a later occurrence)
    for (tag, preset, later) in [
        ("weekly", RepeatPreset::Weekly, day(1, 5)),
        ("monthly", RepeatPreset::Monthly, day(2, 22)),
        ("lunar", RepeatPreset::LunarMonthly, day(1, 1)),
    ] {
        for all_day in [false, true] {
            let mut w = World::new(&format!("{tag}-{all_day}"));
            w.create(|f| {
                f.all_day = all_day;
                f.repeat.preset = preset;
            });
            let before = w.grid().len();
            let later = w
                .grid()
                .iter()
                .map(|o| match o.when {
                    When::Timed { start, .. } => start.date(),
                    When::AllDay { start_date, .. } => start_date,
                })
                .find(|d| *d >= later)
                .unwrap_or(later);
            for (scope, title) in [(Scope::This, "Một"), (Scope::All, "Hai")] {
                let mut form = w.open(later);
                assert_eq!(
                    form.start_date,
                    later.format("%d/%m/%Y").to_string(),
                    "{tag} all_day={all_day}"
                );
                form.title = title.into();
                w.save(&form, scope);
                assert_eq!(w.grid().len(), before, "{tag} {scope:?}");
                assert_eq!(w.on(day(12, 22)).len(), 1, "{tag} {scope:?}");
            }
        }
    }
}

#[test]
fn tokyo_time_is_stored_and_shown_in_tokyo() {
    let mut w = World::new("tokyo");
    w.create(|f| {
        f.timezone = "Asia/Tokyo".into();
        f.start_time = "10:00".into();
        f.end_time = "11:00".into();
    });
    assert_eq!(
        w.starts(),
        vec![grid_time("Asia/Tokyo", day(12, 22), 10, 0)]
    );
    assert_eq!(w.starts(), vec![grid_time(VN, day(12, 22), 8, 0)]);
    let shown = w.starts()[0].date();
    let form = w.open(shown);
    assert_eq!(
        (
            form.timezone.as_str(),
            form.start_time.as_str(),
            form.end_time.as_str()
        ),
        ("Asia/Tokyo", "10:00", "11:00")
    );
    w.save(&form, Scope::All);
    assert_eq!(w.starts(), vec![grid_time(VN, day(12, 22), 8, 0)]);
}

#[test]
fn crossing_midnight_after_conversion_stays_on_the_previous_day() {
    let mut w = World::new("midnight");
    w.create(|f| {
        f.timezone = "Asia/Tokyo".into();
        f.start_time = "01:00".into();
        f.end_time = "02:00".into();
        f.repeat.preset = RepeatPreset::Daily;
    });
    let first = grid_time("Asia/Tokyo", day(12, 22), 1, 0);
    assert_eq!(w.starts()[0], first);
    let mut form = w.open(grid_time("Asia/Tokyo", day(12, 24), 1, 0).date());
    assert_eq!(
        (form.start_date.as_str(), form.start_time.as_str()),
        ("24/12/2026", "01:00")
    );
    form.title = "Đêm".into();
    w.save(&form, Scope::This);
    let grid = w.grid();
    assert_eq!(grid.iter().filter(|o| o.title == "Đêm").count(), 1);
    // An event that ends exactly at midnight belongs to one day.
    if first == day(12, 21).and_hms_opt(23, 0, 0).unwrap() {
        assert_eq!(layout_day_timed_events(&grid, day(12, 21)).len(), 1);
        assert_eq!(layout_day_timed_events(&grid, day(12, 22)).len(), 1);
    }
}

#[test]
fn daylight_saving_keeps_the_local_time_of_every_occurrence() {
    let mut w = World::new("dst");
    w.create(|f| {
        f.timezone = "America/New_York".into();
        f.start_date = "02/03/2027".into();
        f.end_date = "02/03/2027".into();
        f.start_time = "09:00".into();
        f.end_time = "10:00".into();
        f.repeat.preset = RepeatPreset::Weekly;
    });
    let zone = "America/New_York";
    let after = grid_time(zone, day(3, 16), 9, 0); // clocks changed on 14/03
    assert!(w.starts().contains(&after));
    let mut form = w.open(after.date());
    assert_eq!(
        (form.start_date.as_str(), form.start_time.as_str()),
        ("16/03/2027", "09:00")
    );
    form.title = "DST".into();
    w.save(&form, Scope::All);
    assert!(w.starts().contains(&grid_time(zone, day(3, 2), 9, 0)));
    assert!(w.starts().contains(&after));
}

#[test]
fn an_untouched_repeat_rule_is_saved_as_it_was() {
    let mut w = World::new("rule");
    w.create(|f| {
        f.repeat.preset = RepeatPreset::Custom;
        f.repeat.rrule = "FREQ=WEEKLY;BYDAY=TU,TH;COUNT=6".into();
    });
    let mut form = w.open(day(12, 24));
    form.title = "Mới".into();
    w.save(&form, Scope::All);
    assert_eq!(w.grid().len(), 6);
    assert_eq!(w.on(day(12, 24)).len(), 1);
    let form = w.open(day(12, 24));
    let repeat = form.build_event_input().unwrap().repeat;
    assert_eq!(repeat, form.original_event.unwrap().repeat);
}

#[test]
fn a_two_digit_year_is_refused() {
    let w = World::new("year");
    let qc = vietcalendar_desktop::widgets::popovers::QuickCreateState::new(
        day(12, 22),
        600,
        660,
        egui::Rect::NOTHING,
        w.calendar.clone(),
    );
    let mut form = EventEditorState::from_quick_create(&qc);
    form.start_date = "22/12/26".into();
    assert!(form.build_event_input().is_err());
}

#[test]
fn all_day_events_keep_their_dates_in_any_zone() {
    let mut w = World::new("allday-zone");
    w.create(|f| {
        f.all_day = true;
        f.timezone = "Asia/Tokyo".into();
        f.end_date = "23/12/2026".into();
    });
    let form = w.open(day(12, 23));
    assert_eq!(
        (form.start_date.as_str(), form.end_date.as_str()),
        ("22/12/2026", "23/12/2026")
    );
    assert!(matches!(
        form.build_event_input().unwrap().when,
        ApiWhen::AllDay(_)
    ));
}

impl World {
    fn undo(&mut self, outcome: MutationOutcome) {
        let (MutationOutcome::Updated { restore, .. } | MutationOutcome::Deleted { restore, .. }) =
            outcome
        else {
            panic!("nothing to undo");
        };
        self.source
            .undo_restore(&restore.expect("a stored revision"));
        self.settle();
    }

    fn shape(&mut self) -> Vec<(String, When)> {
        self.grid().into_iter().map(|o| (o.title, o.when)).collect()
    }
}

#[test]
fn undo_restores_the_series_after_each_edit_and_delete() {
    let mut w = World::new("undo");
    w.daily();
    let mut form = w.open(day(12, 23));
    form.title = "Ngoại lệ".into();
    w.save(&form, Scope::This);
    let before = w.shape();

    for scope in [Scope::This, Scope::Following, Scope::All] {
        let mut form = w.open(day(12, 26));
        form.title = "Đổi".into();
        form.start_time = "15:00".into();
        form.end_time = "16:00".into();
        let outcome = w.save(&form, scope);
        assert_ne!(w.shape(), before, "{scope:?}");
        w.undo(outcome);
        assert_eq!(w.shape(), before, "undo edit {scope:?}");

        let outcome = w.delete(day(12, 26), scope);
        assert_ne!(w.shape(), before, "{scope:?}");
        w.undo(outcome);
        assert_eq!(w.shape(), before, "undo delete {scope:?}");
    }
}

#[test]
fn a_cut_series_stays_cut_when_the_first_part_is_moved() {
    let mut w = World::new("cut");
    w.daily();
    w.delete(day(12, 27), Scope::Following);
    let mut form = w.open(day(12, 24));
    form.start_time = "17:00".into();
    w.save(&form, Scope::All);
    w.one_per_day(day(12, 22), day(12, 26));
    assert!(w.on(day(12, 27)).is_empty());
}

#[test]
fn a_dragged_exception_keeps_its_own_title() {
    let mut w = World::new("drag");
    w.daily();
    let mut form = w.open(day(12, 24));
    form.title = "Riêng".into();
    w.save(&form, Scope::This);

    // As the grid does: the cached series with the new time, for this occurrence only.
    let occ = w.on(day(12, 24)).pop().unwrap();
    let series = w.source.get_cached_event(&occ.event_id).unwrap();
    let mut input = vietcalendar_desktop::data::event_to_input(&series);
    let at = |h| vietcalendar_desktop::data::format_local_rfc3339(grid_time(VN, day(12, 24), h, 0));
    input.when = ApiWhen::Timed(vietcal_client::Timed {
        start: at(16),
        end: at(17),
        timezone: VN.into(),
    });
    w.source.update_event(
        &occ.event_id,
        Scope::This,
        Some(&occ.instance_key),
        input,
        Some(series),
        &w.ctx,
    );
    w.outcome();
    assert_eq!(w.title_on(day(12, 24)), "Riêng");
    assert!(w.starts().contains(&grid_time(VN, day(12, 24), 16, 0)));
}

#[test]
fn a_device_calendar_exports_its_series_exceptions_reminders_and_zone() {
    let mut w = World::new("export");
    w.create(|f| {
        f.timezone = "Asia/Tokyo".into();
        f.start_time = "10:00".into();
        f.end_time = "11:00".into();
        f.repeat.preset = RepeatPreset::Daily;
    });
    let shown = grid_time("Asia/Tokyo", day(12, 24), 10, 0).date();
    let mut form = w.open(shown);
    form.title = "Sửa một lần".into();
    w.save(&form, Scope::This);
    let calendar = w.calendar.clone();
    w.source.export_ics(&calendar, &w.ctx);
    let mut result = None;
    for _ in 0..200 {
        w.source.poll();
        result = w.source.take_ics_export();
        if result.is_some() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    let (_, ics) = result.expect("an export").unwrap();
    let ics = ics.replace("\r\n ", "");
    for line in [
        "DTSTART;TZID=Asia/Tokyo:20261222T100000",
        "RRULE:FREQ=DAILY",
        "RECURRENCE-ID;TZID=Asia/Tokyo:20261224T100000",
        "SUMMARY:Sửa một lần",
        "TRIGGER:-PT10M",
    ] {
        assert!(ics.contains(line), "{line} missing in {ics}");
    }
}

/// TC_LUNAR_02: day 30 in a month of 29 days, and in leap months.
#[test]
fn lunar_day_thirty_follows_the_short_month_and_leap_month_choice() {
    use vietcal_client::{LeapMonth, ShortMonth};
    use vietcal_core::lunar::{lunar_month_days, solar_to_lunar};
    let dates = |short: ShortMonth, leap: LeapMonth| {
        let mut w = World::new(&format!("lunar30-{short:?}-{leap:?}"));
        w.create(|f| {
            f.all_day = true;
            f.repeat.preset = RepeatPreset::LunarMonthly;
            f.repeat.lunar_day = 30;
            f.repeat.short_month = short;
            f.repeat.leap_month = leap;
            f.start_date = "01/01/2025".into();
            f.end_date = "01/01/2025".into();
        });
        // 2025 has a leap 6th month.
        let (from, to) = (
            NaiveDate::from_ymd_opt(2025, 1, 1).unwrap(),
            NaiveDate::from_ymd_opt(2025, 12, 31).unwrap(),
        );
        w.source.ensure_range(from, to, &w.ctx);
        for _ in 0..40 {
            std::thread::sleep(std::time::Duration::from_millis(15));
            w.source.poll();
        }
        w.source
            .list_occurrences(from, to)
            .iter()
            .map(|o| match o.when {
                When::AllDay { start_date, .. } => start_date,
                When::Timed { .. } => panic!("all-day"),
            })
            .collect::<Vec<_>>()
    };
    let skip = dates(ShortMonth::Skip, LeapMonth::Regular);
    assert!(!skip.is_empty());
    for d in &skip {
        let lunar = solar_to_lunar(*d).unwrap();
        assert_eq!((lunar.day, lunar.leap), (30, false), "{d}");
    }
    let clamp = dates(ShortMonth::ClampLastDay, LeapMonth::Regular);
    assert!(clamp.len() > skip.len());
    for d in &clamp {
        let lunar = solar_to_lunar(*d).unwrap();
        assert_eq!(
            i64::from(lunar.day),
            i64::from(lunar_month_days(*d).unwrap()),
            "{d}"
        );
        assert!(!lunar.leap, "{d}");
    }
    let both = dates(ShortMonth::ClampLastDay, LeapMonth::Both);
    assert_eq!(both.len(), clamp.len() + 1, "one more for the leap month");
    let leap = dates(ShortMonth::ClampLastDay, LeapMonth::Leap);
    assert_eq!(leap.len(), 1);
    assert!(solar_to_lunar(leap[0]).unwrap().leap);
}

/// TC_HOME_06: a 5-minute reminder fires once, when it falls due.
#[test]
fn a_five_minute_reminder_fires_once() {
    use std::sync::Arc;
    use vietcalendar_desktop::notifications::{AlarmManager, RecordingNotificationBackend};
    let mut w = World::new("reminder");
    let start = Local::now().naive_local() + Duration::minutes(5) + Duration::seconds(20);
    let start = start - Duration::seconds(i64::from(chrono::Timelike::second(&start)));
    let backend = Arc::new(RecordingNotificationBackend::default());
    let sent = backend.sent.clone();
    let due = start - Duration::minutes(5);
    w.create(|f| {
        f.timezone = VN.into();
        // The form's civil time in Vietnam for the computer's `start`.
        let zone = vietcal_core::time::zone(VN).unwrap();
        let ms = Local
            .from_local_datetime(&start)
            .unwrap()
            .timestamp_millis();
        let from = vietcal_core::time::local(ms, zone);
        let to = from + Duration::minutes(30);
        f.start_date = from.format("%d/%m/%Y").to_string();
        f.start_time = from.format("%H:%M").to_string();
        f.end_date = to.format("%d/%m/%Y").to_string();
        f.end_time = to.format("%H:%M").to_string();
        f.reminders[0].minutes_before = 5;
    });
    let mut manager = AlarmManager::new(backend);
    manager.start_local(w._rt.handle(), w.source.store(), w.ctx.clone());
    let early = Local::now().naive_local() < due;
    std::thread::sleep(std::time::Duration::from_secs(2));
    if early && Local::now().naive_local() < due {
        assert!(sent.lock().unwrap().is_empty(), "not before it is due");
    }
    // The worker looks every 15 seconds: wait for the due time and two more rounds.
    let wait = (due - Local::now().naive_local()).num_seconds().max(0) as u64;
    std::thread::sleep(std::time::Duration::from_secs(wait + 33));
    assert_eq!(sent.lock().unwrap().len(), 1);
}

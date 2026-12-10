use chrono::{NaiveDate, NaiveTime};
use serde_json::{Value, json};
use vietcal_core::{holidays, ics, lunar, rrule::Rule, time};

#[test]
fn holidays_labels_day_type_and_almanac() {
    let solar_cases = [
        ((2026, 1, 1), "Tết Dương lịch"),
        ((2026, 4, 30), "Ngày Giải phóng miền Nam"),
        ((2026, 5, 1), "Ngày Quốc tế Lao động"),
        ((2026, 9, 2), "Quốc khánh"),
    ];
    for ((y, m, d), expected) in solar_cases {
        let date = NaiveDate::from_ymd_opt(y, m, d).unwrap();
        let l = lunar::solar_to_lunar(date).unwrap();
        assert!(holidays::labels(date, &l).contains(&expected));
        assert_eq!(
            holidays::day_type(date, None).unwrap().as_deref(),
            Some("dayOff")
        );
    }

    // Lunar holidays: Tết (2024-02-10 = 01/01), Giỗ Tổ (2024-04-18 = 03/10), Trung thu (2024-09-17 = 08/15)
    let tet = NaiveDate::from_ymd_opt(2024, 2, 10).unwrap();
    let tet_lunar = lunar::solar_to_lunar(tet).unwrap();
    assert!(holidays::labels(tet, &tet_lunar).contains(&"Tết Nguyên đán"));

    let gio_to = NaiveDate::from_ymd_opt(2024, 4, 18).unwrap();
    let gio_to_lunar = lunar::solar_to_lunar(gio_to).unwrap();
    assert!(holidays::labels(gio_to, &gio_to_lunar).contains(&"Giỗ Tổ Hùng Vương"));

    let trung_thu = NaiveDate::from_ymd_opt(2024, 9, 17).unwrap();
    let trung_thu_lunar = lunar::solar_to_lunar(trung_thu).unwrap();
    assert!(holidays::labels(trung_thu, &trung_thu_lunar).contains(&"Tết Trung thu"));

    // Leap lunar month should not trigger non-leap lunar holidays
    let leap_lunar = lunar::Lunar {
        year: 2025,
        month: 8,
        day: 15,
        leap: true,
    };
    let regular_solar = NaiveDate::from_ymd_opt(2025, 10, 6).unwrap();
    assert!(holidays::labels(regular_solar, &leap_lunar).is_empty());

    // Explicit adjustment overrides holiday calculation
    assert_eq!(
        holidays::day_type(tet, Some("workingDay"))
            .unwrap()
            .as_deref(),
        Some("workingDay")
    );
    let plain_day = NaiveDate::from_ymd_opt(2026, 3, 12).unwrap();
    assert_eq!(holidays::day_type(plain_day, None).unwrap(), None);

    // Almanac with and without adjustment label
    let info = holidays::almanac(plain_day, true, true, Some("Làm bù")).unwrap();
    let labels = info["labels"].as_array().unwrap();
    assert!(labels.iter().any(|v| v == "Làm bù"));

    let info_no_adj = holidays::almanac(plain_day, false, false, None).unwrap();
    assert!(info_no_adj["labels"].is_array());
}

#[test]
fn rrule_parse_errors_and_matching() {
    // Parse error cases
    assert!(Rule::parse(&"A".repeat(1025)).is_err());
    assert!(Rule::parse("FREQ").is_err());
    assert!(Rule::parse("FREQ=DAILY;FREQ=WEEKLY").is_err());
    assert!(Rule::parse("FREQ=HOURLY").is_err());
    assert!(Rule::parse("FREQ=DAILY;UNTIL=20240230").is_err());
    assert!(Rule::parse("FREQ=DAILY;BYDAY=XX").is_err());
    assert!(Rule::parse("FREQ=DAILY;FOO=BAR").is_err());
    assert!(Rule::parse("COUNT=5").is_err());
    assert!(Rule::parse("FREQ=DAILY;COUNT=2;UNTIL=20250101").is_err());

    // Daily with BYDAY (ordinal drained into weekdays)
    let daily = Rule::parse("FREQ=DAILY;INTERVAL=1;BYDAY=1MO,WE").unwrap();
    let mon = NaiveDate::from_ymd_opt(2025, 1, 6).unwrap();
    let tue = NaiveDate::from_ymd_opt(2025, 1, 7).unwrap();
    let wed = NaiveDate::from_ymd_opt(2025, 1, 8).unwrap();
    assert!(daily.matches(mon, mon));
    assert!(!daily.matches(mon, tue));
    assert!(daily.matches(mon, wed));

    // Weekly default & interval
    let weekly = Rule::parse("FREQ=WEEKLY;INTERVAL=2").unwrap();
    assert!(weekly.matches(mon, NaiveDate::from_ymd_opt(2025, 1, 20).unwrap()));
    assert!(!weekly.matches(mon, NaiveDate::from_ymd_opt(2025, 1, 13).unwrap()));

    // Monthly with negative BYMONTHDAY and ordinal BYDAY
    let month_last = Rule::parse("FREQ=MONTHLY;BYMONTHDAY=-1").unwrap();
    let dec31 = NaiveDate::from_ymd_opt(2025, 12, 31).unwrap();
    assert!(month_last.matches(mon, dec31));
    assert!(!month_last.matches(mon, NaiveDate::from_ymd_opt(2025, 12, 30).unwrap()));

    let month_ord = Rule::parse("FREQ=MONTHLY;BYDAY=-1FR").unwrap();
    assert!(month_ord.matches(mon, NaiveDate::from_ymd_opt(2025, 1, 31).unwrap()));
    assert!(!month_ord.matches(mon, NaiveDate::from_ymd_opt(2025, 1, 24).unwrap()));

    // Monthly default day match
    let month_plain = Rule::parse("FREQ=MONTHLY").unwrap();
    assert!(month_plain.matches(mon, NaiveDate::from_ymd_opt(2025, 2, 6).unwrap()));
    assert!(!month_plain.matches(mon, NaiveDate::from_ymd_opt(2025, 2, 7).unwrap()));

    // Yearly with BYMONTH and without BYMONTH (ordinal weekday in year)
    let yearly_plain = Rule::parse("FREQ=YEARLY").unwrap();
    assert!(yearly_plain.matches(mon, NaiveDate::from_ymd_opt(2026, 1, 6).unwrap()));
    assert!(!yearly_plain.matches(mon, NaiveDate::from_ymd_opt(2026, 2, 6).unwrap()));

    let yearly_bymonth = Rule::parse("FREQ=YEARLY;BYMONTH=3;BYDAY=2MO").unwrap();
    assert!(yearly_bymonth.matches(mon, NaiveDate::from_ymd_opt(2025, 3, 10).unwrap()));
    assert!(!yearly_bymonth.matches(mon, NaiveDate::from_ymd_opt(2025, 4, 14).unwrap()));

    let yearly_ord = Rule::parse("FREQ=YEARLY;BYDAY=1MO").unwrap();
    assert!(yearly_ord.matches(mon, NaiveDate::from_ymd_opt(2025, 1, 6).unwrap()));
    assert!(!yearly_ord.matches(mon, NaiveDate::from_ymd_opt(2025, 1, 13).unwrap()));

    // UNTIL parsing (UTC and date-only)
    let with_until_utc = Rule::parse("FREQ=DAILY;UNTIL=20250110T090000Z").unwrap();
    assert!(with_until_utc.until.unwrap().1);
    let with_until_date = Rule::parse("FREQ=DAILY;UNTIL=20250110").unwrap();
    assert!(!with_until_date.until.unwrap().1);
}

#[test]
fn time_helpers_validation_and_working_windows() {
    // Window bounds
    assert!(time::validate_window(-3_000_000_000_000, 0).is_err());
    assert!(time::validate_window(0, time::FAR_END + 1).is_err());
    assert!(time::validate_window(0, time::DAY).is_ok());

    // Reminder minutes
    assert_eq!(time::reminder_minutes(&json!(0)), Some(0));
    assert_eq!(
        time::reminder_minutes(&json!(time::MAX_REMINDER_MINUTES)),
        Some(time::MAX_REMINDER_MINUTES)
    );
    assert_eq!(time::reminder_minutes(&json!(-1)), None);
    assert_eq!(
        time::reminder_minutes(&json!(time::MAX_REMINDER_MINUTES + 1)),
        None
    );
    assert_eq!(time::reminder_minutes(&json!("15")), None);

    // Zone case-insensitive & invalid
    assert_eq!(
        time::zone("asia/ho_chi_minh").unwrap(),
        chrono_tz::Asia::Ho_Chi_Minh
    );
    assert!(time::zone("Not/A_Zone").is_err());

    // Date & instant parsing
    assert!(time::date("2025-01-05").is_ok());
    assert!(time::date("2025-1-5").is_err());
    assert!(time::date("invalid").is_err());
    assert!(time::instant("not-a-timestamp").is_err());

    // DST gap and fold in America/New_York
    let ny = time::zone("America/New_York").unwrap();
    let gap = NaiveDate::from_ymd_opt(2024, 3, 10)
        .unwrap()
        .and_time(NaiveTime::from_hms_opt(2, 30, 0).unwrap());
    let gap_ms = time::wall(gap, ny);
    assert_eq!(
        time::local(gap_ms, ny).time(),
        NaiveTime::from_hms_opt(3, 30, 0).unwrap()
    );
    let fold = NaiveDate::from_ymd_opt(2024, 11, 3)
        .unwrap()
        .and_time(NaiveTime::from_hms_opt(1, 30, 0).unwrap());
    let fold_ms = time::wall(fold, ny);
    assert_eq!(time::local(fold_ms, ny), fold);

    // All-day bounds & key
    let all_day = json!({
        "startDate": "2025-05-01",
        "endDate": "2025-05-03",
        "timezone": "Asia/Ho_Chi_Minh"
    });
    let (a, b) = time::bounds(&all_day).unwrap();
    assert_eq!(b - a, 2 * time::DAY);
    assert_eq!(time::key(&all_day).unwrap(), "2025-05-01");

    // Validation error cases
    let bad_order = json!({
        "when": {"start": "2025-05-01T10:00:00Z", "end": "2025-05-01T09:00:00Z", "timezone": "UTC"}
    });
    assert!(time::validate(&bad_order).is_err());

    let bad_reminder = json!({
        "when": {"start": "2025-05-01T09:00:00Z", "end": "2025-05-01T10:00:00Z", "timezone": "UTC"},
        "reminders": [{"channel": "inApp", "minutesBefore": -5}]
    });
    assert!(time::validate(&bad_reminder).is_err());

    let dup_guests = json!({
        "when": {"start": "2025-05-01T09:00:00Z", "end": "2025-05-01T10:00:00Z", "timezone": "UTC"},
        "guests": [{"email": "A@example.com"}, {"email": "a@example.com"}]
    });
    assert!(time::validate(&dup_guests).is_err());

    let dup_resources = json!({
        "when": {"start": "2025-05-01T09:00:00Z", "end": "2025-05-01T10:00:00Z", "timezone": "UTC"},
        "resourceIds": ["room-1", "room-1"]
    });
    assert!(time::validate(&dup_resources).is_err());

    let bad_lunar_yearly = json!({
        "when": {"startDate": "2025-05-01", "endDate": "2025-05-02", "timezone": "Asia/Ho_Chi_Minh"},
        "repeat": {"frequency": "yearly", "day": 15, "leapMonth": "regular"}
    });
    assert!(time::validate(&bad_lunar_yearly).is_err());

    let bad_lunar_tz = json!({
        "when": {"start": "2025-05-01T09:00:00Z", "end": "2025-05-01T10:00:00Z", "timezone": "UTC"},
        "repeat": {"frequency": "monthly", "day": 15, "leapMonth": "regular"}
    });
    assert!(time::validate(&bad_lunar_tz).is_err());

    let valid_lunar = json!({
        "when": {"start": "2025-05-01T02:00:00Z", "end": "2025-05-01T03:00:00Z", "timezone": "Asia/Ho_Chi_Minh"},
        "repeat": {"frequency": "monthly", "day": 15, "leapMonth": "both"}
    });
    assert!(time::validate(&valid_lunar).is_ok());

    // Clock & working hours
    assert!(time::clock("09:00").is_ok());
    assert!(time::clock("9:00").is_err());
    assert!(time::clock("25:00").is_err());
    assert!(
        time::validate_hours(&json!([{"weekday": 1, "start": "09:00", "end": "17:00"}])).is_ok()
    );
    assert!(
        time::validate_hours(&json!([{"weekday": 1, "start": "17:00", "end": "09:00"}])).is_err()
    );

    // working_windows with dayOff and weekend workingDay override
    let vn = time::zone("Asia/Ho_Chi_Minh").unwrap();
    let hours = json!([
        {"weekday": 1, "start": "08:30", "end": "17:30"},
        {"weekday": 5, "start": "08:30", "end": "17:30"}
    ]);
    let start = time::instant("2026-04-24T00:00:00+07:00").unwrap(); // Friday
    let end = time::instant("2026-04-26T23:00:00+07:00").unwrap(); // Sunday
    let windows = time::working_windows(vn, &hours, start, end, |d| {
        if d == NaiveDate::from_ymd_opt(2026, 4, 24).unwrap() {
            Ok(Some("dayOff".into()))
        } else if d == NaiveDate::from_ymd_opt(2026, 4, 25).unwrap() {
            Ok(Some("workingDay".into()))
        } else {
            Ok(None)
        }
    })
    .unwrap();
    // Friday skipped (dayOff), Saturday uses weekday fallback (workingDay), Sunday empty
    assert_eq!(windows.len(), 1);
    assert_eq!(
        time::local(windows[0].0, vn).date(),
        NaiveDate::from_ymd_opt(2026, 4, 25).unwrap()
    );
}

#[test]
fn time_instances_all_day_until_and_lunar() {
    // Non-repeating event outside and inside window
    let single = json!({
        "when": {"start": "2025-06-01T09:00:00Z", "end": "2025-06-01T10:00:00Z", "timezone": "UTC"}
    });
    let mut seen = 0;
    let before = time::instant("2025-05-01T00:00:00Z").unwrap();
    time::instances(&single, before, |_, _| {
        seen += 1;
        true
    })
    .unwrap();
    assert_eq!(seen, 0);

    let after = time::instant("2025-06-02T00:00:00Z").unwrap();
    time::instances(&single, after, |_, _| {
        seen += 1;
        true
    })
    .unwrap();
    assert_eq!(seen, 1);

    // All-day RRULE with date-only UNTIL
    let all_day_rrule = json!({
        "when": {"startDate": "2025-01-01", "endDate": "2025-01-02", "timezone": "Asia/Ho_Chi_Minh"},
        "repeat": {"rrule": "FREQ=DAILY;UNTIL=20250103"}
    });
    let mut keys = Vec::new();
    time::instances(
        &all_day_rrule,
        time::instant("2025-01-10T00:00:00Z").unwrap(),
        |w, _| {
            keys.push(time::key(&w).unwrap());
            true
        },
    )
    .unwrap();
    assert_eq!(keys, vec!["2025-01-01", "2025-01-02", "2025-01-03"]);

    // Timed RRULE with UTC UNTIL and early stop via visitor returning false
    let timed_until = json!({
        "when": {"start": "2025-01-01T09:00:00Z", "end": "2025-01-01T10:00:00Z", "timezone": "UTC"},
        "repeat": {"rrule": "FREQ=DAILY;UNTIL=20250105T090000Z"}
    });
    let mut count = 0;
    time::instances(
        &timed_until,
        time::instant("2025-01-10T00:00:00Z").unwrap(),
        |_, _| {
            count += 1;
            count < 2
        },
    )
    .unwrap();
    assert_eq!(count, 2);

    // Lunar monthly recurrence with until
    let lunar_monthly = json!({
        "when": {"startDate": "2025-01-01", "endDate": "2025-01-02", "timezone": "Asia/Ho_Chi_Minh"},
        "repeat": {"frequency": "monthly", "day": 15, "leapMonth": "regular", "until": "2025-03-31"}
    });
    let mut lunar_keys = Vec::new();
    time::instances(
        &lunar_monthly,
        time::instant("2025-04-30T00:00:00Z").unwrap(),
        |w, _| {
            lunar_keys.push(time::key(&w).unwrap());
            true
        },
    )
    .unwrap();
    assert!(!lunar_keys.is_empty());
    assert!(lunar_keys.iter().all(|k| k.as_str() <= "2025-03-31"));
}

#[test]
fn ics_serialize_and_parse_round_trip() {
    let timed_body = json!({
        "calendarId": "cal-1",
        "title": "Họp dự án, quý 1; có \\ và xuống dòng\nchi tiết rất dài để kiểm tra gấp dòng trên 75 byte UTF-8 trong tệp iCalendar",
        "location": "Phòng 302, Tầng 3",
        "description": "Ghi chú;\nDòng 2",
        "when": {
            "start": "2025-03-03T02:00:00.000Z",
            "end": "2025-03-03T03:00:00.000Z",
            "timezone": "Asia/Ho_Chi_Minh"
        },
        "kind": "focus",
        "busy": false,
        "reminders": [
            {"channel": "inApp", "minutesBefore": 15},
            {"channel": "email", "minutesBefore": 60}
        ],
        "repeat": {"rrule": "FREQ=WEEKLY;COUNT=10"}
    });
    let moved_replacement = json!({
        "calendarId": "cal-1",
        "title": "Họp dời giờ",
        "when": {
            "start": "2025-03-10T04:00:00.000Z",
            "end": "2025-03-10T05:00:00.000Z",
            "timezone": "Asia/Ho_Chi_Minh"
        },
        "kind": "focus",
        "busy": true,
        "reminders": [{"channel": "inApp", "minutesBefore": 10}]
    });
    let lunar_body = json!({
        "calendarId": "cal-1",
        "title": "Ngày rằm",
        "when": {
            "startDate": "2025-01-14",
            "endDate": "2025-01-15",
            "timezone": "Asia/Ho_Chi_Minh"
        },
        "kind": "event",
        "busy": true,
        "reminders": [],
        "repeat": {"frequency": "monthly", "day": 15, "leapMonth": "regular"}
    });
    let skipped_single = json!({
        "calendarId": "cal-1",
        "title": "Sau mốc dừng",
        "when": {
            "start": "2025-04-01T02:00:00.000Z",
            "end": "2025-04-01T03:00:00.000Z",
            "timezone": "UTC"
        },
        "kind": "event",
        "busy": true,
        "reminders": []
    });

    let exported = ics::serialize(
        &[
            ics::ExportEvent {
                uid: "series-1@vietcalendar".into(),
                sequence: 2,
                body: timed_body,
                stop: Some("2025-03-24T02:00:00.000Z".into()),
                exceptions: vec![
                    json!({"instance_key": "2025-03-10T02:00:00.000Z", "replacement": moved_replacement}),
                    json!({"instance_key": "2025-03-17T02:00:00.000Z", "replacement": Value::Null}),
                ],
            },
            ics::ExportEvent {
                uid: "lunar-1@vietcalendar".into(),
                sequence: 0,
                body: lunar_body,
                stop: Some("2025-05-01".into()),
                exceptions: vec![],
            },
            ics::ExportEvent {
                uid: "skipped-1@vietcalendar".into(),
                sequence: 0,
                body: skipped_single,
                stop: Some("2025-03-01T00:00:00.000Z".into()),
                exceptions: vec![],
            },
        ],
        time::instant("2025-03-01T00:00:00Z").unwrap(),
    )
    .unwrap();

    assert!(exported.contains("RRULE:FREQ=WEEKLY;COUNT=3"));
    assert!(exported.contains("X-VIETCALENDAR-KIND:focus"));
    assert!(exported.contains("TRANSP:TRANSPARENT"));
    assert!(exported.contains("X-VIETCALENDAR-LUNAR;X-VERSION=1:"));
    assert!(!exported.contains("skipped-1@vietcalendar"));

    let mut next_id = 0;
    let imported = ics::parse_import(&exported, "cal-2", "Asia/Ho_Chi_Minh", || {
        next_id += 1;
        format!("gen-{next_id}")
    })
    .unwrap();
    assert_eq!(imported.len(), 2);

    let (uid, body, exceptions) = imported
        .iter()
        .find(|(u, _, _)| u == "series-1@vietcalendar")
        .unwrap();
    assert_eq!(uid, "series-1@vietcalendar");
    assert_eq!(body["kind"], "focus");
    assert_eq!(body["busy"], false);
    assert_eq!(body["reminders"].as_array().unwrap().len(), 2);
    assert_eq!(exceptions.len(), 2);
    assert!(exceptions["2025-03-17T02:00:00.000Z"].is_null());
    assert_eq!(
        exceptions["2025-03-10T02:00:00.000Z"]["title"],
        "Họp dời giờ"
    );
}

#[test]
fn ics_parse_durations_overrides_and_errors() {
    // Valid import with DURATION (date & timed), missing UID, empty SUMMARY, CANCELLED override, ignored alarms
    let sample = "\
BEGIN:VCALENDAR\r\n\
VERSION:2.0\r\n\
BEGIN:VEVENT\r\n\
DTSTART;VALUE=DATE:20250501\r\n\
DURATION:P2D\r\n\
SUMMARY:   \r\n\
BEGIN:VALARM\r\n\
ACTION:DISPLAY\r\n\
END:VALARM\r\n\
BEGIN:VALARM\r\n\
ACTION:DISPLAY\r\n\
TRIGGER;VALUE=DATE-TIME:20250501T000000Z\r\n\
END:VALARM\r\n\
BEGIN:VALARM\r\n\
ACTION:DISPLAY\r\n\
TRIGGER;RELATED=END:-PT15M\r\n\
END:VALARM\r\n\
BEGIN:VALARM\r\n\
ACTION:DISPLAY\r\n\
TRIGGER:-PT1H30M\r\n\
END:VALARM\r\n\
END:VEVENT\r\n\
BEGIN:VEVENT\r\n\
UID:timed-dur\r\n\
DTSTART:20250502T090000Z\r\n\
DURATION:PT45M\r\n\
RRULE:RRULE:FREQ=DAILY;COUNT=3\r\n\
END:VEVENT\r\n\
BEGIN:VEVENT\r\n\
UID:timed-dur\r\n\
RECURRENCE-ID:20250503T090000Z\r\n\
STATUS:CANCELLED\r\n\
END:VEVENT\r\n\
END:VCALENDAR\r\n";

    let mut id = 0;
    let parsed = ics::parse_import(sample, "cal-1", "Asia/Ho_Chi_Minh", || {
        id += 1;
        format!("auto-{id}")
    })
    .unwrap();
    assert_eq!(parsed.len(), 2);
    let (_, date_ev, _) = parsed.iter().find(|(u, _, _)| u == "auto-1").unwrap();
    assert_eq!(date_ev["title"], "(không tiêu đề)");
    assert_eq!(date_ev["when"]["endDate"], "2025-05-03");
    assert_eq!(date_ev["reminders"][0]["minutesBefore"], 90);

    let (_, timed_ev, exc) = parsed.iter().find(|(u, _, _)| u == "timed-dur").unwrap();
    assert_eq!(timed_ev["when"]["end"], "2025-05-02T09:45:00.000Z");
    assert!(exc["2025-05-03T09:00:00.000Z"].is_null());

    // Error paths
    let bad_inputs = [
        "NOT A CALENDAR",
        "BEGIN:VCALENDAR\nMALFORMED_NO_COLON\nEND:VCALENDAR",
        "BEGIN:VCALENDAR\nBEGIN:VEVENT\nBEGIN:VEVENT\nEND:VEVENT\nEND:VEVENT\nEND:VCALENDAR",
        "BEGIN:VCALENDAR\nBEGIN:VEVENT\nEND:VCALENDAR",
        "BEGIN:VCALENDAR\nBEGIN:VEVENT\nSUMMARY:Open",
        "BEGIN:VCALENDAR\nBEGIN:VEVENT\nSUMMARY:NoStart\nEND:VEVENT\nEND:VCALENDAR",
        "BEGIN:VCALENDAR\nBEGIN:VEVENT\nDTSTART;VALUE=DATE:20250230\nEND:VEVENT\nEND:VCALENDAR",
        "BEGIN:VCALENDAR\nBEGIN:VEVENT\nDTSTART:20250501T990000Z\nEND:VEVENT\nEND:VCALENDAR",
        "BEGIN:VCALENDAR\nBEGIN:VEVENT\nDTSTART;VALUE=DATE:20250501\nDTEND:20250502T000000Z\nEND:VEVENT\nEND:VCALENDAR",
        "BEGIN:VCALENDAR\nBEGIN:VEVENT\nDTSTART:20250501T090000Z\nDTEND;VALUE=DATE:20250502\nEND:VEVENT\nEND:VCALENDAR",
        "BEGIN:VCALENDAR\nBEGIN:VEVENT\nDTSTART:20250501T090000Z\nDURATION:P\nEND:VEVENT\nEND:VCALENDAR",
        "BEGIN:VCALENDAR\nBEGIN:VEVENT\nDTSTART;VALUE=DATE:20250501\nX-VIETCALENDAR-LUNAR:{bad}\nEND:VEVENT\nEND:VCALENDAR",
        "BEGIN:VCALENDAR\nBEGIN:VEVENT\nDTSTART;VALUE=DATE:20250501\nX-VIETCALENDAR-LUNAR:{\"frequency\":\"weekly\",\"day\":1,\"leapMonth\":\"regular\"}\nEND:VEVENT\nEND:VCALENDAR",
        "BEGIN:VCALENDAR\nBEGIN:VEVENT\nUID:u1\nDTSTART:20250501T090000Z\nRDATE:20250502T090000Z\nEND:VEVENT\nEND:VCALENDAR",
        "BEGIN:VCALENDAR\nBEGIN:VEVENT\nUID:u1\nDTSTART:20250501T090000Z\nRRULE:FREQ=DAILY\nRRULE:FREQ=WEEKLY\nEND:VEVENT\nEND:VCALENDAR",
        "BEGIN:VCALENDAR\nBEGIN:VEVENT\nUID:u1\nDTSTART:20250501T090000Z\nEND:VEVENT\nBEGIN:VEVENT\nUID:u1\nDTSTART:20250502T090000Z\nEND:VEVENT\nEND:VCALENDAR",
        "BEGIN:VCALENDAR\nBEGIN:VEVENT\nUID:u1\nRECURRENCE-ID:20250501T090000Z\nDTSTART:20250501T100000Z\nEND:VEVENT\nEND:VCALENDAR",
        "BEGIN:VCALENDAR\nBEGIN:VEVENT\nUID:u1\nDTSTART:20250501T090000Z\nEND:VEVENT\nBEGIN:VEVENT\nUID:u1\nRECURRENCE-ID:20250501T090000Z\nDTSTART:20250501T100000Z\nEND:VEVENT\nEND:VCALENDAR",
        "BEGIN:VCALENDAR\nBEGIN:VEVENT\nUID:u1\nDTSTART:20250501T090000Z\nRRULE:FREQ=DAILY;COUNT=2\nEND:VEVENT\nBEGIN:VEVENT\nUID:u1\nRECURRENCE-ID;RANGE=THISANDFUTURE:20250502T090000Z\nDTSTART:20250502T100000Z\nEND:VEVENT\nEND:VCALENDAR",
        "BEGIN:VCALENDAR\nBEGIN:VEVENT\nUID:u1\nDTSTART:20250501T090000Z\nRRULE:FREQ=DAILY;COUNT=2\nEXDATE:20250510T090000Z\nEND:VEVENT\nEND:VCALENDAR",
    ];
    for bad in bad_inputs {
        assert!(
            ics::parse_import(bad, "cal-1", "UTC", || "id".into()).is_err(),
            "Expected error for ICS input: {bad}"
        );
    }
}

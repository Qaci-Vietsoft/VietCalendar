use crate::{
    lunar, time,
    value::{items, text},
};
use serde_json::{Value, json};

fn fixtures() -> Value {
    serde_json::from_str(include_str!("../data/calendar-fixtures.json")).unwrap()
}

// OpenSpec Scenario (lunar-holidays): Hiển thị ngày Tết
#[test]
fn vietnamese_calendar() {
    for row in items(&fixtures()["lunar"]) {
        let date = time::date(text(&row[0])).unwrap();
        let day = lunar::almanac(date, true, true).unwrap();
        for (i, k) in ["lunarYear", "lunarMonth", "lunarDay", "leap"]
            .into_iter()
            .enumerate()
        {
            assert_eq!(day[k], row[i + 1], "{date}");
        }
    }
    let tet = lunar::almanac(time::date("2024-02-10").unwrap(), true, true).unwrap();
    assert_eq!(tet["labels"], json!(["Tết Nguyên đán"]));
    assert_eq!(items(&tet["auspiciousHours"]).len(), 6);
    let undecorated = lunar::almanac(time::date("2024-02-10").unwrap(), false, false).unwrap();
    assert!(undecorated.get("auspiciousHours").is_none());
    assert!(undecorated.get("solarTerm").is_none());
}

fn starts(event: &Value, end: &str) -> Value {
    time::validate(event).unwrap();
    let end = time::date(end)
        .unwrap()
        .and_hms_opt(0, 0, 0)
        .unwrap()
        .and_utc()
        .timestamp_millis();
    let mut starts = Vec::new();
    time::instances(event, end, |w, _| {
        starts.push(time::key(&w).unwrap());
        true
    })
    .unwrap();
    json!(starts)
}

// OpenSpec Scenario (calendar-events): Khai triển chuỗi có giờ qua lần đổi giờ mùa hè
#[test]
fn spring_gap_preserves_count() {
    let fixture = &fixtures()["springGap"];
    assert_eq!(starts(fixture, text(&fixture["end"])), fixture["starts"]);
}

#[test]
fn lunar_leap_policies() {
    for row in items(&fixtures()["leapPolicies"]) {
        let event = json!({
            "when":{"startDate":"2023-01-01","endDate":"2023-01-02","timezone":"Asia/Ho_Chi_Minh"},
            "repeat":{"frequency":"yearly","month":2,"day":1,"leapMonth":row[0]}
        });
        assert_eq!(starts(&event, "2024-01-01"), row[1]);
    }
}

#[test]
fn rrule_monthly_ordinal_and_until() {
    let event = json!({
        "when":{"start":"2024-01-01T16:00:00.123Z","end":"2024-01-01T17:00:00.123Z","timezone":"America/New_York"},
        "repeat":{"rrule":"FREQ=MONTHLY;BYDAY=-1MO;UNTIL=20240429"}
    });
    assert_eq!(
        starts(&event, "2025-01-01"),
        json!([
            "2024-01-29T16:00:00.123Z",
            "2024-02-26T16:00:00.123Z",
            "2024-03-25T15:00:00.123Z",
            "2024-04-29T15:00:00.123Z"
        ])
    );
}

#[test]
fn solar_rule_edge_cases() {
    for row in items(&fixtures()["solarRules"]) {
        let event = json!({
            "when":{"startDate":"2024-01-01","endDate":"2024-01-02","timezone":"UTC"},
            "repeat":{"rrule":row[0]}
        });
        assert_eq!(starts(&event, "2026-01-01"), row[1], "{}", row[0]);
    }
}

// OpenSpec Scenario (lunar-holidays): Retrieve Can Chi for a date
#[test]
fn can_chi_almanac_and_2026_2030_reference() {
    let ref_data: Value =
        serde_json::from_str(include_str!("../data/lunar-reference-2026-2030.json")).unwrap();

    // Verify 2024 Tet Can Chi as a known historical baseline (triple Giáp Thìn / Bính Dần / Giáp Thìn)
    let tet_2024 = lunar::almanac(time::date("2024-02-10").unwrap(), true, true).unwrap();
    assert_eq!(tet_2024["canChiYear"], "Giáp Thìn");
    assert_eq!(tet_2024["canChiMonth"], "Bính Dần");
    assert_eq!(tet_2024["canChiDay"], "Giáp Thìn");

    // Verify 1900 and 2099 boundary dates produce valid Can Chi
    let start_bound = lunar::almanac(time::date("1900-01-01").unwrap(), false, false).unwrap();
    assert!(
        start_bound["canChiYear"]
            .as_str()
            .is_some_and(|s| !s.is_empty())
    );
    assert!(
        start_bound["canChiMonth"]
            .as_str()
            .is_some_and(|s| !s.is_empty())
    );
    assert!(
        start_bound["canChiDay"]
            .as_str()
            .is_some_and(|s| !s.is_empty())
    );
    let end_bound = lunar::almanac(time::date("2099-12-31").unwrap(), false, false).unwrap();
    assert!(
        end_bound["canChiYear"]
            .as_str()
            .is_some_and(|s| !s.is_empty())
    );
    assert!(
        end_bound["canChiMonth"]
            .as_str()
            .is_some_and(|s| !s.is_empty())
    );
    assert!(
        end_bound["canChiDay"]
            .as_str()
            .is_some_and(|s| !s.is_empty())
    );

    // Verify all 5 Tet dates (2026-2030, including UTC+7 Tet 2030-02-02)
    for row in items(&ref_data["tet"]) {
        let date = time::date(text(&row["date"])).unwrap();
        let day = lunar::almanac(date, true, true).unwrap();
        assert_eq!(day["lunarYear"], row["year"], "Tet year {date}");
        assert_eq!(day["lunarMonth"], 1, "Tet month {date}");
        assert_eq!(day["lunarDay"], 1, "Tet day {date}");
        assert_eq!(day["leap"], false, "Tet leap {date}");
        assert_eq!(
            day["canChiYear"], row["canChiYear"],
            "Tet canChiYear {date}"
        );
        assert_eq!(
            day["canChiMonth"], row["canChiMonth"],
            "Tet canChiMonth {date}"
        );
        assert_eq!(day["canChiDay"], row["canChiDay"], "Tet canChiDay {date}");
        assert!(
            items(&day["labels"])
                .iter()
                .any(|l| l.as_str() == Some("Tết Nguyên đán")),
            "Missing Tet label on {date}"
        );
    }

    // Verify leap months in 2026-2030 (only 2028 leap month 5)
    for row in items(&ref_data["leapMonths"]) {
        let year = row["lunarYear"].as_i64().unwrap() as i32;
        let month = row["lunarMonth"].as_i64().unwrap() as i32;
        assert!(lunar::has_leap_month(year, month));
        let start = time::date(text(&row["startDate"])).unwrap();
        let day = lunar::almanac(start, false, false).unwrap();
        assert_eq!(day["lunarYear"], year);
        assert_eq!(day["lunarMonth"], month);
        assert_eq!(day["lunarDay"], 1);
        assert_eq!(day["leap"], true);
        assert_eq!(
            lunar::lunar_month_days(start).unwrap(),
            row["days"].as_i64().unwrap() as i32
        );
    }
    for year in [2026, 2027, 2029, 2030] {
        for month in 1..=12 {
            assert!(
                !lunar::has_leap_month(year, month),
                "Unexpected leap month {year}-{month}"
            );
        }
    }

    // Verify all 61 lunar month starts (2026-2030), month lengths, and Can Chi
    let month_starts = items(&ref_data["monthStarts"]);
    assert_eq!(month_starts.len(), 61);
    for row in month_starts {
        let date = time::date(text(&row["date"])).unwrap();
        let day = lunar::almanac(date, false, false).unwrap();
        assert_eq!(day["lunarYear"], row["lunarYear"], "{date}");
        assert_eq!(day["lunarMonth"], row["lunarMonth"], "{date}");
        assert_eq!(day["lunarDay"], row["lunarDay"], "{date}");
        assert_eq!(day["leap"], row["leap"], "{date}");
        assert_eq!(day["canChiYear"], row["canChiYear"], "{date}");
        assert_eq!(day["canChiMonth"], row["canChiMonth"], "{date}");
        assert_eq!(day["canChiDay"], row["canChiDay"], "{date}");
        let expected_days = row["days"].as_i64().unwrap() as i32;
        assert_eq!(
            lunar::lunar_month_days(date).unwrap(),
            expected_days,
            "{date}"
        );
        // Previous civil day must be the last day of the preceding lunar month (29 or 30)
        let prev = date.pred_opt().unwrap();
        let prev_lunar = lunar::solar_to_lunar(prev).unwrap();
        assert!(prev_lunar.day == 29 || prev_lunar.day == 30, "{prev}");
    }

    // Verify major solar terms in 2026-2030
    for row in items(&ref_data["solarTerms"]) {
        let date = time::date(text(&row["date"])).unwrap();
        let day = lunar::almanac(date, true, false).unwrap();
        assert_eq!(day["solarTerm"], row["solarTerm"], "{date}");
    }
}

// OpenSpec Scenario (lunar-holidays): Lunar day 30 with clamp_last_day in a 29-day month
#[test]
fn lunar_short_month_policies() {
    // 2026 lunar month 2 starts 2026-03-19 and has 29 days (day 29 = 2026-04-16).
    let yearly_clamp = json!({
        "when":{"startDate":"2026-01-01","endDate":"2026-01-02","timezone":"Asia/Ho_Chi_Minh"},
        "repeat":{"frequency":"yearly","month":2,"day":30,"leapMonth":"regular","shortMonth":"clamp_last_day"}
    });
    assert_eq!(starts(&yearly_clamp, "2027-01-01"), json!(["2026-04-16"]));

    // Explicit skip omits the 29-day month.
    let yearly_skip = json!({
        "when":{"startDate":"2026-01-01","endDate":"2026-01-02","timezone":"Asia/Ho_Chi_Minh"},
        "repeat":{"frequency":"yearly","month":2,"day":30,"leapMonth":"regular","shortMonth":"skip"}
    });
    assert_eq!(starts(&yearly_skip, "2027-01-01"), json!([]));

    // Default (omitted shortMonth) behaves as skip for backward compatibility.
    let yearly_default = json!({
        "when":{"startDate":"2026-01-01","endDate":"2026-01-02","timezone":"Asia/Ho_Chi_Minh"},
        "repeat":{"frequency":"yearly","month":2,"day":30,"leapMonth":"regular"}
    });
    assert_eq!(starts(&yearly_default, "2027-01-01"), json!([]));

    // Monthly day 30 across 2026 lunar months 1 (30d -> 03-18), 2 (29d -> 04-16), 3 (30d -> 05-16).
    let monthly_clamp = json!({
        "when":{"startDate":"2026-02-17","endDate":"2026-02-18","timezone":"Asia/Ho_Chi_Minh"},
        "repeat":{"frequency":"monthly","day":30,"leapMonth":"regular","shortMonth":"clamp_last_day"}
    });
    assert_eq!(
        starts(&monthly_clamp, "2026-05-20"),
        json!(["2026-03-18", "2026-04-16", "2026-05-16"])
    );

    let monthly_skip = json!({
        "when":{"startDate":"2026-02-17","endDate":"2026-02-18","timezone":"Asia/Ho_Chi_Minh"},
        "repeat":{"frequency":"monthly","day":30,"leapMonth":"regular","shortMonth":"skip"}
    });
    assert_eq!(
        starts(&monthly_skip, "2026-05-20"),
        json!(["2026-03-18", "2026-05-16"])
    );

    // Invalid shortMonth value is rejected by validate.
    let invalid = json!({
        "when":{"startDate":"2026-01-01","endDate":"2026-01-02","timezone":"Asia/Ho_Chi_Minh"},
        "repeat":{"frequency":"yearly","month":2,"day":30,"leapMonth":"regular","shortMonth":"bogus"}
    });
    assert!(time::validate(&invalid).is_err());
}

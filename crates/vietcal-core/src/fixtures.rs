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

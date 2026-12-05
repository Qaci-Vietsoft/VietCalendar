use crate::db::{Result, error};
use chrono::{Datelike, NaiveDate};
use serde::Deserialize;
use serde_json::{Value, json};
use std::sync::LazyLock;

#[derive(Deserialize)]
struct Ephemeris {
    moons: Vec<(i32, u8, bool)>,
    terms: Vec<(i32, usize)>,
}

struct Month {
    start: i32,
    year: i32,
    number: i32,
    leap: bool,
}

static EPHEMERIS: LazyLock<Ephemeris> =
    LazyLock::new(|| serde_json::from_str(include_str!("../data/ephemeris.json")).unwrap());

static MONTHS: LazyLock<Vec<Month>> = LazyLock::new(|| {
    let moons = &EPHEMERIS.moons;
    let mut boundaries = moons
        .iter()
        .enumerate()
        .filter_map(|(i, &(_, _, marker))| marker.then_some(i));
    let mut first = boundaries.next().unwrap();
    let mut months = Vec::new();
    for (i, last) in boundaries.enumerate() {
        let mut year = 1898 + i as i32;
        let mut number = 11;
        let mut used = false;
        for index in first..last {
            let leap = index > first
                && last - first == 13
                && !used
                && moons[index].1 == moons[index + 1].1;
            if leap {
                used = true;
            } else if index > first {
                number = number % 12 + 1;
                if number == 1 {
                    year += 1;
                }
            }
            months.push(Month {
                start: moons[index].0,
                year,
                number,
                leap,
            });
        }
        first = last;
    }
    months
});

pub struct Lunar {
    pub year: i32,
    pub month: i32,
    pub day: i32,
    pub leap: bool,
}

fn day_number(date: NaiveDate) -> i32 {
    date.num_days_from_ce() - 719163
}

pub fn solar_to_lunar(date: NaiveDate) -> Result<Lunar> {
    if !(1900..2100).contains(&date.year()) {
        return Err(error(422, "Unsupported Vietnamese civil date"));
    }
    let n = day_number(date);
    let m = &MONTHS[MONTHS.partition_point(|m| m.start <= n) - 1];
    Ok(Lunar {
        year: m.year,
        month: m.number,
        day: n - m.start + 1,
        leap: m.leap,
    })
}

pub fn almanac(date: NaiveDate, show_terms: bool, show_auspicious: bool) -> Result<Value> {
    let lunar = solar_to_lunar(date)?;
    let mut labels = Vec::new();
    match (date.month(), date.day()) {
        (1, 1) => labels.push("Tết Dương lịch"),
        (4, 30) => labels.push("Ngày Giải phóng miền Nam"),
        (5, 1) => labels.push("Ngày Quốc tế Lao động"),
        (9, 2) => labels.push("Quốc khánh"),
        _ => {}
    }
    if !lunar.leap {
        match (lunar.month, lunar.day) {
            (1, 1..=3) => labels.push("Tết Nguyên đán"),
            (3, 10) => labels.push("Giỗ Tổ Hùng Vương"),
            (8, 15) => labels.push("Tết Trung thu"),
            _ => {}
        }
    }
    let mut result = json!({"date": date.to_string(), "lunarDay": lunar.day, "lunarMonth": lunar.month,
        "lunarYear": lunar.year, "leap": lunar.leap, "labels": labels});
    let n = day_number(date);
    if show_terms {
        let terms = [
            "Xuân phân",
            "Thanh minh",
            "Cốc vũ",
            "Lập hạ",
            "Tiểu mãn",
            "Mang chủng",
            "Hạ chí",
            "Tiểu thử",
            "Đại thử",
            "Lập thu",
            "Xử thử",
            "Bạch lộ",
            "Thu phân",
            "Hàn lộ",
            "Sương giáng",
            "Lập đông",
            "Tiểu tuyết",
            "Đại tuyết",
            "Đông chí",
            "Tiểu hàn",
            "Đại hàn",
            "Lập xuân",
            "Vũ thủy",
            "Kinh trập",
        ];
        let table = &EPHEMERIS.terms;
        result["solarTerm"] = json!(terms[table[table.partition_point(|t| t.0 <= n) - 1].1]);
    }
    if show_auspicious {
        let branches = [
            "Tý", "Sửu", "Dần", "Mão", "Thìn", "Tỵ", "Ngọ", "Mùi", "Thân", "Dậu", "Tuất", "Hợi",
        ];
        let masks = [
            "110100101100",
            "001101001011",
            "110011010010",
            "101100110100",
            "001011001101",
            "010010110011",
        ];
        let branch = (n + 2440589) % 12;
        result["auspiciousDay"] =
            json!([0, 1, 4, 7].contains(&(branch - 2 * (lunar.month - 1)).rem_euclid(12)));
        result["auspiciousHours"] = json!(
            branches
                .into_iter()
                .zip(masks[branch as usize % 6].bytes())
                .filter_map(|(h, b)| (b == b'1').then_some(h))
                .collect::<Vec<_>>()
        );
    }
    Ok(result)
}

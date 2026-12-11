use crate::{Result, error};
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

pub const STEMS: [&str; 10] = [
    "Giáp", "Ất", "Bính", "Đinh", "Mậu", "Kỷ", "Canh", "Tân", "Nhâm", "Quý",
];

pub const BRANCHES: [&str; 12] = [
    "Tý", "Sửu", "Dần", "Mão", "Thìn", "Tỵ", "Ngọ", "Mùi", "Thân", "Dậu", "Tuất", "Hợi",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Lunar {
    pub year: i32,
    pub month: i32,
    pub day: i32,
    pub leap: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CanChi {
    pub year: String,
    pub month: String,
    pub day: String,
}

fn format_can_chi(stem: i32, branch: i32) -> String {
    format!(
        "{} {}",
        STEMS[stem.rem_euclid(10) as usize],
        BRANCHES[branch.rem_euclid(12) as usize]
    )
}

pub fn can_chi_year(lunar_year: i32) -> String {
    format_can_chi(lunar_year + 6, lunar_year + 8)
}

pub fn can_chi_month(lunar_year: i32, lunar_month: i32) -> String {
    format_can_chi(lunar_year * 12 + lunar_month + 3, lunar_month + 1)
}

pub fn can_chi_day(date: NaiveDate) -> String {
    let jd = day_number(date) + 2_440_588;
    format_can_chi(jd + 9, jd + 1)
}

pub fn can_chi(date: NaiveDate) -> Result<CanChi> {
    let lunar = solar_to_lunar(date)?;
    Ok(CanChi {
        year: can_chi_year(lunar.year),
        month: can_chi_month(lunar.year, lunar.month),
        day: can_chi_day(date),
    })
}

fn day_number(date: NaiveDate) -> i32 {
    date.num_days_from_ce() - 719163
}

pub fn solar_to_lunar(date: NaiveDate) -> Result<Lunar> {
    if !(1900..2100).contains(&date.year()) {
        return Err(error("Unsupported Vietnamese civil date"));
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

/// Number of days (29 or 30) in the Vietnamese lunar month containing `date`.
pub fn lunar_month_days(date: NaiveDate) -> Result<i32> {
    if !(1900..2100).contains(&date.year()) {
        return Err(error("Unsupported Vietnamese civil date"));
    }
    let n = day_number(date);
    let idx = MONTHS.partition_point(|m| m.start <= n) - 1;
    let length = MONTHS
        .get(idx + 1)
        .map(|next| next.start - MONTHS[idx].start)
        .unwrap_or(30);
    Ok(length)
}

/// Whether `lunar_year` has a leap month with number `lunar_month`.
pub fn has_leap_month(lunar_year: i32, lunar_month: i32) -> bool {
    MONTHS
        .iter()
        .any(|m| m.year == lunar_year && m.number == lunar_month && m.leap)
}

pub fn almanac(date: NaiveDate, show_terms: bool, show_auspicious: bool) -> Result<Value> {
    let lunar = solar_to_lunar(date)?;
    let labels = crate::holidays::labels(date, &lunar);
    let mut result = json!({
        "date": date.to_string(),
        "lunarDay": lunar.day,
        "lunarMonth": lunar.month,
        "lunarYear": lunar.year,
        "leap": lunar.leap,
        "canChiYear": can_chi_year(lunar.year),
        "canChiMonth": can_chi_month(lunar.year, lunar.month),
        "canChiDay": can_chi_day(date),
        "labels": labels
    });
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
        let masks = [
            "110100101100",
            "001101001011",
            "110011010010",
            "101100110100",
            "001011001101",
            "010010110011",
        ];
        let branch = (n + 2_440_589).rem_euclid(12);
        result["auspiciousDay"] =
            json!([0, 1, 4, 7].contains(&(branch - 2 * (lunar.month - 1)).rem_euclid(12)));
        result["auspiciousHours"] = json!(
            BRANCHES
                .into_iter()
                .zip(masks[branch as usize % 6].bytes())
                .filter_map(|(h, b)| (b == b'1').then_some(h))
                .collect::<Vec<_>>()
        );
    }
    Ok(result)
}

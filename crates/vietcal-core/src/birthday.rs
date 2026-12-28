//! Contact birthdays: validation, the civil days they fall on and their titles.

use crate::{Result, lunar};
use chrono::{Datelike, NaiveDate};

/// A validated solar or lunar (âm lịch) birthday.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Birthday {
    pub month: i32,
    pub day: i32,
    pub year: Option<i32>,
    pub lunar: bool,
    pub leap_month: bool,
}

fn solar_month_days(year: Option<i64>, month: i64) -> i64 {
    match month {
        2 => match year {
            Some(y) if (y % 4 == 0 && y % 100 != 0) || y % 400 == 0 => 29,
            Some(_) => 28,
            None => 29,
        },
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

/// Checks the stored fields; `None` when the contact has no birthday.
pub fn parse(
    month: Option<i64>,
    day: Option<i64>,
    year: Option<i64>,
    calendar: Option<&str>,
    leap: Option<bool>,
) -> std::result::Result<Option<Birthday>, &'static str> {
    let (month, day) = match (month, day) {
        (None, None) if year.is_none() && calendar.is_none() && leap != Some(true) => {
            return Ok(None);
        }
        (Some(month), Some(day)) => (month, day),
        _ => return Err("Birthday month and day required"),
    };
    if !(1..=12).contains(&month) {
        return Err("Invalid birthday month");
    }
    if year.is_some_and(|y| !(1900..=2099).contains(&y)) {
        return Err("Invalid birthday year");
    }
    let leap_month = leap.unwrap_or(false);
    let lunar = match calendar.unwrap_or("solar") {
        "solar" => {
            if leap_month {
                return Err("Solar birthday cannot be a leap month");
            }
            if !(1..=solar_month_days(year, month)).contains(&day) {
                return Err("Invalid solar birthday");
            }
            false
        }
        "lunar" => {
            if !(1..=30).contains(&day) {
                return Err("Invalid lunar birthday");
            }
            true
        }
        _ => return Err("Invalid birthday calendar"),
    };
    Ok(Some(Birthday {
        month: month as i32,
        day: day as i32,
        year: year.map(|y| y as i32),
        lunar,
        leap_month,
    }))
}

/// The birthdays falling on `date`, as `(index, title)`. Short months use the last day; a
/// leap-month birthday uses the regular month in years without that leap month.
pub fn on_day<'a>(
    date: NaiveDate,
    people: impl IntoIterator<Item = (&'a str, Birthday)>,
) -> Result<Vec<(usize, String)>> {
    let l = lunar::solar_to_lunar(date)?;
    let lunar_days = lunar::lunar_month_days(date)?;
    let mut found = Vec::new();
    for (index, (name, b)) in people.into_iter().enumerate() {
        let matched = if b.lunar {
            let leap_matches = if b.leap_month && lunar::has_leap_month(l.year, b.month) {
                l.leap
            } else {
                !l.leap
            };
            l.month == b.month && l.day == b.day.min(lunar_days) && leap_matches
        } else {
            let max = solar_month_days(Some(i64::from(date.year())), i64::from(b.month));
            date.month() as i32 == b.month && i64::from(date.day()) == i64::from(b.day).min(max)
        };
        if matched {
            let age = b
                .year
                .map(|y| if b.lunar { l.year } else { date.year() } - y);
            found.push((index, title(name, b, age)));
        }
    }
    Ok(found)
}

pub fn title(name: &str, b: Birthday, age: Option<i32>) -> String {
    let mut notes = Vec::new();
    if let Some(age) = age.filter(|&a| a > 0) {
        notes.push(format!("{age} tuổi"));
    }
    if b.lunar {
        let leap = if b.leap_month { "N" } else { "" };
        notes.push(format!("{}/{}{leap} âm lịch", b.day, b.month));
    }
    if notes.is_empty() {
        format!("Sinh nhật {name}")
    } else {
        format!("Sinh nhật {name} ({})", notes.join(" · "))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn birthday(month: i64, day: i64, calendar: &str) -> Birthday {
        parse(Some(month), Some(day), None, Some(calendar), None)
            .unwrap()
            .unwrap()
    }

    #[test]
    fn titles_match_the_server() {
        assert_eq!(
            title("Minh", birthday(5, 10, "solar"), Some(30)),
            "Sinh nhật Minh (30 tuổi)"
        );
        assert_eq!(
            title("Minh", birthday(5, 10, "solar"), None),
            "Sinh nhật Minh"
        );
        let leap = parse(Some(5), Some(1), None, Some("lunar"), Some(true))
            .unwrap()
            .unwrap();
        assert_eq!(
            title("Lan", leap, Some(28)),
            "Sinh nhật Lan (28 tuổi · 1/5N âm lịch)"
        );
        assert_eq!(
            title("Lan", birthday(8, 15, "lunar"), None),
            "Sinh nhật Lan (15/8 âm lịch)"
        );
    }

    #[test]
    fn short_months_use_the_last_day_every_year() {
        let leapling = birthday(2, 29, "solar");
        let found = |date: &str| {
            !on_day(date.parse().unwrap(), [("A", leapling)])
                .unwrap()
                .is_empty()
        };
        assert!(found("2027-02-28"));
        assert!(found("2028-02-29"));
        assert!(!found("2028-02-28"));
    }

    #[test]
    fn invalid_birthdays_are_rejected() {
        assert_eq!(parse(None, None, None, None, None), Ok(None));
        assert!(parse(Some(8), None, None, None, None).is_err());
        assert!(parse(Some(2), Some(29), Some(2025), Some("solar"), None).is_err());
        assert!(parse(Some(8), Some(31), None, Some("lunar"), None).is_err());
        assert!(parse(Some(8), Some(15), None, Some("solar"), Some(true)).is_err());
    }
}

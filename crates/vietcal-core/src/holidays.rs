//! Vietnamese holiday labels and per-date adjustments.

use crate::{
    Result,
    lunar::{self, Lunar},
};
use chrono::{Datelike, NaiveDate};
use serde_json::{Value, json};

pub fn labels(date: NaiveDate, lunar: &Lunar) -> Vec<&'static str> {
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
    labels
}

pub fn day_type(date: NaiveDate, adjustment: Option<&str>) -> Result<Option<String>> {
    if let Some(kind) = adjustment {
        return Ok(Some(kind.to_owned()));
    }
    let lunar = lunar::solar_to_lunar(date)?;
    Ok((!labels(date, &lunar).is_empty()).then(|| "dayOff".into()))
}

pub fn almanac(
    date: NaiveDate,
    show_terms: bool,
    show_auspicious: bool,
    adjustment_label: Option<&str>,
) -> Result<Value> {
    let mut info = lunar::almanac(date, show_terms, show_auspicious)?;
    if let Some(label) = adjustment_label {
        info["labels"].as_array_mut().unwrap().push(json!(label));
    }
    Ok(info)
}

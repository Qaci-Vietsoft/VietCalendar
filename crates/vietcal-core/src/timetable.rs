//! Academic timetable paste/file parser and weekly recurring event builder.
//!
//! Supported delimited formats: CSV (`,`), TSV (`\t`), and semicolon-separated (`;`).
//! Columns (header row optional; auto-detected in Vietnamese or English):
//!   1. `Môn học` / `Subject` / `Title` (required)
//!   2. `Thứ` / `Weekday` / `Day` (required: `T2`..`T7`, `CN`, `Thứ 2`..`Thứ 7`, `Chủ nhật`, `2`..`8`, `Mon`/`MO`..`Sun`/`SU`)
//!   3. `Bắt đầu` / `Start` (required: `HH:MM` or `H:MM`)
//!   4. `Kết thúc` / `End` (required: `HH:MM` or `H:MM`, must be after start)
//!   5. `Từ ngày` / `Term Start` / `Start Date` (optional if default term start provided: `YYYY-MM-DD` or `DD/MM/YYYY`)
//!   6. `Đến ngày` / `Term End` / `End Date` (optional if default term end provided: `YYYY-MM-DD` or `DD/MM/YYYY`)
//!   7. `Phòng` / `Location` / `Room` (optional)
//!   8. `Ghi chú` / `Notes` / `Description` (optional)

use crate::{Result, error, time};
use chrono::{Datelike, Duration, NaiveDate, NaiveTime, TimeZone, Utc, Weekday};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TimetableEntry {
    pub row_number: usize,
    pub subject: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub weekday: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub weekday_label: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub start_time: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub end_time: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub term_start: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub term_end: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub location: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub notes: Option<String>,
    pub errors: Vec<String>,
    pub valid: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TimetablePreview {
    pub entries: Vec<TimetableEntry>,
    pub valid_count: usize,
    pub invalid_count: usize,
}

#[derive(Debug, Clone, Copy)]
struct ColumnMap {
    subject: Option<usize>,
    weekday: Option<usize>,
    start: Option<usize>,
    end: Option<usize>,
    term_start: Option<usize>,
    term_end: Option<usize>,
    location: Option<usize>,
    notes: Option<usize>,
}

impl Default for ColumnMap {
    fn default() -> Self {
        Self {
            subject: Some(0),
            weekday: Some(1),
            start: Some(2),
            end: Some(3),
            term_start: Some(4),
            term_end: Some(5),
            location: Some(6),
            notes: Some(7),
        }
    }
}

fn detect_delimiter(line: &str) -> char {
    let tabs = line.matches('\t').count();
    let commas = line.matches(',').count();
    let semis = line.matches(';').count();
    if tabs >= commas && tabs >= semis && tabs > 0 {
        '\t'
    } else if semis > commas {
        ';'
    } else {
        ','
    }
}

fn split_delimited_line(line: &str, delim: char) -> Vec<String> {
    let mut fields = Vec::new();
    let mut current = String::new();
    let mut in_quotes = false;
    let mut chars = line.chars().peekable();
    while let Some(ch) = chars.next() {
        if in_quotes {
            if ch == '"' {
                if chars.peek() == Some(&'"') {
                    chars.next();
                    current.push('"');
                } else {
                    in_quotes = false;
                }
            } else {
                current.push(ch);
            }
        } else if ch == '"' && current.trim().is_empty() {
            current.clear();
            in_quotes = true;
        } else if ch == delim {
            fields.push(current.trim().to_string());
            current.clear();
        } else {
            current.push(ch);
        }
    }
    fields.push(current.trim().to_string());
    fields
}

fn fold_header(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    for ch in raw.trim().trim_start_matches('\u{feff}').chars() {
        let lower = match ch {
            'à' | 'á' | 'ả' | 'ã' | 'ạ' | 'ă' | 'ằ' | 'ắ' | 'ẳ' | 'ẵ' | 'ặ' | 'â' | 'ầ' | 'ấ'
            | 'ẩ' | 'ẫ' | 'ậ' | 'À' | 'Á' | 'Ả' | 'Ã' | 'Ạ' | 'Ă' | 'Ằ' | 'Ắ' | 'Ẳ' | 'Ẵ' | 'Ặ'
            | 'Â' | 'Ầ' | 'Ấ' | 'Ẩ' | 'Ẫ' | 'Ậ' => 'a',
            'è' | 'é' | 'ẻ' | 'ẽ' | 'ẹ' | 'ê' | 'ề' | 'ế' | 'ể' | 'ễ' | 'ệ' | 'È' | 'É' | 'Ẻ'
            | 'Ẽ' | 'Ẹ' | 'Ê' | 'Ề' | 'Ế' | 'Ể' | 'Ễ' | 'Ệ' => 'e',
            'ì' | 'í' | 'ỉ' | 'ĩ' | 'ị' | 'Ì' | 'Í' | 'Ỉ' | 'Ĩ' | 'Ị' => 'i',
            'ò' | 'ó' | 'ỏ' | 'õ' | 'ọ' | 'ô' | 'ồ' | 'ố' | 'ổ' | 'ỗ' | 'ộ' | 'ơ' | 'ờ' | 'ớ'
            | 'ở' | 'ỡ' | 'ợ' | 'Ò' | 'Ó' | 'Ỏ' | 'Õ' | 'Ọ' | 'Ô' | 'Ồ' | 'Ố' | 'Ổ' | 'Ỗ' | 'Ộ'
            | 'Ơ' | 'Ờ' | 'Ớ' | 'Ở' | 'Ỡ' | 'Ợ' => 'o',
            'ù' | 'ú' | 'ủ' | 'ũ' | 'ụ' | 'ư' | 'ừ' | 'ứ' | 'ử' | 'ữ' | 'ự' | 'Ù' | 'Ú' | 'Ủ'
            | 'Ũ' | 'Ụ' | 'Ư' | 'Ừ' | 'Ứ' | 'Ử' | 'Ữ' | 'Ự' => 'u',
            'ỳ' | 'ý' | 'ỷ' | 'ỹ' | 'ỵ' | 'Ỳ' | 'Ý' | 'Ỷ' | 'Ỹ' | 'Ỵ' => 'y',
            'đ' | 'Đ' => 'd',
            c if c.is_ascii_alphanumeric() => c.to_ascii_lowercase(),
            '_' | '-' | ' ' => ' ',
            _ => continue,
        };
        out.push(lower);
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn try_parse_header(cols: &[String]) -> Option<ColumnMap> {
    let mut map = ColumnMap {
        subject: None,
        weekday: None,
        start: None,
        end: None,
        term_start: None,
        term_end: None,
        location: None,
        notes: None,
    };
    let mut matched = 0usize;
    for (idx, col) in cols.iter().enumerate() {
        let key = fold_header(col);
        match key.as_str() {
            "mon hoc" | "mon" | "hoc phan" | "ten mon" | "subject" | "course" | "class"
            | "title" => {
                map.subject = Some(idx);
                matched += 1;
            }
            "thu" | "ngay trong tuan" | "weekday" | "day" | "day of week" => {
                map.weekday = Some(idx);
                matched += 1;
            }
            "bat dau" | "gio bat dau" | "start" | "start time" | "from" => {
                map.start = Some(idx);
                matched += 1;
            }
            "ket thuc" | "gio ket thuc" | "end" | "end time" | "to" => {
                map.end = Some(idx);
                matched += 1;
            }
            "tu ngay" | "ngay bat dau" | "bat dau hoc ky" | "term start" | "start date" => {
                map.term_start = Some(idx);
                matched += 1;
            }
            "den ngay" | "ngay ket thuc" | "ket thuc hoc ky" | "term end" | "end date" => {
                map.term_end = Some(idx);
                matched += 1;
            }
            "phong" | "phong hoc" | "dia diem" | "room" | "location" => {
                map.location = Some(idx);
                matched += 1;
            }
            "ghi chu" | "mo ta" | "notes" | "note" | "description" => {
                map.notes = Some(idx);
                matched += 1;
            }
            _ => {}
        }
    }
    (matched >= 2).then_some(map)
}

fn parse_weekday(raw: &str) -> Option<(Weekday, &'static str, &'static str)> {
    let key = fold_header(raw);
    match key.as_str() {
        "2" | "t2" | "thu 2" | "thu hai" | "mon" | "monday" | "mo" => {
            Some((Weekday::Mon, "MO", "Thứ 2"))
        }
        "3" | "t3" | "thu 3" | "thu ba" | "tue" | "tuesday" | "tu" => {
            Some((Weekday::Tue, "TU", "Thứ 3"))
        }
        "4" | "t4" | "thu 4" | "thu tu" | "wed" | "wednesday" | "we" => {
            Some((Weekday::Wed, "WE", "Thứ 4"))
        }
        "5" | "t5" | "thu 5" | "thu nam" | "thu" | "thursday" | "th" => {
            Some((Weekday::Thu, "TH", "Thứ 5"))
        }
        "6" | "t6" | "thu 6" | "thu sau" | "fri" | "friday" | "fr" => {
            Some((Weekday::Fri, "FR", "Thứ 6"))
        }
        "7" | "t7" | "thu 7" | "thu bay" | "sat" | "saturday" | "sa" => {
            Some((Weekday::Sat, "SA", "Thứ 7"))
        }
        "8" | "cn" | "chu nhat" | "sun" | "sunday" | "su" => Some((Weekday::Sun, "SU", "Chủ nhật")),
        _ => None,
    }
}

fn weekday_from_code(code: &str) -> Option<Weekday> {
    match code {
        "MO" => Some(Weekday::Mon),
        "TU" => Some(Weekday::Tue),
        "WE" => Some(Weekday::Wed),
        "TH" => Some(Weekday::Thu),
        "FR" => Some(Weekday::Fri),
        "SA" => Some(Weekday::Sat),
        "SU" => Some(Weekday::Sun),
        _ => None,
    }
}

fn parse_time_hm(raw: &str) -> Option<NaiveTime> {
    let s = raw.trim().replace(['h', 'H'], ":");
    let (h, m) = s.split_once(':')?;
    let hour: u32 = h.trim().parse().ok()?;
    let minute: u32 = m.trim().parse().ok()?;
    NaiveTime::from_hms_opt(hour, minute, 0)
}

pub fn parse_date_flex(raw: &str) -> Option<NaiveDate> {
    let s = raw.trim();
    if s.is_empty() {
        return None;
    }
    NaiveDate::parse_from_str(s, "%Y-%m-%d")
        .or_else(|_| NaiveDate::parse_from_str(s, "%d/%m/%Y"))
        .or_else(|_| NaiveDate::parse_from_str(s, "%d-%m-%Y"))
        .ok()
}

fn first_occurrence_date(start: NaiveDate, end: NaiveDate, weekday: Weekday) -> Option<NaiveDate> {
    let offset = (weekday.num_days_from_monday() as i64
        - start.weekday().num_days_from_monday() as i64)
        .rem_euclid(7);
    let first = start + Duration::days(offset);
    (first <= end).then_some(first)
}

/// Parses pasted or file-loaded academic timetable text and returns a preview with per-row errors.
pub fn parse_timetable(
    input: &str,
    default_term_start: Option<NaiveDate>,
    default_term_end: Option<NaiveDate>,
) -> TimetablePreview {
    let lines: Vec<(usize, &str)> = input
        .lines()
        .enumerate()
        .map(|(i, l)| (i + 1, l.trim()))
        .filter(|(_, l)| !l.is_empty() && !l.starts_with('#'))
        .collect();

    if lines.is_empty() {
        return TimetablePreview {
            entries: Vec::new(),
            valid_count: 0,
            invalid_count: 0,
        };
    }

    let delim = detect_delimiter(lines[0].1);
    let first_cols = split_delimited_line(lines[0].1, delim);
    let (col_map, start_idx) = match try_parse_header(&first_cols) {
        Some(map) => (map, 1),
        None => (ColumnMap::default(), 0),
    };

    let get_col = |cols: &[String], idx: Option<usize>| -> String {
        idx.and_then(|i| cols.get(i))
            .map(|s| s.trim().to_string())
            .unwrap_or_default()
    };

    let mut entries = Vec::new();
    for &(row_number, line) in &lines[start_idx..] {
        let cols = split_delimited_line(line, delim);
        let subject = get_col(&cols, col_map.subject);
        let weekday_raw = get_col(&cols, col_map.weekday);
        let start_raw = get_col(&cols, col_map.start);
        let end_raw = get_col(&cols, col_map.end);
        let term_start_raw = get_col(&cols, col_map.term_start);
        let term_end_raw = get_col(&cols, col_map.term_end);
        let location = get_col(&cols, col_map.location);
        let notes = get_col(&cols, col_map.notes);

        let mut errors = Vec::new();
        if subject.is_empty() {
            errors.push("Thiếu tên môn học".to_string());
        }

        let parsed_wd = parse_weekday(&weekday_raw);
        if parsed_wd.is_none() {
            errors.push(if weekday_raw.is_empty() {
                "Thiếu thứ trong tuần".to_string()
            } else {
                format!("Thứ không hợp lệ: {weekday_raw}")
            });
        }

        let parsed_start = parse_time_hm(&start_raw);
        if parsed_start.is_none() {
            errors.push(if start_raw.is_empty() {
                "Thiếu giờ bắt đầu".to_string()
            } else {
                format!("Giờ bắt đầu không hợp lệ: {start_raw}")
            });
        }

        let parsed_end = parse_time_hm(&end_raw);
        if parsed_end.is_none() {
            errors.push(if end_raw.is_empty() {
                "Thiếu giờ kết thúc".to_string()
            } else {
                format!("Giờ kết thúc không hợp lệ: {end_raw}")
            });
        }

        if let (Some(st), Some(en)) = (parsed_start, parsed_end)
            && en <= st
        {
            errors.push("Giờ kết thúc phải sau giờ bắt đầu".to_string());
        }

        let parsed_term_start = if term_start_raw.is_empty() {
            default_term_start
        } else {
            parse_date_flex(&term_start_raw)
        };
        if parsed_term_start.is_none() {
            errors.push(if term_start_raw.is_empty() {
                "Thiếu ngày bắt đầu học kỳ".to_string()
            } else {
                format!("Ngày bắt đầu học kỳ không hợp lệ: {term_start_raw}")
            });
        }

        let parsed_term_end = if term_end_raw.is_empty() {
            default_term_end
        } else {
            parse_date_flex(&term_end_raw)
        };
        if parsed_term_end.is_none() {
            errors.push(if term_end_raw.is_empty() {
                "Thiếu ngày kết thúc học kỳ".to_string()
            } else {
                format!("Ngày kết thúc học kỳ không hợp lệ: {term_end_raw}")
            });
        }

        if let (Some(ts), Some(te)) = (parsed_term_start, parsed_term_end) {
            if te < ts {
                errors.push("Ngày kết thúc học kỳ phải từ ngày bắt đầu trở đi".to_string());
            } else if let Some((wd, _, _)) = parsed_wd
                && first_occurrence_date(ts, te, wd).is_none()
            {
                errors.push("Không có buổi học nào thuộc thứ này trong khoảng học kỳ".to_string());
            }
        }

        let valid = errors.is_empty();
        entries.push(TimetableEntry {
            row_number,
            subject,
            weekday: parsed_wd.map(|(_, code, _)| code.to_string()),
            weekday_label: parsed_wd.map(|(_, _, label)| label.to_string()),
            start_time: parsed_start.map(|t| t.format("%H:%M").to_string()),
            end_time: parsed_end.map(|t| t.format("%H:%M").to_string()),
            term_start: parsed_term_start.map(|d| d.format("%Y-%m-%d").to_string()),
            term_end: parsed_term_end.map(|d| d.format("%Y-%m-%d").to_string()),
            location: (!location.is_empty()).then_some(location),
            notes: (!notes.is_empty()).then_some(notes),
            errors,
            valid,
        });
    }

    let valid_count = entries.iter().filter(|e| e.valid).count();
    let invalid_count = entries.len() - valid_count;
    TimetablePreview {
        entries,
        valid_count,
        invalid_count,
    }
}

/// Converts a valid `TimetableEntry` into a VietCalendar `EventInput` JSON value representing
/// a weekly recurring event bounded to `[term_start, term_end]` in `timezone`.
pub fn entry_to_event_input(
    entry: &TimetableEntry,
    calendar_id: &str,
    timezone: &str,
) -> Result<Value> {
    if !entry.valid {
        return Err(error("Cannot convert invalid timetable entry"));
    }
    let tz = time::zone(timezone)?;
    let wd_code = entry
        .weekday
        .as_deref()
        .ok_or_else(|| error("Missing weekday"))?;
    let weekday = weekday_from_code(wd_code).ok_or_else(|| error("Invalid weekday code"))?;
    let start_t = entry
        .start_time
        .as_deref()
        .and_then(parse_time_hm)
        .ok_or_else(|| error("Invalid start time"))?;
    let end_t = entry
        .end_time
        .as_deref()
        .and_then(parse_time_hm)
        .ok_or_else(|| error("Invalid end time"))?;
    let term_start = entry
        .term_start
        .as_deref()
        .and_then(parse_date_flex)
        .ok_or_else(|| error("Invalid term start"))?;
    let term_end = entry
        .term_end
        .as_deref()
        .and_then(parse_date_flex)
        .ok_or_else(|| error("Invalid term end"))?;

    let first_day = first_occurrence_date(term_start, term_end, weekday)
        .ok_or_else(|| error("No matching weekday in term range"))?;

    let resolve_local = |date: NaiveDate, t: NaiveTime| -> Result<chrono::DateTime<Utc>> {
        let naive = date.and_time(t);
        let dt = tz
            .from_local_datetime(&naive)
            .earliest()
            .or_else(|| tz.from_local_datetime(&naive).latest())
            .ok_or_else(|| error("Unresolvable local datetime"))?;
        Ok(dt.with_timezone(&Utc))
    };

    let start_utc = resolve_local(first_day, start_t)?;
    let end_utc = resolve_local(first_day, end_t)?;
    let until_utc = resolve_local(term_end, NaiveTime::from_hms_opt(23, 59, 59).unwrap())?;
    let rrule = format!(
        "FREQ=WEEKLY;BYDAY={wd_code};UNTIL={}",
        until_utc.format("%Y%m%dT%H%M%SZ")
    );

    let mut body = json!({
        "calendarId": calendar_id,
        "title": entry.subject,
        "kind": "event",
        "busy": true,
        "guests": [],
        "resourceIds": [],
        "reminders": [],
        "when": {
            "start": start_utc.format("%Y-%m-%dT%H:%M:%SZ").to_string(),
            "end": end_utc.format("%Y-%m-%dT%H:%M:%SZ").to_string(),
            "timezone": timezone,
        },
        "repeat": {
            "rrule": rrule
        }
    });
    if let Some(loc) = &entry.location {
        body["location"] = json!(loc);
    }
    if let Some(notes) = &entry.notes {
        body["description"] = json!(notes);
    }
    time::validate(&body)?;
    Ok(body)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_vietnamese_csv_and_expands_weekly_term_occurrences() {
        let csv = "\
Môn học,Thứ,Bắt đầu,Kết thúc,Từ ngày,Đến ngày,Phòng,Ghi chú
Giải tích 1,T2,07:30,09:30,2026-09-07,2026-09-28,B1-204,GV Nguyễn Văn A
Lập trình Rust,Thứ 4,13:30,15:30,07/09/2026,28/09/2026,C2-101,Thực hành
";
        let preview = parse_timetable(csv, None, None);
        assert_eq!(preview.valid_count, 2);
        assert_eq!(preview.invalid_count, 0);
        assert_eq!(preview.entries[0].weekday.as_deref(), Some("MO"));
        assert_eq!(preview.entries[1].weekday.as_deref(), Some("WE"));

        let ev = entry_to_event_input(&preview.entries[0], "cal-1", "Asia/Ho_Chi_Minh").unwrap();
        let mut budget = time::ExpansionBudget::default();
        let start_ms = time::instant("2026-09-01T00:00:00Z").unwrap();
        let end_ms = time::instant("2026-10-15T00:00:00Z").unwrap();
        let mut keys = Vec::new();
        time::instances_in(&ev, start_ms..end_ms, &mut budget, |when, _| {
            keys.push(time::key(&when).unwrap());
            true
        })
        .unwrap();
        // Mondays between 2026-09-07 and 2026-09-28 inclusive: Sep 7, 14, 21, 28 (4 weeks)
        assert_eq!(keys.len(), 4);
        assert_eq!(keys[0], "2026-09-07T00:30:00.000Z"); // 07:30 +07:00
        assert_eq!(keys[3], "2026-09-28T00:30:00.000Z");
    }

    #[test]
    fn flags_invalid_end_before_start_and_missing_fields() {
        let tsv = "Môn học\tThứ\tBắt đầu\tKết thúc\tTừ ngày\tĐến ngày\n\
                   Vật lý\tT3\t10:00\t09:00\t2026-09-07\t2026-09-28\n\
                   \tT5\t08:00\t10:00\t2026-09-07\t2026-09-28\n\
                   Hóa học\tT6\t08:00\t10:00\t2026-09-07\t2026-09-28\n";
        let preview = parse_timetable(tsv, None, None);
        assert_eq!(preview.valid_count, 1);
        assert_eq!(preview.invalid_count, 2);
        assert!(!preview.entries[0].valid);
        assert!(
            preview.entries[0]
                .errors
                .iter()
                .any(|e| e.contains("sau giờ bắt đầu"))
        );
        assert!(!preview.entries[1].valid);
        assert!(preview.entries[2].valid);
        assert!(entry_to_event_input(&preview.entries[0], "cal-1", "Asia/Ho_Chi_Minh").is_err());
    }
}

//! Colleague search ("Tìm người"), Vietnamese diacritic-insensitive matching,
//! and overlay interval subtraction.

use crate::data::Occurrence;
use crate::theme::{ThemeMode, ThemeTokens};
use chrono::NaiveDateTime;
use egui::Color32;
use std::path::PathBuf;

pub const MAX_FOLLOWED_PEOPLE: usize = 5;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PersonAccess {
    None,
    Busy,
    Details,
}

impl PersonAccess {
    pub fn label(self) -> &'static str {
        match self {
            Self::None => "Không xem được lịch",
            Self::Busy => "chỉ bận",
            Self::Details => "chi tiết",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FollowedPerson {
    pub id: String,
    pub name: String,
    pub email: String,
    pub department_id: Option<String>,
    pub color_index: usize,
    pub shown: bool,
}

#[derive(Debug, Clone)]
pub struct PersonOverlay {
    pub person: FollowedPerson,
    pub access: PersonAccess,
    pub events: Vec<Occurrence>,
    pub busy: Vec<(NaiveDateTime, NaiveDateTime)>,
}

/// Returns the 5 colleague overlay colors matching UI v2 (`--c-p1..5`).
pub fn person_color(tokens: &ThemeTokens, color_index: usize) -> Color32 {
    let palette = match tokens.mode {
        ThemeMode::Light => [
            tokens.cal_plum,
            tokens.cal_ocean,
            tokens.cal_indigo,
            tokens.cal_terracotta,
            tokens.cal_olive,
        ],
        ThemeMode::Dark => [
            tokens.cal_plum,
            tokens.cal_ocean,
            tokens.cal_indigo,
            tokens.cal_terracotta,
            tokens.cal_olive,
        ],
    };
    palette[color_index % palette.len()]
}

/// Picks the lowest unused color index in `0..MAX_FOLLOWED_PEOPLE`.
pub fn next_free_color_index(followed: &[FollowedPerson]) -> usize {
    (0..MAX_FOLLOWED_PEOPLE)
        .find(|idx| !followed.iter().any(|p| p.color_index == *idx))
        .unwrap_or(followed.len() % MAX_FOLLOWED_PEOPLE)
}

/// Vietnamese-diacritic-insensitive, case-insensitive folding for directory & guest matching.
pub fn fold_vi(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        let mapped = match ch {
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
            // Skip Unicode combining diacritical marks (for NFD inputs)
            '\u{0300}'..='\u{036F}' => continue,
            other => {
                for lc in other.to_lowercase() {
                    out.push(lc);
                }
                continue;
            }
        };
        out.push(mapped);
    }
    out
}

/// Returns true if any field contains all whitespace-separated tokens of `query`
/// after Vietnamese diacritic folding.
pub fn matches_vi(query: &str, fields: &[&str]) -> bool {
    let q = fold_vi(query.trim());
    if q.is_empty() {
        return true;
    }
    let tokens: Vec<&str> = q.split_whitespace().collect();
    fields.iter().any(|f| {
        let folded = fold_vi(f);
        tokens.iter().all(|tok| folded.contains(tok))
    })
}

/// Subtracts `known` intervals from `busy` intervals so detailed events are never drawn twice.
pub fn subtract_intervals(
    busy: &[(NaiveDateTime, NaiveDateTime)],
    known: &[(NaiveDateTime, NaiveDateTime)],
) -> Vec<(NaiveDateTime, NaiveDateTime)> {
    let mut result = Vec::new();
    for &(b_start, b_end) in busy {
        if b_end <= b_start {
            continue;
        }
        let mut fragments = vec![(b_start, b_end)];
        for &(k_start, k_end) in known {
            if k_end <= k_start {
                continue;
            }
            let mut next = Vec::new();
            for (f_start, f_end) in fragments {
                if k_end <= f_start || k_start >= f_end {
                    next.push((f_start, f_end));
                } else {
                    if k_start > f_start {
                        next.push((f_start, k_start));
                    }
                    if k_end < f_end {
                        next.push((k_end, f_end));
                    }
                }
            }
            fragments = next;
        }
        result.extend(fragments);
    }
    result
}

fn people_prefs_path(user_id: &str) -> Option<PathBuf> {
    let base = std::env::var_os("FECO_APP_DATA_DIR")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from))
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))
        .or_else(|| std::env::var_os("APPDATA").map(PathBuf::from))?;
    let safe_id: String = user_id
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
        .collect();
    Some(
        base.join("vietcalendar")
            .join(format!("people-{safe_id}.txt")),
    )
}

pub fn load_followed_people(user_id: &str) -> Vec<FollowedPerson> {
    let Some(path) = people_prefs_path(user_id) else {
        return Vec::new();
    };
    let Ok(raw) = std::fs::read_to_string(path) else {
        return Vec::new();
    };
    raw.lines()
        .filter_map(|line| {
            let mut parts = line.split('\t');
            let id = parts.next()?.to_string();
            let name = parts.next()?.to_string();
            let email = parts.next()?.to_string();
            let dept = parts.next()?;
            let color_index: usize = parts.next()?.parse().ok()?;
            let shown: bool = parts.next()?.parse().ok()?;
            if id.is_empty() {
                return None;
            }
            Some(FollowedPerson {
                id,
                name,
                email,
                department_id: (!dept.is_empty()).then(|| dept.to_string()),
                color_index,
                shown,
            })
        })
        .take(MAX_FOLLOWED_PEOPLE)
        .collect()
}

pub fn save_followed_people(user_id: &str, people: &[FollowedPerson]) {
    let Some(path) = people_prefs_path(user_id) else {
        return;
    };
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let clean = |s: &str| s.replace(['\t', '\n', '\r'], " ");
    let content: String = people
        .iter()
        .take(MAX_FOLLOWED_PEOPLE)
        .map(|p| {
            format!(
                "{}\t{}\t{}\t{}\t{}\t{}\n",
                clean(&p.id),
                clean(&p.name),
                clean(&p.email),
                clean(p.department_id.as_deref().unwrap_or("")),
                p.color_index,
                p.shown
            )
        })
        .collect();
    let _ = std::fs::write(path, content);
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::NaiveDate;

    #[test]
    fn fold_vi_strips_diacritics_and_d_stroke() {
        assert_eq!(fold_vi("Trần Thu Hà"), "tran thu ha");
        assert_eq!(fold_vi("Đặng Quốc Đạt"), "dang quoc dat");
        assert_eq!(fold_vi("Phạm Ngọc Linh"), "pham ngoc linh");
        assert!(matches_vi("tran ha", &["Trần Thu Hà", "ha@example.com"]));
        assert!(matches_vi("dat", &["Đặng Quốc Đạt"]));
    }

    #[test]
    fn subtract_intervals_splits_around_known_events() {
        let d = NaiveDate::from_ymd_opt(2026, 12, 9).unwrap();
        let t = |h, m| d.and_hms_opt(h, m, 0).unwrap();
        let busy = vec![(t(9, 0), t(12, 0))];
        let known = vec![(t(10, 0), t(11, 0))];
        assert_eq!(
            subtract_intervals(&busy, &known),
            vec![(t(9, 0), t(10, 0)), (t(11, 0), t(12, 0))]
        );
    }
}

//! Lunar display helpers backed by `vietcal_core::lunar`.

use chrono::NaiveDate;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LunarDate {
    pub year: i32,
    pub month: i32,
    pub day: i32,
    pub leap: bool,
    pub can_chi_year: String,
    pub can_chi_month: String,
    pub can_chi_day: String,
}

impl LunarDate {
    pub fn is_mung_1_or_ram(&self) -> bool {
        self.day == 1 || self.day == 15
    }

    /// Compact label for grid cells / day headers (`1/11`, `15/11`, or `1/11N` if leap).
    pub fn short_label(&self) -> String {
        let leap_suffix = if self.leap { "N" } else { "" };
        format!("{}/{}{}", self.day, self.month, leap_suffix)
    }

    /// Ultra-compact label for tight cells (Year view & sidebar mini calendar):
    /// `1/11` (or `1/11N`) on mùng 1, otherwise just the lunar day number (`2`..`30`).
    pub fn mini_label(&self) -> String {
        if self.day == 1 {
            self.short_label()
        } else {
            self.day.to_string()
        }
    }

    /// Full Vietnamese lunar label (`Mùng 1 tháng 11 âm lịch`, `Rằm tháng 11 âm lịch`, etc.).
    pub fn full_label(&self) -> String {
        let day_str = if self.day <= 10 {
            format!("Mùng {}", self.day)
        } else if self.day == 15 {
            "Rằm".to_string()
        } else {
            format!("Ngày {}", self.day)
        };
        let leap_str = if self.leap { " nhuận" } else { "" };
        format!("{day_str} tháng {}{leap_str} âm lịch", self.month)
    }

    /// Vietnamese Can Chi line (`Ngày Nhâm Tuất, tháng Canh Dần, năm Bính Ngọ`).
    pub fn can_chi_label(&self) -> String {
        if self.can_chi_year.is_empty() {
            return String::new();
        }
        format!(
            "Ngày {}, tháng {}, năm {}",
            self.can_chi_day, self.can_chi_month, self.can_chi_year
        )
    }

    /// Full Vietnamese lunar label accompanied by Can Chi (day, month, year).
    pub fn full_label_with_can_chi(&self) -> String {
        let cc = self.can_chi_label();
        if cc.is_empty() {
            self.full_label()
        } else {
            format!("{} · {cc}", self.full_label())
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LunarDisplayMode {
    /// On (default): show lunar dates on every day, with mùng 1 & rằm emphasized.
    #[default]
    EveryDay,
    /// Off: hide lunar dates in calendar views.
    Hidden,
}

impl LunarDisplayMode {
    pub fn is_shown(self) -> bool {
        matches!(self, Self::EveryDay)
    }

    pub fn toggle(self) -> Self {
        match self {
            Self::EveryDay => Self::Hidden,
            Self::Hidden => Self::EveryDay,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::EveryDay => "Bật (mọi ngày)",
            Self::Hidden => "Tắt",
        }
    }
}

pub fn lunar_prefs_path(dir: &Path) -> PathBuf {
    dir.join("lunar-prefs.txt")
}

/// Load persisted lunar display preference from `dir`. Defaults to `EveryDay` (on).
pub fn load_lunar_mode_from(dir: &Path) -> LunarDisplayMode {
    let path = lunar_prefs_path(dir);
    let Ok(raw) = std::fs::read_to_string(path) else {
        return LunarDisplayMode::EveryDay;
    };
    for line in raw.lines() {
        let trimmed = line.trim();
        if let Some(val) = trimmed.strip_prefix("lunar=") {
            return match val.trim() {
                "off" | "hidden" | "0" | "false" => LunarDisplayMode::Hidden,
                _ => LunarDisplayMode::EveryDay,
            };
        }
    }
    LunarDisplayMode::EveryDay
}

/// Persist lunar display preference under `dir`.
pub fn save_lunar_mode_to(dir: &Path, mode: LunarDisplayMode) {
    let path = lunar_prefs_path(dir);
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let val = if mode.is_shown() { "on" } else { "off" };
    let _ = std::fs::write(path, format!("lunar={val}\n"));
}

/// Convert a solar `NaiveDate` to a Vietnamese (UTC+7) `LunarDate` using `vietcal_core::lunar`.
pub fn solar_to_lunar(date: NaiveDate) -> LunarDate {
    match vietcal_core::lunar::solar_to_lunar(date) {
        Ok(l) => LunarDate {
            year: l.year,
            month: l.month,
            day: l.day,
            leap: l.leap,
            can_chi_year: vietcal_core::lunar::can_chi_year(l.year),
            can_chi_month: vietcal_core::lunar::can_chi_month(l.year, l.month),
            can_chi_day: vietcal_core::lunar::can_chi_day(date),
        },
        Err(_) => LunarDate {
            year: 0,
            month: 0,
            day: 0,
            leap: false,
            can_chi_year: String::new(),
            can_chi_month: String::new(),
            can_chi_day: String::new(),
        },
    }
}

/// Return Vietnamese holiday / make-up day labels from the verified signed bundle.
pub fn holiday_labels(date: NaiveDate) -> Vec<&'static str> {
    let Ok(l) = vietcal_core::lunar::solar_to_lunar(date) else {
        return Vec::new();
    };
    vietcal_core::holidays::labels(date, &l)
}

/// Return `"dayOff"`, `"workingDay"`, or `None` from the verified signed bundle.
pub fn holiday_day_type(date: NaiveDate) -> Option<&'static str> {
    vietcal_core::holidays::embedded_bundle().day_type(date)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(y: i32, m: u32, day: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(y, m, day).unwrap()
    }

    #[test]
    fn matches_ui_v2_dec_2026_lunar_dates() {
        let dec9 = solar_to_lunar(d(2026, 12, 9));
        assert_eq!(
            (dec9.year, dec9.month, dec9.day, dec9.leap),
            (2026, 11, 1, false)
        );
        assert_eq!(dec9.can_chi_year, "Bính Ngọ");
        assert_eq!(dec9.can_chi_month, "Canh Tý");

        let dec23 = solar_to_lunar(d(2026, 12, 23));
        assert_eq!(
            (dec23.year, dec23.month, dec23.day, dec23.leap),
            (2026, 11, 15, false)
        );
    }

    #[test]
    fn matches_tet_2026_and_2027() {
        let tet_2026 = solar_to_lunar(d(2026, 2, 17));
        assert_eq!((tet_2026.year, tet_2026.month, tet_2026.day), (2026, 1, 1));
        assert_eq!(
            tet_2026.can_chi_label(),
            "Ngày Nhâm Tuất, tháng Canh Dần, năm Bính Ngọ"
        );

        let tet_2027 = solar_to_lunar(d(2027, 2, 6));
        assert_eq!((tet_2027.year, tet_2027.month, tet_2027.day), (2027, 1, 1));
        assert_eq!(
            tet_2027.can_chi_label(),
            "Ngày Bính Thìn, tháng Nhâm Dần, năm Đinh Mùi"
        );
    }

    #[test]
    fn labels_never_abbreviate_am_lich() {
        let dec9 = solar_to_lunar(d(2026, 12, 9));
        assert_eq!(dec9.short_label(), "1/11");
        assert_eq!(dec9.full_label(), "Mùng 1 tháng 11 âm lịch");
        assert!(!dec9.short_label().contains("ÂL"));
        assert!(!dec9.full_label().contains("ÂL"));
        assert!(dec9.full_label_with_can_chi().contains("năm Bính Ngọ"));
    }

    #[test]
    fn offline_signed_bundle_surfaces_tet_2027_and_makeup_day() {
        let tet_2027 = d(2027, 2, 6);
        assert!(holiday_labels(tet_2027).contains(&"Tết Nguyên đán"));
        assert_eq!(holiday_day_type(tet_2027), Some("dayOff"));

        let makeup_2027 = d(2027, 1, 30);
        assert!(
            holiday_labels(makeup_2027)
                .iter()
                .any(|l| l.contains("Làm bù"))
        );
        assert_eq!(holiday_day_type(makeup_2027), Some("workingDay"));
    }

    #[test]
    fn mini_label_shows_month_on_mung_1_and_day_otherwise() {
        let mung1 = solar_to_lunar(d(2026, 12, 9));
        assert_eq!(mung1.mini_label(), "1/11");
        let mung2 = solar_to_lunar(d(2026, 12, 10));
        assert_eq!(mung2.mini_label(), "2");
        let ram = solar_to_lunar(d(2026, 12, 23));
        assert_eq!(ram.mini_label(), "15");
    }

    #[test]
    fn lunar_mode_persists_round_trip() {
        let dir = std::env::temp_dir().join(format!("vietcal-lunar-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(load_lunar_mode_from(&dir), LunarDisplayMode::EveryDay);

        save_lunar_mode_to(&dir, LunarDisplayMode::Hidden);
        assert_eq!(load_lunar_mode_from(&dir), LunarDisplayMode::Hidden);

        save_lunar_mode_to(&dir, LunarDisplayMode::EveryDay);
        assert_eq!(load_lunar_mode_from(&dir), LunarDisplayMode::EveryDay);

        let _ = std::fs::remove_dir_all(&dir);
    }
}

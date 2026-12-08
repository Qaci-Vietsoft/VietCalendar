//! Lunar display helpers backed by `vietcal_core::lunar`.

use chrono::NaiveDate;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LunarDate {
    pub year: i32,
    pub month: i32,
    pub day: i32,
    pub leap: bool,
}

impl LunarDate {
    pub fn is_mung_1_or_ram(self) -> bool {
        self.day == 1 || self.day == 15
    }

    /// Compact label for grid cells / day headers (`1/11`, `15/11`, or `1/11N` if leap).
    pub fn short_label(self) -> String {
        let leap_suffix = if self.leap { "N" } else { "" };
        format!("{}/{}{}", self.day, self.month, leap_suffix)
    }

    /// Full Vietnamese lunar label (`Mùng 1 tháng 11 âm lịch`, `Rằm tháng 11 âm lịch`, etc.).
    pub fn full_label(self) -> String {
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
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LunarDisplayMode {
    /// Option A (UI v2 default): show only on mùng 1 & rằm.
    #[default]
    Mung1AndRam,
    /// Option B: show on every day.
    EveryDay,
    /// Option C: hidden in grids (hover/header only).
    Hidden,
}

impl LunarDisplayMode {
    pub fn label(self) -> &'static str {
        match self {
            Self::Mung1AndRam => "Mùng 1 và rằm",
            Self::EveryDay => "Mọi ngày",
            Self::Hidden => "Ẩn",
        }
    }
}

/// Convert a solar `NaiveDate` to a Vietnamese (UTC+7) `LunarDate` using `vietcal_core::lunar`.
pub fn solar_to_lunar(date: NaiveDate) -> LunarDate {
    match vietcal_core::lunar::solar_to_lunar(date) {
        Ok(l) => LunarDate {
            year: l.year,
            month: l.month,
            day: l.day,
            leap: l.leap,
        },
        Err(_) => LunarDate {
            year: 0,
            month: 0,
            day: 0,
            leap: false,
        },
    }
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

        let tet_2027 = solar_to_lunar(d(2027, 2, 6));
        assert_eq!((tet_2027.year, tet_2027.month, tet_2027.day), (2027, 1, 1));
    }

    #[test]
    fn labels_never_abbreviate_am_lich() {
        let dec9 = solar_to_lunar(d(2026, 12, 9));
        assert_eq!(dec9.short_label(), "1/11");
        assert_eq!(dec9.full_label(), "Mùng 1 tháng 11 âm lịch");
        assert!(!dec9.short_label().contains("ÂL"));
        assert!(!dec9.full_label().contains("ÂL"));
    }
}

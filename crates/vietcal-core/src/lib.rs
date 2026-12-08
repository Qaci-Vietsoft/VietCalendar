//! Shared pure domain logic for VietCalendar (`apps/api-rs` and `apps/desktop`).
//!
//! ## Planned Extraction (Milestone D1, see `docs/adr/0002-egui-desktop-client.md`)
//!
//! - `lunar`: UTC+7 Vietnamese lunar ephemeris (`apps/api-rs/src/lunar.rs` + `data/ephemeris.json`),
//!   Can Chi, solar terms, and auspicious hours.
//! - `holidays`: Vietnamese solar/lunar holidays, make-up working days, and Ed25519 signed bundle
//!   verification.
//! - `rrule`: RFC 5545 RRULE parsing and occurrence expansion (`apps/api-rs/src/rrule.rs`).
//! - `time`: `chrono-tz` DST-safe expansion, lunar recurrence, and working hours
//!   (`apps/api-rs/src/time.rs`).
//! - `ics`: RFC 5545 `VEVENT` import/export and Windows-to-IANA TZID mapping
//!   (`apps/api-rs/src/ics.rs`).
//! - `collation`: Vietnamese given-name-first sorting.

/// Canonical application display name shared across desktop and core modules.
pub const APP_NAME: &str = "VietCalendar";

#[cfg(test)]
mod tests {
    use super::APP_NAME;

    #[test]
    fn app_name_is_vietcalendar() {
        assert_eq!(APP_NAME, "VietCalendar");
    }
}

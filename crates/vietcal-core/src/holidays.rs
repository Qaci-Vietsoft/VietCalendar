//! Vietnamese holiday labels, digitally-signed yearly bundles, and per-date adjustments.

use crate::{
    Result, error,
    lunar::{self, Lunar},
};
use chrono::{DateTime, Datelike, NaiveDate};
use ed25519_dalek::{Signature, Verifier, VerifyingKey};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{collections::BTreeMap, sync::LazyLock};

const EMBEDDED_BUNDLE_JSON: &[u8] = include_bytes!("../assets/holidays-2026-2027.json");
const EMBEDDED_BUNDLE_SIG: &str = include_str!("../assets/holidays-2026-2027.sig");

/// Pinned Ed25519 public key(s) for verifying official VietCalendar holiday bundles.
pub const TRUSTED_PUBLIC_KEYS: &[[u8; 32]] = &[[
    121, 213, 13, 12, 84, 99, 33, 130, 172, 99, 228, 144, 240, 42, 178, 187, 57, 77, 32, 55, 101,
    22, 244, 215, 142, 244, 180, 42, 84, 63, 216, 67,
]];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum HolidayEntryKind {
    Holiday,
    CompensatoryOff,
    MakeupWorkday,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HolidayEntry {
    pub date: String,
    pub kind: HolidayEntryKind,
    pub name_vi: String,
    pub name_en: String,
    pub decree_ref: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HolidayBundle {
    pub schema_version: u32,
    pub bundle_version: u64,
    pub published_at: String,
    pub valid_years: Vec<i32>,
    pub entries: Vec<HolidayEntry>,
}

#[derive(Debug, Clone)]
pub struct VerifiedHolidayBundle {
    pub bundle: HolidayBundle,
    by_date: BTreeMap<NaiveDate, Vec<HolidayEntry>>,
}

impl VerifiedHolidayBundle {
    pub fn entries_for(&self, date: NaiveDate) -> &[HolidayEntry] {
        self.by_date.get(&date).map(Vec::as_slice).unwrap_or(&[])
    }

    pub fn covers_year(&self, year: i32) -> bool {
        self.bundle.valid_years.contains(&year)
    }

    pub fn day_type(&self, date: NaiveDate) -> Option<&'static str> {
        let entries = self.entries_for(date);
        if entries.iter().any(|e| {
            matches!(
                e.kind,
                HolidayEntryKind::Holiday | HolidayEntryKind::CompensatoryOff
            )
        }) {
            return Some("dayOff");
        }
        if entries
            .iter()
            .any(|e| matches!(e.kind, HolidayEntryKind::MakeupWorkday))
        {
            return Some("workingDay");
        }
        None
    }
}

/// Verify an Ed25519-signed holiday bundle payload and parse it into a `VerifiedHolidayBundle`.
pub fn verify_and_parse_bundle(
    payload: &[u8],
    sig_hex: &str,
    trusted_keys: &[[u8; 32]],
    min_version: Option<u64>,
) -> Result<VerifiedHolidayBundle> {
    let sig_bytes = hex::decode(sig_hex.trim())
        .map_err(|e| error(format!("Invalid holiday signature hex: {e}")))?;
    let sig_array: [u8; 64] = sig_bytes
        .try_into()
        .map_err(|_| error("Holiday signature must be 64 bytes"))?;
    let signature = Signature::from_bytes(&sig_array);

    let verified = trusted_keys.iter().any(|raw| {
        VerifyingKey::from_bytes(raw)
            .map(|key| key.verify(payload, &signature).is_ok())
            .unwrap_or(false)
    });
    if !verified {
        return Err(error("Holiday bundle signature verification failed"));
    }

    let bundle: HolidayBundle = serde_json::from_slice(payload)
        .map_err(|e| error(format!("Invalid holiday bundle JSON: {e}")))?;
    if bundle.schema_version != 1 {
        return Err(error(format!(
            "Unsupported holiday bundle schemaVersion: {}",
            bundle.schema_version
        )));
    }
    DateTime::parse_from_rfc3339(&bundle.published_at)
        .map_err(|e| error(format!("Invalid publishedAt timestamp: {e}")))?;
    if let Some(min) = min_version
        && bundle.bundle_version < min
    {
        return Err(error(format!(
            "Holiday bundle version {} is older than active version {}",
            bundle.bundle_version, min
        )));
    }

    let mut by_date: BTreeMap<NaiveDate, Vec<HolidayEntry>> = BTreeMap::new();
    for entry in &bundle.entries {
        let date = NaiveDate::parse_from_str(&entry.date, "%Y-%m-%d")
            .map_err(|e| error(format!("Invalid entry date '{}': {e}", entry.date)))?;
        by_date.entry(date).or_default().push(entry.clone());
    }

    Ok(VerifiedHolidayBundle { bundle, by_date })
}

static EMBEDDED_VERIFIED_BUNDLE: LazyLock<VerifiedHolidayBundle> = LazyLock::new(|| {
    verify_and_parse_bundle(
        EMBEDDED_BUNDLE_JSON,
        EMBEDDED_BUNDLE_SIG,
        TRUSTED_PUBLIC_KEYS,
        None,
    )
    .expect("embedded holiday bundle must have a valid Ed25519 signature")
});

/// Return the embedded verified 2026-2027 holiday bundle for offline use.
pub fn embedded_bundle() -> &'static VerifiedHolidayBundle {
    &EMBEDDED_VERIFIED_BUNDLE
}

fn algorithmic_labels(date: NaiveDate, lunar: &Lunar) -> Vec<&'static str> {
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

pub fn labels_with_bundle<'a>(
    date: NaiveDate,
    lunar: &Lunar,
    bundle: &'a VerifiedHolidayBundle,
) -> Vec<&'a str> {
    let entries = bundle.entries_for(date);
    if !entries.is_empty() {
        let mut out: Vec<&'a str> = entries.iter().map(|e| e.name_vi.as_str()).collect();
        if !lunar.leap && lunar.month == 8 && lunar.day == 15 {
            out.push("Tết Trung thu");
        }
        return out;
    }
    if bundle.covers_year(date.year()) {
        if !lunar.leap && lunar.month == 8 && lunar.day == 15 {
            return vec!["Tết Trung thu"];
        }
        return Vec::new();
    }
    algorithmic_labels(date, lunar)
}

pub fn labels(date: NaiveDate, lunar: &Lunar) -> Vec<&'static str> {
    labels_with_bundle(date, lunar, embedded_bundle())
}

pub fn day_type_with_bundle(
    date: NaiveDate,
    adjustment: Option<&str>,
    bundle: &VerifiedHolidayBundle,
) -> Result<Option<String>> {
    if let Some(kind) = adjustment {
        return Ok(Some(kind.to_owned()));
    }
    if let Some(kind) = bundle.day_type(date) {
        return Ok(Some(kind.to_owned()));
    }
    if bundle.covers_year(date.year()) {
        return Ok(None);
    }
    let lunar = lunar::solar_to_lunar(date)?;
    Ok((!algorithmic_labels(date, &lunar).is_empty()).then(|| "dayOff".into()))
}

pub fn day_type(date: NaiveDate, adjustment: Option<&str>) -> Result<Option<String>> {
    day_type_with_bundle(date, adjustment, embedded_bundle())
}

pub fn almanac_with_bundle(
    date: NaiveDate,
    show_terms: bool,
    show_auspicious: bool,
    adjustment_label: Option<&str>,
    bundle: &VerifiedHolidayBundle,
) -> Result<(Value, Option<&'static str>)> {
    let mut info = lunar::almanac(date, show_terms, show_auspicious)?;
    let lunar = lunar::solar_to_lunar(date)?;
    let resolved_labels = labels_with_bundle(date, &lunar, bundle);
    let arr = info["labels"].as_array_mut().unwrap();
    arr.clear();
    for label in resolved_labels {
        arr.push(json!(label));
    }
    let source = if let Some(label) = adjustment_label {
        arr.push(json!(label));
        Some("org_override")
    } else if !bundle.entries_for(date).is_empty() {
        Some("official_signed")
    } else {
        None
    };
    Ok((info, source))
}

pub fn almanac(
    date: NaiveDate,
    show_terms: bool,
    show_auspicious: bool,
    adjustment_label: Option<&str>,
) -> Result<Value> {
    Ok(almanac_with_bundle(
        date,
        show_terms,
        show_auspicious,
        adjustment_label,
        embedded_bundle(),
    )?
    .0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use ed25519_dalek::{Signer, SigningKey};

    fn test_keypair(seed: u8) -> (SigningKey, [u8; 32]) {
        let signing = SigningKey::from_bytes(&[seed; 32]);
        let verifying = signing.verifying_key().to_bytes();
        (signing, verifying)
    }

    #[test]
    fn embedded_bundle_verifies_and_contains_tet_2027() {
        let bundle = embedded_bundle();
        assert!(bundle.covers_year(2026));
        assert!(bundle.covers_year(2027));
        let tet_2027 = NaiveDate::from_ymd_opt(2027, 2, 6).unwrap();
        assert_eq!(bundle.day_type(tet_2027), Some("dayOff"));
        let makeup = NaiveDate::from_ymd_opt(2027, 1, 30).unwrap();
        assert_eq!(bundle.day_type(makeup), Some("workingDay"));
    }

    #[test]
    fn verify_rejects_tampered_payload_and_downgrade() {
        let (signing, pub_key) = test_keypair(42);
        let payload = r#"{"schemaVersion":1,"bundleVersion":10,"publishedAt":"2026-12-13T00:00:00Z","validYears":[2027],"entries":[{"date":"2027-02-06","kind":"holiday","nameVi":"Tết","nameEn":"Tet","decreeRef":"TEST"}]}"#.as_bytes();
        let sig = signing.sign(payload);
        let sig_hex = hex::encode(sig.to_bytes());

        // Valid signature accepted
        let verified = verify_and_parse_bundle(payload, &sig_hex, &[pub_key], Some(10)).unwrap();
        assert_eq!(verified.bundle.bundle_version, 10);

        // Tampered payload rejected
        let mut tampered = payload.to_vec();
        tampered[20] = b'2';
        assert!(verify_and_parse_bundle(&tampered, &sig_hex, &[pub_key], None).is_err());

        // Downgrade rejected
        assert!(verify_and_parse_bundle(payload, &sig_hex, &[pub_key], Some(11)).is_err());
    }

    #[test]
    fn org_adjustment_overrides_signed_bundle() {
        let bundle = embedded_bundle();
        let makeup = NaiveDate::from_ymd_opt(2027, 1, 30).unwrap();
        assert_eq!(
            day_type_with_bundle(makeup, None, bundle)
                .unwrap()
                .as_deref(),
            Some("workingDay")
        );
        assert_eq!(
            day_type_with_bundle(makeup, Some("dayOff"), bundle)
                .unwrap()
                .as_deref(),
            Some("dayOff")
        );
    }
}

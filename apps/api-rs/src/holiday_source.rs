use chrono::Utc;
use serde_json::{Value, json};
use std::{
    env,
    sync::{Arc, OnceLock, RwLock},
    time::Duration,
};
use tokio::sync::watch;
use vietcal_core::holidays::{self, TRUSTED_PUBLIC_KEYS, VerifiedHolidayBundle};

#[derive(Clone)]
pub struct HolidaySource {
    state: Arc<RwLock<HolidayState>>,
}

struct HolidayState {
    bundle: VerifiedHolidayBundle,
    source: &'static str,
    last_refresh_at: Option<String>,
    last_error: Option<String>,
}

impl Default for HolidaySource {
    fn default() -> Self {
        Self::new(holidays::embedded_bundle().clone())
    }
}

impl HolidaySource {
    pub fn new(bundle: VerifiedHolidayBundle) -> Self {
        Self {
            state: Arc::new(RwLock::new(HolidayState {
                bundle,
                source: "embedded_baseline",
                last_refresh_at: None,
                last_error: None,
            })),
        }
    }

    pub fn bundle_snapshot(&self) -> VerifiedHolidayBundle {
        self.state
            .read()
            .expect("holiday state lock")
            .bundle
            .clone()
    }

    pub fn status_json(&self) -> Value {
        let guard = self.state.read().expect("holiday state lock");
        let b = &guard.bundle.bundle;
        let mut obj = json!({
            "schemaVersion": b.schema_version,
            "bundleVersion": b.bundle_version,
            "publishedAt": b.published_at,
            "validYears": b.valid_years,
            "entryCount": b.entries.len(),
            "source": guard.source,
        });
        if let Some(ts) = &guard.last_refresh_at {
            obj["lastRefreshAt"] = json!(ts);
        }
        if let Some(err) = &guard.last_error {
            obj["lastError"] = json!(err);
        }
        obj
    }

    pub fn refresh_from_bytes(
        &self,
        payload: &[u8],
        sig_hex: &str,
        trusted_keys: &[[u8; 32]],
    ) -> Result<bool, String> {
        let current_version = {
            let guard = self.state.read().expect("holiday state lock");
            guard.bundle.bundle.bundle_version
        };

        let verified = match holidays::verify_and_parse_bundle(
            payload,
            sig_hex,
            trusted_keys,
            Some(current_version),
        ) {
            Ok(bundle) => bundle,
            Err(err) => {
                let msg = err.to_string();
                let mut guard = self.state.write().expect("holiday state lock");
                guard.last_error = Some(msg.clone());
                return Err(msg);
            }
        };

        let mut guard = self.state.write().expect("holiday state lock");
        if verified.bundle.bundle_version < guard.bundle.bundle.bundle_version {
            let msg = format!(
                "Holiday bundle version {} is older than active version {}",
                verified.bundle.bundle_version, guard.bundle.bundle.bundle_version
            );
            guard.last_error = Some(msg.clone());
            return Err(msg);
        }

        let now = Utc::now().to_rfc3339();
        guard.last_refresh_at = Some(now);
        guard.last_error = None;
        if verified.bundle.bundle_version > guard.bundle.bundle.bundle_version {
            guard.bundle = verified;
            guard.source = "remote_signed";
            return Ok(true);
        }
        Ok(false)
    }

    pub async fn refresh_from_remote(&self, client: &reqwest::Client, url: &str, sig_url: &str) {
        let payload = match client.get(url).send().await {
            Ok(resp) if resp.status().is_success() => match resp.bytes().await {
                Ok(bytes) => bytes,
                Err(err) => {
                    self.record_error(format!("Failed reading holiday bundle body: {err}"));
                    return;
                }
            },
            Ok(resp) => {
                self.record_error(format!(
                    "Holiday bundle fetch returned HTTP {}",
                    resp.status()
                ));
                return;
            }
            Err(err) => {
                self.record_error(format!("Holiday bundle fetch failed: {err}"));
                return;
            }
        };

        let sig_hex = match client.get(sig_url).send().await {
            Ok(resp) if resp.status().is_success() => match resp.text().await {
                Ok(text) => text,
                Err(err) => {
                    self.record_error(format!("Failed reading holiday signature: {err}"));
                    return;
                }
            },
            Ok(resp) => {
                self.record_error(format!(
                    "Holiday signature fetch returned HTTP {}",
                    resp.status()
                ));
                return;
            }
            Err(err) => {
                self.record_error(format!("Holiday signature fetch failed: {err}"));
                return;
            }
        };

        if let Err(err) = self.refresh_from_bytes(&payload, &sig_hex, TRUSTED_PUBLIC_KEYS) {
            eprintln!("Holiday bundle update rejected: {err}");
        }
    }

    fn record_error(&self, msg: String) {
        eprintln!("{msg}");
        let mut guard = self.state.write().expect("holiday state lock");
        guard.last_error = Some(msg);
    }
}

static SHARED: OnceLock<HolidaySource> = OnceLock::new();

pub fn shared() -> &'static HolidaySource {
    SHARED.get_or_init(HolidaySource::default)
}

pub async fn run(mut stopping: watch::Receiver<()>) {
    let Ok(url) = env::var("HOLIDAY_BUNDLE_URL") else {
        let _ = stopping.changed().await;
        return;
    };
    let url = url.trim().to_owned();
    if url.is_empty() {
        let _ = stopping.changed().await;
        return;
    }
    let sig_url = env::var("HOLIDAY_BUNDLE_SIG_URL")
        .ok()
        .map(|s| s.trim().to_owned())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| format!("{url}.sig"));

    let client = match reqwest::Client::builder()
        .timeout(Duration::from_secs(15))
        .build()
    {
        Ok(c) => c,
        Err(err) => {
            eprintln!("Failed to build holiday HTTP client: {err}");
            return;
        }
    };

    let mut timer = tokio::time::interval(Duration::from_secs(6 * 3600));
    loop {
        tokio::select! {
            _ = timer.tick() => {
                shared().refresh_from_remote(&client, &url, &sig_url).await;
            }
            _ = stopping.changed() => break,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::NaiveDate;
    use ed25519_dalek::{Signer, SigningKey};

    #[test]
    fn refresh_accepts_newer_signed_bundle_and_rejects_tamper_or_downgrade() {
        let signing = SigningKey::from_bytes(&[7u8; 32]);
        let pub_key = signing.verifying_key().to_bytes();

        let initial_payload = r#"{"schemaVersion":1,"bundleVersion":100,"publishedAt":"2026-12-13T00:00:00Z","validYears":[2027],"entries":[{"date":"2027-02-06","kind":"holiday","nameVi":"Tết Nguyên đán","nameEn":"Tet","decreeRef":"TEST"}]}"#.as_bytes();
        let initial_sig = hex::encode(signing.sign(initial_payload).to_bytes());
        let initial_bundle =
            holidays::verify_and_parse_bundle(initial_payload, &initial_sig, &[pub_key], None)
                .unwrap();

        let source = HolidaySource::new(initial_bundle);
        assert_eq!(source.status_json()["bundleVersion"], 100);

        // Tampered newer payload rejected, active bundle preserved
        let newer_payload = r#"{"schemaVersion":1,"bundleVersion":101,"publishedAt":"2026-12-14T00:00:00Z","validYears":[2027],"entries":[{"date":"2027-02-06","kind":"holiday","nameVi":"Tết Nguyên đán","nameEn":"Tet","decreeRef":"TEST"},{"date":"2027-01-30","kind":"makeup_workday","nameVi":"Làm bù Tết","nameEn":"Make-up","decreeRef":"TEST"}]}"#.as_bytes();
        let mut tampered = newer_payload.to_vec();
        tampered[20] = b'9';
        let newer_sig = hex::encode(signing.sign(newer_payload).to_bytes());
        assert!(
            source
                .refresh_from_bytes(&tampered, &newer_sig, &[pub_key])
                .is_err()
        );
        assert_eq!(source.status_json()["bundleVersion"], 100);
        assert!(source.status_json()["lastError"].is_string());

        // Valid newer payload accepted
        assert!(
            source
                .refresh_from_bytes(newer_payload, &newer_sig, &[pub_key])
                .unwrap()
        );
        assert_eq!(source.status_json()["bundleVersion"], 101);
        assert_eq!(source.status_json()["source"], "remote_signed");
        assert!(source.status_json()["lastError"].is_null());
        let snap = source.bundle_snapshot();
        assert_eq!(
            snap.day_type(NaiveDate::from_ymd_opt(2027, 1, 30).unwrap()),
            Some("workingDay")
        );

        // Downgrade to v100 rejected, v101 preserved
        assert!(
            source
                .refresh_from_bytes(initial_payload, &initial_sig, &[pub_key])
                .is_err()
        );
        assert_eq!(source.status_json()["bundleVersion"], 101);
    }
}

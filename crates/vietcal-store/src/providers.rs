mod caldav;

use super::*;
use events::{Snapshot, parse_feed, parse_ics};
use reqwest::{Response, StatusCode, Url};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

/// A transient credential. Intentionally has no Debug or Serialize implementation.
pub struct Secret(String);

impl Secret {
    pub fn new(value: impl Into<String>) -> Self {
        Self(value.into())
    }
}

pub enum ConnectRequest {
    GoogleFeed {
        label: String,
        url: Secret,
    },
    OutlookFeed {
        label: String,
        url: Secret,
    },
    Feed {
        label: String,
        url: Secret,
    },
    ICloud {
        username: String,
        app_password: Secret,
    },
    CalDav {
        server: Secret,
        username: String,
        password: Secret,
    },
}

#[derive(Serialize, Deserialize)]
#[serde(tag = "source", rename_all = "snake_case")]
enum Credential {
    Feed {
        url: String,
    },
    CalDav {
        server: String,
        username: String,
        password: String,
    },
}

enum PreparedLink {
    Feed(RemoteCalendar, Subscription),
    CalDav(Vec<RemoteCalendar>),
}

pub(super) struct RemoteCalendar {
    pub locator: String,
    pub label: String,
}

pub(super) struct Subscription {
    pub changes: Vec<RemoteChange>,
    pub cursor: Option<String>,
    pub full: bool,
}

pub(super) struct RemoteChange {
    pub remote_id: String,
    pub snapshot: Option<Snapshot>,
}

pub(super) enum Adapter {
    Feed(Url),
    CalDav(caldav::Session),
}

fn entry(account: AccountId) -> Result<keyring::Entry, StoreError> {
    keyring::Entry::new("VietCalendar.account", &account.to_string())
        .map_err(|_| StoreError::KeychainLocked)
}

fn fingerprint(value: impl AsRef<[u8]>) -> String {
    format!("{:x}", Sha256::digest(value))
}

fn https_url(input: &str) -> Result<Url, StoreError> {
    let parsed = Url::parse(input).map_err(|_| StoreError::InvalidSource)?;
    if parsed.scheme() != "https"
        || parsed.host().is_none()
        || !parsed.username().is_empty()
        || parsed.password().is_some()
        || parsed.fragment().is_some()
    {
        return Err(StoreError::InvalidSource);
    }
    Ok(parsed)
}

pub(super) async fn send(builder: reqwest::RequestBuilder) -> Result<Response, StoreError> {
    let response = builder.send().await.map_err(|_| StoreError::Offline)?;
    match response.status() {
        StatusCode::UNAUTHORIZED => Err(StoreError::ReauthRequired),
        StatusCode::TOO_MANY_REQUESTS | StatusCode::SERVICE_UNAVAILABLE => {
            let delay = response
                .headers()
                .get(reqwest::header::RETRY_AFTER)
                .and_then(|val| val.to_str().ok())
                .and_then(|val| {
                    val.parse::<u64>().ok().or_else(|| {
                        chrono::DateTime::parse_from_rfc2822(val).ok().map(|time| {
                            (time.timestamp() - chrono::Utc::now().timestamp()).max(0) as u64
                        })
                    })
                });
            Err(delay
                .map(|s| StoreError::RetryAfter(Duration::from_secs(s)))
                .unwrap_or(StoreError::Offline))
        }
        status if status.is_server_error() => Err(StoreError::Offline),
        _ => Ok(response),
    }
}

async fn bounded_text(mut response: Response) -> Result<String, StoreError> {
    const MAX_BYTES: usize = 16 * 1024 * 1024;
    let mut data = Vec::new();
    while let Some(chunk) = response.chunk().await.map_err(|_| StoreError::Offline)? {
        if data.len() + chunk.len() > MAX_BYTES {
            return Err(StoreError::InvalidSource);
        }
        data.extend_from_slice(&chunk);
    }
    String::from_utf8(data).map_err(|_| StoreError::InvalidSource)
}

async fn feed(http: &reqwest::Client, url: Url) -> Result<Subscription, StoreError> {
    let mut current = url;
    for _ in 0..4 {
        let response = send(http.get(current.clone())).await?;
        if response.status().is_redirection() {
            let location = response
                .headers()
                .get(reqwest::header::LOCATION)
                .and_then(|value| value.to_str().ok())
                .ok_or(StoreError::InvalidSource)?;
            let next = current
                .join(location)
                .map_err(|_| StoreError::InvalidSource)?;
            current = https_url(next.as_str())?;
            continue;
        }
        return feed_snapshot(response).await;
    }
    Err(StoreError::InvalidSource)
}

async fn feed_snapshot(response: Response) -> Result<Subscription, StoreError> {
    if !response.status().is_success() {
        return Err(StoreError::InvalidSource);
    }
    let source = bounded_text(response).await?;
    let changes = parse_feed(&source)?
        .into_iter()
        .map(|(remote_id, snapshot)| RemoteChange {
            remote_id,
            snapshot: Some(snapshot),
        })
        .collect();
    Ok(Subscription {
        changes,
        cursor: None,
        full: true,
    })
}

impl Store {
    pub async fn connect(&self, request: ConnectRequest) -> Result<AccountId, StoreError> {
        match request {
            ConnectRequest::GoogleFeed { label, url } => {
                self.connect_feed(Provider::GoogleFeed, label, url).await
            }
            ConnectRequest::OutlookFeed { label, url } => {
                self.connect_feed(Provider::OutlookFeed, label, url).await
            }
            ConnectRequest::Feed { label, url } => {
                self.connect_feed(Provider::Feed, label, url).await
            }
            ConnectRequest::ICloud {
                username,
                app_password,
            } => {
                self.connect_dav(
                    Provider::ICloud,
                    Secret::new("https://caldav.icloud.com/"),
                    username,
                    app_password,
                )
                .await
            }
            ConnectRequest::CalDav {
                server,
                username,
                password,
            } => {
                self.connect_dav(Provider::CalDav, server, username, password)
                    .await
            }
        }
    }

    async fn connect_feed(
        &self,
        provider: Provider,
        label: String,
        url: Secret,
    ) -> Result<AccountId, StoreError> {
        let label = label.trim();
        if label.is_empty() {
            return Err(StoreError::InvalidSource);
        }
        let url = url.0.trim();
        let parsed = match url.strip_prefix("webcal://") {
            Some(address) => https_url(&format!("https://{address}"))?,
            None => https_url(url)?,
        };
        let snapshot = feed(&self.0.http, parsed.clone()).await?;
        self.register_source(
            provider,
            &fingerprint(parsed.as_str()),
            label,
            &Credential::Feed {
                url: parsed.to_string(),
            },
            PreparedLink::Feed(
                RemoteCalendar {
                    locator: "feed".into(),
                    label: label.into(),
                },
                snapshot,
            ),
        )
        .await
    }

    async fn connect_dav(
        &self,
        provider: Provider,
        server: Secret,
        username: String,
        password: Secret,
    ) -> Result<AccountId, StoreError> {
        let session = caldav::Session::new(https_url(&server.0)?, username, password.0)?;
        let (principal, calendars) = session.discover(&self.0.http).await?;
        let identity = fingerprint(principal.as_str());
        let label = session.username.clone();
        let cred = Credential::CalDav {
            server: session.server.to_string(),
            username: session.username,
            password: session.password,
        };
        self.register_source(
            provider,
            &identity,
            &label,
            &cred,
            PreparedLink::CalDav(calendars),
        )
        .await
    }

    pub(super) fn adapter(&self, account: AccountId) -> Result<Adapter, StoreError> {
        let credential = entry(account)?
            .get_password()
            .map_err(|error| match error {
                keyring::Error::NoEntry => StoreError::ReauthRequired,
                _ => StoreError::KeychainLocked,
            })?;
        Ok(match serde_json::from_str(&credential)? {
            Credential::Feed { url } => Adapter::Feed(https_url(&url)?),
            Credential::CalDav {
                server,
                username,
                password,
            } => Adapter::CalDav(caldav::Session::new(
                https_url(&server)?,
                username,
                password,
            )?),
        })
    }

    async fn register_source(
        &self,
        provider: Provider,
        identity: &str,
        label: &str,
        credential: &Credential,
        prepared: PreparedLink,
    ) -> Result<AccountId, StoreError> {
        let account: AccountId = {
            let db = self.db()?;
            let id: Option<String> = db
                .query_row(
                    "SELECT id FROM account WHERE provider=?1 AND identity=?2",
                    params![provider.key(), identity],
                    |row| row.get(0),
                )
                .optional()?;
            id.map(|id| id.parse())
                .transpose()?
                .unwrap_or_else(|| AccountId(Uuid::new_v4()))
        };
        let lock = self.sync_lock(account)?;
        let mut progress = lock.lock().await;
        let mut db = self.db()?;
        let tx = db.transaction()?;
        tx.execute("INSERT INTO account(id,provider,label,identity) VALUES (?1,?2,?3,?4) ON CONFLICT(id) DO UPDATE SET label=excluded.label",
            params![account.to_string(),provider.key(),label,identity])?;
        let refreshed = match prepared {
            PreparedLink::Feed(calendar, snapshot) => {
                sync::install_snapshot(&tx, account, calendar, snapshot)?;
                sync::mark_success(&tx, account)?;
                true
            }
            PreparedLink::CalDav(calendars) => {
                sync::install_calendars(&tx, account, calendars)?;
                false
            }
        };
        let entry = entry(account)?;
        let old = match entry.get_password() {
            Ok(value) => Some(value),
            Err(keyring::Error::NoEntry) => None,
            Err(_) => return Err(StoreError::KeychainLocked),
        };
        entry
            .set_password(&serde_json::to_string(credential)?)
            .map_err(|_| StoreError::KeychainLocked)?;
        if let Err(error) = tx.commit() {
            if let Some(previous) = old {
                let _ = entry.set_password(&previous);
            } else {
                let _ = entry.delete_credential();
            }
            return Err(error.into());
        }
        if refreshed {
            progress.result = Some(Ok(()));
            progress.after = std::time::Instant::now().checked_add(self.0.config.refresh_interval);
        } else {
            progress.after = None;
        }
        drop(progress);
        self.notify(StoreChange::Account(account));
        Ok(account)
    }

    pub async fn remove(&self, account: AccountId) -> Result<(), StoreError> {
        if account == DEVICE_ACCOUNT {
            return Err(StoreError::ReadOnly);
        }
        let lock = self.sync_lock(account)?;
        let _guard = lock.lock().await;
        let mut db = self.db()?;
        let tx = db.transaction()?;
        tx.execute("DELETE FROM account WHERE id=?1", [account.to_string()])?;
        tx.commit()?;
        // Removal must work without a usable keychain: delete the credential best-effort and warn.
        match entry(account).map(|entry| entry.delete_credential()) {
            Ok(Ok(())) | Ok(Err(keyring::Error::NoEntry)) => {}
            Ok(Err(_)) | Err(_) => {
                eprintln!(
                    "[vietcal-store] warning: could not delete a stored credential from the OS keychain"
                );
            }
        }
        self.notify(StoreChange::Account(account));
        Ok(())
    }
}

impl Adapter {
    pub(super) async fn pull(
        &self,
        http: &reqwest::Client,
        locator: &str,
        cursor: Option<&str>,
    ) -> Result<Subscription, StoreError> {
        match self {
            Self::Feed(url) => feed(http, url.clone()).await,
            Self::CalDav(session) => session.pull(http, locator, cursor).await,
        }
    }
}

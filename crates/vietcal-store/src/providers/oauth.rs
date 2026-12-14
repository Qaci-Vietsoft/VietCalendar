use super::*;
use base64::{Engine as _, engine::general_purpose::URL_SAFE_NO_PAD};
use serde_json::Value;
use std::time::Instant;
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::TcpListener,
    sync::oneshot,
};

pub(crate) struct Access {
    pub token: String,
    expires: Instant,
}

struct Config {
    provider: Provider,
    authorize: Url,
    token: Url,
    scope: String,
    client_id: String,
}

fn configured(runtime: &str, built: Option<&str>) -> Result<String, StoreError> {
    configured_value(std::env::var(runtime).ok().as_deref(), built)
}

fn configured_value(runtime: Option<&str>, built: Option<&str>) -> Result<String, StoreError> {
    runtime
        .into_iter()
        .chain(built)
        .map(str::trim)
        .find(|value| !value.is_empty())
        .map(str::to_owned)
        .ok_or(StoreError::NotConfigured)
}

impl Config {
    fn new(provider: Provider) -> Result<Self, StoreError> {
        let client_id = match provider {
            Provider::Google => configured(
                "VIETCAL_GOOGLE_CLIENT_ID",
                option_env!("VIETCAL_GOOGLE_CLIENT_ID"),
            )?,
            Provider::Microsoft => {
                configured("VIETCAL_MS_CLIENT_ID", option_env!("VIETCAL_MS_CLIENT_ID"))?
            }
            _ => return Err(StoreError::InvalidSource),
        };
        Self::for_client(provider, client_id)
    }

    fn for_client(provider: Provider, client_id: String) -> Result<Self, StoreError> {
        let (authorize, token, scope) = match provider {
            Provider::Google => (
                "https://accounts.google.com/o/oauth2/v2/auth",
                "https://oauth2.googleapis.com/token",
                "https://www.googleapis.com/auth/calendar openid email",
            ),
            Provider::Microsoft => (
                "https://login.microsoftonline.com/common/oauth2/v2.0/authorize",
                "https://login.microsoftonline.com/common/oauth2/v2.0/token",
                "https://graph.microsoft.com/Calendars.ReadWrite offline_access openid email",
            ),
            _ => return Err(StoreError::InvalidSource),
        };
        Ok(Self {
            provider,
            authorize: https_url(authorize)?,
            token: https_url(token)?,
            scope: scope.into(),
            client_id,
        })
    }

    fn organization(&mut self) {
        self.scope.push_str(match self.provider {
            // Installed Google clients request the union of scopes at the explicit upgrade.
            Provider::Google => " https://www.googleapis.com/auth/directory.readonly",
            Provider::Microsoft => " https://graph.microsoft.com/User.ReadBasic.All https://graph.microsoft.com/Calendars.Read.Shared",
            _ => "",
        });
    }

    fn authorization(&self, redirect: &Url, verifier: &str, state: &str) -> Url {
        let mut url = self.authorize.clone();
        url.query_pairs_mut().extend_pairs([
            ("response_type", "code"),
            ("client_id", &self.client_id),
            ("redirect_uri", redirect.as_str()),
            ("scope", &self.scope),
            ("state", state),
            ("code_challenge_method", "S256"),
            (
                "code_challenge",
                &URL_SAFE_NO_PAD.encode(Sha256::digest(verifier)),
            ),
        ]);
        if self.provider == Provider::Google {
            url.query_pairs_mut().extend_pairs([
                ("access_type", "offline"),
                ("prompt", "consent select_account"),
            ]);
        } else {
            url.query_pairs_mut()
                .append_pair("prompt", "select_account");
        }
        url
    }

    async fn exchange(
        &self,
        http: &reqwest::Client,
        mut form: Vec<(&str, &str)>,
    ) -> Result<Token, StoreError> {
        form.push(("client_id", &self.client_id));
        let google_secret = (self.provider == Provider::Google)
            .then(|| {
                configured(
                    "VIETCAL_GOOGLE_CLIENT_SECRET",
                    option_env!("VIETCAL_GOOGLE_CLIENT_SECRET"),
                )
            })
            .and_then(Result::ok);
        if let Some(secret) = &google_secret {
            form.push(("client_secret", secret));
        }
        if self.provider == Provider::Microsoft {
            form.push(("scope", &self.scope));
        }
        let result = send(http.post(self.token.clone()).form(&form)).await?;
        if !result.status().is_success() {
            let error: Value = json_response_body(result).await?;
            return Err(match error["error"].as_str() {
                Some(
                    "invalid_grant" | "interaction_required" | "consent_required" | "invalid_scope",
                ) => StoreError::ReauthRequired,
                Some("invalid_client" | "unauthorized_client") => StoreError::NotConfigured,
                _ => StoreError::InvalidSource,
            });
        }
        json_response_body(result).await
    }
}

#[derive(Deserialize)]
struct Token {
    access_token: String,
    expires_in: u64,
    refresh_token: Option<String>,
    id_token: Option<String>,
    scope: Option<String>,
}

impl Token {
    fn claims(&self) -> Result<Value, StoreError> {
        let payload = self
            .id_token
            .as_deref()
            .and_then(|jwt| jwt.split('.').nth(1))
            .ok_or(StoreError::InvalidSource)?;
        Ok(serde_json::from_slice(
            &URL_SAFE_NO_PAD
                .decode(payload)
                .map_err(|_| StoreError::InvalidSource)?,
        )?)
    }

    fn has_scope(&self, expected: &str) -> bool {
        self.scope
            .as_deref()
            .unwrap_or_default()
            .split_ascii_whitespace()
            .any(|scope| {
                scope
                    .trim_start_matches("https://graph.microsoft.com/")
                    .eq_ignore_ascii_case(expected)
            })
    }

    fn org_granted(&self, provider: Provider) -> bool {
        match provider {
            Provider::Google => {
                self.has_scope("https://www.googleapis.com/auth/directory.readonly")
            }
            Provider::Microsoft => {
                self.has_scope("User.ReadBasic.All") && self.has_scope("Calendars.Read.Shared")
            }
            _ => false,
        }
    }

    fn access(&self) -> Access {
        Access {
            token: self.access_token.clone(),
            expires: Instant::now()
                + Duration::from_secs(self.expires_in.min(86400).saturating_sub(60)),
        }
    }
}

fn random() -> String {
    format!("{}{}", Uuid::new_v4().simple(), Uuid::new_v4().simple())
}

async fn callback(
    listener: TcpListener,
    redirect: &Url,
    state: &str,
) -> Result<String, StoreError> {
    let (mut stream, _) = listener.accept().await.map_err(|_| StoreError::Offline)?;
    let mut request = Vec::new();
    let mut chunk = [0; 512];
    while !request.windows(2).any(|bytes| bytes == b"\r\n") {
        let read = stream
            .read(&mut chunk)
            .await
            .map_err(|_| StoreError::Cancelled)?;
        if read == 0 || request.len() >= 8192 {
            return Err(StoreError::Cancelled);
        }
        request.extend_from_slice(&chunk[..read]);
    }
    let code = parse_callback(&request, redirect, state);
    let (status, body) = if code.is_ok() {
        (
            "200 OK",
            "Đã nhận phản hồi. Quay lại VietCalendar để tiếp tục.",
        )
    } else {
        (
            "400 Bad Request",
            "Kết nối đã hủy. Quay lại VietCalendar để thử lại.",
        )
    };
    let response = format!(
        "HTTP/1.1 {status}\r\nContent-Type: text/plain; charset=utf-8\r\nCache-Control: no-store\r\nReferrer-Policy: no-referrer\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
    let _ = stream.write_all(response.as_bytes()).await;
    code
}

fn parse_callback(request: &[u8], redirect: &Url, state: &str) -> Result<String, StoreError> {
    let head = std::str::from_utf8(request).map_err(|_| StoreError::Cancelled)?;
    let mut parts = head
        .lines()
        .next()
        .unwrap_or_default()
        .split_ascii_whitespace();
    let Some(target) = parts
        .next()
        .filter(|method| *method == "GET")
        .and_then(|_| parts.next())
        .filter(|target| target.starts_with('/') && !target.starts_with("//"))
    else {
        return Err(StoreError::Cancelled);
    };
    let url = redirect.join(target).map_err(|_| StoreError::Cancelled)?;
    if url.origin() != redirect.origin() || url.path() != redirect.path() {
        return Err(StoreError::Cancelled);
    }
    let mut states = url.query_pairs().filter(|(name, _)| name == "state");
    if states.next().is_none_or(|(_, value)| value != state) || states.next().is_some() {
        return Err(StoreError::Cancelled);
    }
    if let Some((_, error)) = url.query_pairs().find(|(name, _)| name == "error") {
        let admin = matches!(
            error.as_ref(),
            "admin_policy_enforced" | "admin_consent_required"
        ) || url
            .query_pairs()
            .any(|(name, value)| name == "error_description" && value.starts_with("AADSTS90094:"));
        return Err(if admin {
            StoreError::ReadOnly
        } else {
            StoreError::Cancelled
        });
    }
    let mut codes = url.query_pairs().filter(|(name, _)| name == "code");
    let (_, code) = codes
        .next()
        .filter(|(_, code)| !code.is_empty())
        .ok_or(StoreError::Cancelled)?;
    if codes.next().is_some() {
        return Err(StoreError::Cancelled);
    }
    Ok(code.into_owned())
}

impl Store {
    pub(crate) async fn begin_oauth(&self, provider: Provider) -> Result<ConnectStep, StoreError> {
        self.begin_oauth_for(provider, None).await
    }

    pub(crate) async fn begin_oauth_for(
        &self,
        provider: Provider,
        target: Option<AccountId>,
    ) -> Result<ConnectStep, StoreError> {
        let mut config = Config::new(provider)?;
        if target.is_some() {
            config.organization();
        }
        let listener = TcpListener::bind(("127.0.0.1", 0))
            .await
            .map_err(|_| StoreError::Offline)?;
        let port = listener
            .local_addr()
            .map_err(|_| StoreError::Offline)?
            .port();
        let host = if provider == Provider::Google {
            "127.0.0.1"
        } else {
            "localhost"
        };
        let redirect =
            Url::parse(&format!("http://{host}:{port}/")).map_err(|_| StoreError::InvalidSource)?;
        let state = random();
        let verifier = random();
        open::that_detached(config.authorization(&redirect, &verifier, &state).as_str())
            .map_err(|_| StoreError::InvalidSource)?;
        let attempt = AttemptId(Uuid::new_v4());
        let (cancel, mut cancelled) = oneshot::channel();
        self.0
            .attempts
            .lock()
            .map_err(|_| StoreError::Storage)?
            .insert(attempt, cancel);
        let store = self.clone();
        tokio::spawn(async move {
            let connect = async {
                let code = callback(listener, &redirect, &state).await?;
                let token = config
                    .exchange(
                        &store.0.http,
                        vec![
                            ("grant_type", "authorization_code"),
                            ("code", &code),
                            ("redirect_uri", redirect.as_str()),
                            ("code_verifier", &verifier),
                        ],
                    )
                    .await?;
                match target {
                    Some(account) => {
                        store
                            .finish_org_oauth(config.provider, account, token)
                            .await
                    }
                    None => store.finish_oauth(config.provider, token).await,
                }
            };
            let result = tokio::select! {
                biased;
                _ = &mut cancelled => Err(StoreError::Cancelled),
                result = tokio::time::timeout(Duration::from_secs(180), connect) => result.unwrap_or(Err(StoreError::Cancelled)),
            };
            if let Some(account) = target
                && result.as_ref().err() == Some(&StoreError::ReadOnly)
            {
                let _ = store.set_org_restricted(account, true);
            }
            if let Ok(mut active) = store.0.attempts.lock() {
                active.remove(&attempt);
            }
            store.notify(StoreChange::Connect(attempt, result));
        });
        Ok(ConnectStep::BrowserOpened(attempt))
    }

    async fn finish_org_oauth(
        &self,
        provider: Provider,
        account: AccountId,
        token: Token,
    ) -> Result<ConnectStep, StoreError> {
        let claims = token.claims()?;
        let issuer = claims["iss"].as_str().ok_or(StoreError::InvalidSource)?;
        let subject = claims["sub"].as_str().ok_or(StoreError::InvalidSource)?;
        let work = work_identity(provider, &claims)?;
        if !work {
            return Err(StoreError::InvalidSource);
        }
        let identity = fingerprint(format!("{issuer}:{subject}"));
        let _linking = self.0.linking.lock().await;
        let oauth_lock = self.oauth_lock(account)?;
        let _refresh = oauth_lock.lock().await;
        let linked: String = self.db()?.query_row(
            "SELECT identity FROM account WHERE id=?1 AND provider=?2",
            params![account.to_string(), provider.key()],
            |row| row.get(0),
        )?;
        if linked != identity {
            return Err(StoreError::InvalidSource);
        }
        let base_scope = if provider == Provider::Google {
            "https://www.googleapis.com/auth/calendar"
        } else {
            "Calendars.ReadWrite"
        };
        if !token.org_granted(provider) || !token.has_scope(base_scope) {
            return Err(StoreError::ReauthRequired);
        }
        let access = token.access();
        let refresh_token = match token.refresh_token {
            Some(value) => value,
            None if provider == Provider::Microsoft => stored_refresh(account)?,
            None => return Err(StoreError::ReauthRequired),
        };
        entry(account)?
            .set_password(&serde_json::to_string(&Credential::OAuth {
                refresh_token,
            })?)
            .map_err(|_| StoreError::KeychainLocked)?;
        self.record_org_capability(account, true, true)?;
        self.set_org_restricted(account, false)?;
        self.0
            .access
            .lock()
            .map_err(|_| StoreError::Storage)?
            .insert(account, access);
        self.notify(StoreChange::Account(account));
        Ok(ConnectStep::Connected(account))
    }

    async fn finish_oauth(
        &self,
        provider: Provider,
        token: Token,
    ) -> Result<ConnectStep, StoreError> {
        // Claims arrived directly from the configured HTTPS token endpoint. They only
        // label and match a local account; provider requests authorize via the access token.
        let claims = token.claims()?;
        let work = work_identity(provider, &claims)?;
        let granted = token.org_granted(provider);
        let subject = claims["sub"].as_str().ok_or(StoreError::InvalidSource)?;
        let issuer = claims["iss"].as_str().ok_or(StoreError::InvalidSource)?;
        let label = claims["email"]
            .as_str()
            .or_else(|| claims["preferred_username"].as_str())
            .unwrap_or(if provider == Provider::Google {
                "Google"
            } else {
                "Microsoft"
            });
        let access = token.access();
        let session = cloud::Session::new(provider, access.token.clone())?;
        let calendars = session.discover(&self.0.http).await?;
        let single = calendars.len() == 1;
        let refresh_token = token.refresh_token.ok_or(StoreError::ReauthRequired)?;
        let id = self
            .register_source(
                provider,
                &fingerprint(format!("{issuer}:{subject}")),
                label,
                &Credential::OAuth { refresh_token },
                PreparedLink::Calendars(calendars),
            )
            .await?;
        self.record_org_capability(id, work, granted)?;
        self.0
            .access
            .lock()
            .map_err(|_| StoreError::Storage)?
            .insert(id, access);
        if single {
            self.schedule_refresh(id, false);
            Ok(ConnectStep::Connected(id))
        } else {
            Ok(ConnectStep::NeedsCalendarChoice(id))
        }
    }

    pub(super) async fn access_token(
        &self,
        account: AccountId,
        provider: Provider,
    ) -> Result<String, StoreError> {
        let oauth_lock = self.oauth_lock(account)?;
        let _refresh = oauth_lock.lock().await;
        if let Some(token) = self
            .0
            .access
            .lock()
            .map_err(|_| StoreError::Storage)?
            .get(&account)
            .filter(|entry| entry.expires > Instant::now())
            .map(|entry| entry.token.clone())
        {
            return Ok(token);
        }
        let refresh_token = stored_refresh(account)?;
        let mut previous = self.org_capability(account)?;
        let mut config = Config::new(provider)?;
        if previous == Some((true, true)) {
            config.organization();
        }
        let form = || {
            vec![
                ("grant_type", "refresh_token"),
                ("refresh_token", refresh_token.as_str()),
            ]
        };
        let token = match config.exchange(&self.0.http, form()).await {
            Err(StoreError::ReauthRequired)
                if provider == Provider::Microsoft && previous == Some((true, true)) =>
            {
                let token = Config::new(provider)?
                    .exchange(&self.0.http, form())
                    .await?;
                previous = Some((true, false));
                self.record_org_capability(account, true, false)?;
                token
            }
            result => result?,
        };
        if let Some(rotated) = &token.refresh_token {
            entry(account)?
                .set_password(&serde_json::to_string(&Credential::OAuth {
                    refresh_token: rotated.clone(),
                })?)
                .map_err(|_| StoreError::KeychainLocked)?;
        }
        let granted = token
            .scope
            .as_ref()
            .map_or(previous.is_some_and(|(_, granted)| granted), |_| {
                token.org_granted(provider)
            });
        if let Ok(claims) = token.claims() {
            self.record_org_capability(account, work_identity(provider, &claims)?, granted)?;
        } else if let Some((work, _)) = previous {
            self.record_org_capability(account, work, granted)?;
        } else if provider == Provider::Google {
            let response = send(
                self.0
                    .http
                    .get("https://openidconnect.googleapis.com/v1/userinfo")
                    .bearer_auth(&token.access_token),
            )
            .await;
            if let Ok(response) = response
                && let Ok(claims) = json_response::<Value>(response).await
            {
                self.record_org_capability(account, work_identity(provider, &claims)?, granted)?;
            }
        }
        let access = token.access();
        let value = access.token.clone();
        self.0
            .access
            .lock()
            .map_err(|_| StoreError::Storage)?
            .insert(account, access);
        Ok(value)
    }
}

fn stored_refresh(account: AccountId) -> Result<String, StoreError> {
    let credential = entry(account)?
        .get_password()
        .map_err(|error| match error {
            keyring::Error::NoEntry => StoreError::ReauthRequired,
            _ => StoreError::KeychainLocked,
        })?;
    match serde_json::from_str(&credential)? {
        Credential::OAuth { refresh_token } => Ok(refresh_token),
        _ => Err(StoreError::InvalidSource),
    }
}

fn work_identity(provider: Provider, claims: &Value) -> Result<bool, StoreError> {
    match provider {
        Provider::Google => Ok(claims["email_verified"] == true
            && claims["hd"].as_str().is_some_and(|d| !d.is_empty())),
        Provider::Microsoft => {
            let tenant: Uuid = claims["tid"]
                .as_str()
                .ok_or(StoreError::InvalidSource)?
                .parse()?;
            Ok(tenant != Uuid::from_u128(0x9188040d6c674c5bb11236a304b66dad))
        }
        _ => Err(StoreError::InvalidSource),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::providers::cloud::tests::mock;
    use tokio::net::TcpStream;

    #[test]
    fn organization_consent_keeps_calendar_scope_and_requires_both_graph_grants() {
        let google = serde_json::json!({"email_verified": true, "hd": "example.test"});
        assert!(work_identity(Provider::Google, &google).unwrap());
        assert!(
            !work_identity(
                Provider::Google,
                &serde_json::json!({"email_verified": true})
            )
            .unwrap()
        );
        assert!(
            !work_identity(
                Provider::Microsoft,
                &serde_json::json!({"tid":"9188040d-6c67-4c5b-b112-36a304b66dad"})
            )
            .unwrap()
        );
        let redirect = Url::parse("http://localhost:1234/").unwrap();
        for provider in [Provider::Google, Provider::Microsoft] {
            let mut config = Config::for_client(provider, "client".into()).unwrap();
            let original = config.scope.clone();
            config.organization();
            let url = config.authorization(&redirect, "test-verifier", "test-state");
            let scopes = url
                .query_pairs()
                .find_map(|(key, value)| (key == "scope").then_some(value))
                .unwrap();
            assert!(scopes.starts_with(&original));
            let payload =
                serde_json::json!({"access_token":"token","expires_in":3600,"scope":scopes});
            let token: Token = serde_json::from_value(payload).unwrap();
            assert!(token.org_granted(provider));
        }
        let partial: Token = serde_json::from_value(serde_json::json!({
            "access_token":"ignored","expires_in":3600,"scope":"Calendars.ReadWrite User.ReadBasic.All"
        })).unwrap();
        assert!(!partial.org_granted(Provider::Microsoft));
        let admin = b"GET /?state=test-state&error=admin_policy_enforced HTTP/1.1";
        assert_eq!(
            parse_callback(admin, &redirect, "test-state"),
            Err(StoreError::ReadOnly)
        );
    }

    #[test]
    fn configured_values_trim_whitespace_and_prefer_runtime() {
        assert_eq!(
            configured_value(Some(" runtime-client\n"), Some("embedded-client")).unwrap(),
            "runtime-client"
        );
        assert_eq!(
            configured_value(Some(" \t"), Some(" embedded-client\r\n")).unwrap(),
            "embedded-client"
        );
        assert!(matches!(
            configured_value(None, Some(" \n")),
            Err(StoreError::NotConfigured)
        ));
    }

    #[test]
    fn authorization_requests_calendar_write_scopes() {
        let redirect = Url::parse("http://localhost:1234/").unwrap();
        for (provider, expected) in [
            (
                Provider::Google,
                "https://www.googleapis.com/auth/calendar openid email",
            ),
            (
                Provider::Microsoft,
                "https://graph.microsoft.com/Calendars.ReadWrite offline_access openid email",
            ),
        ] {
            let config = Config::for_client(provider, "test-client".into()).unwrap();
            let url = config.authorization(&redirect, "verifier", "state");
            let (_, scope) = url.query_pairs().find(|(name, _)| name == "scope").unwrap();
            assert_eq!(scope, expected);
        }
    }

    #[tokio::test]
    async fn loopback_pkce_and_code_exchange() {
        let (token_url, requests) = mock(vec![(
            "200 OK",
            serde_json::json!({"access_token":"access","refresh_token":"refresh","expires_in":3600}).to_string(),
        )]).await;
        let config = Config {
            provider: Provider::Google,
            authorize: Url::parse("https://example.test/authorize").unwrap(),
            token: token_url,
            scope: "calendar openid email".into(),
            client_id: "client".into(),
        };
        let listener = TcpListener::bind(("127.0.0.1", 0)).await.unwrap();
        let address = listener.local_addr().unwrap();
        let redirect = Url::parse(&format!("http://{address}/")).unwrap();
        let auth = config.authorization(&redirect, "pkce-verifier", "state-value");
        assert!(
            auth.query_pairs()
                .any(|(key, value)| key == "code_challenge_method" && value == "S256")
        );
        assert!(!auth.as_str().contains("pkce-verifier"));
        let browser = tokio::spawn(async move {
            let mut socket = TcpStream::connect(address).await.unwrap();
            socket.write_all(b"GET /?code=callback-code&state=state-value HTTP/1.1\r\nHost: localhost\r\n\r\n").await.unwrap();
            let mut bytes = Vec::new();
            socket.read_to_end(&mut bytes).await.unwrap();
            assert!(bytes.starts_with(b"HTTP/1.1 200 OK"));
        });
        let code = callback(listener, &redirect, "state-value").await.unwrap();
        browser.await.unwrap();
        let token = config
            .exchange(
                &reqwest::Client::new(),
                vec![
                    ("grant_type", "authorization_code"),
                    ("code", &code),
                    ("redirect_uri", redirect.as_str()),
                    ("code_verifier", "pkce-verifier"),
                ],
            )
            .await
            .unwrap();
        assert_eq!(token.refresh_token.as_deref(), Some("refresh"));
        let requests = requests.await.unwrap();
        assert!(requests[0].contains("code_verifier=pkce-verifier"));
        assert!(requests[0].contains("code=callback-code"));
    }

    #[test]
    fn callback_rejects_wrong_state_and_denied_consent() {
        let redirect = Url::parse("http://127.0.0.1:1234/").unwrap();
        for target in [
            "/?code=a&state=wrong",
            "/?code=a&state=right&state=wrong",
            "/?error=access_denied&state=right",
            "//example.com/?code=a&state=right",
        ] {
            let request = format!("GET {target} HTTP/1.1\r\n");
            assert_eq!(
                parse_callback(request.as_bytes(), &redirect, "right"),
                Err(StoreError::Cancelled)
            );
        }
    }
}

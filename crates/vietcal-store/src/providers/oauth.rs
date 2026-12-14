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
    scope: &'static str,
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
            scope,
            client_id,
        })
    }

    fn authorization(&self, redirect: &Url, verifier: &str, state: &str) -> Url {
        let mut url = self.authorize.clone();
        url.query_pairs_mut().extend_pairs([
            ("response_type", "code"),
            ("client_id", &self.client_id),
            ("redirect_uri", redirect.as_str()),
            ("scope", self.scope),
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
            form.push(("scope", self.scope));
        }
        let result = send(http.post(self.token.clone()).form(&form)).await?;
        if !result.status().is_success() {
            let error: Value = json_response_body(result).await?;
            return Err(match error["error"].as_str() {
                Some("invalid_grant" | "interaction_required") => StoreError::ReauthRequired,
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
}

impl Token {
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
    if states.next().is_none_or(|(_, value)| value != state)
        || states.next().is_some()
        || url.query_pairs().any(|(name, _)| name == "error")
    {
        return Err(StoreError::Cancelled);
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
        let config = Config::new(provider)?;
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
                store.finish_oauth(config.provider, token).await
            };
            let result = tokio::select! {
                biased;
                _ = &mut cancelled => Err(StoreError::Cancelled),
                result = tokio::time::timeout(Duration::from_secs(180), connect) => result.unwrap_or(Err(StoreError::Cancelled)),
            };
            if let Ok(mut active) = store.0.attempts.lock() {
                active.remove(&attempt);
            }
            store.notify(StoreChange::Connect(attempt, result));
        });
        Ok(ConnectStep::BrowserOpened(attempt))
    }

    async fn finish_oauth(
        &self,
        provider: Provider,
        token: Token,
    ) -> Result<ConnectStep, StoreError> {
        // Claims arrived directly from the configured HTTPS token endpoint. They only
        // label and match a local account; provider requests authorize via the access token.
        let claims: Value = serde_json::from_slice(
            &URL_SAFE_NO_PAD
                .decode(
                    token
                        .id_token
                        .as_deref()
                        .and_then(|jwt| jwt.split('.').nth(1))
                        .ok_or(StoreError::InvalidSource)?,
                )
                .map_err(|_| StoreError::InvalidSource)?,
        )?;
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
        refresh_token: String,
    ) -> Result<String, StoreError> {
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
        let token = Config::new(provider)?
            .exchange(
                &self.0.http,
                vec![
                    ("grant_type", "refresh_token"),
                    ("refresh_token", &refresh_token),
                ],
            )
            .await?;
        if let Some(rotated) = &token.refresh_token {
            entry(account)?
                .set_password(&serde_json::to_string(&Credential::OAuth {
                    refresh_token: rotated.clone(),
                })?)
                .map_err(|_| StoreError::KeychainLocked)?;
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::providers::cloud::tests::mock;
    use tokio::net::TcpStream;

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
            scope: "calendar openid email",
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

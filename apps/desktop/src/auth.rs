//! F-Eco SSO (launch code + browser PKCE), OS keychain token storage, and local dev login.

use std::sync::{Arc, Mutex, mpsc};
use tokio::runtime::Handle;
use vietcal_client::{Client, Credentials, User};

const KEYRING_SERVICE: &str = "vietcalendar-desktop";
const KEYRING_USER: &str = "feco-refresh-token";
pub const DEFAULT_FECO_SCOPES: &str = "openid offline_access profile email";

pub fn feco_config_from_env() -> fsdk::Result<fsdk::Config> {
    let cfg = fsdk::Config::from_env()?;
    let custom_scopes = std::env::var("FSDK_SCOPES").ok();
    Ok(apply_default_scopes(cfg, custom_scopes.as_deref()))
}

fn merge_feco_scopes(extra_scopes: Option<&str>) -> String {
    let mut scopes: Vec<&str> = DEFAULT_FECO_SCOPES.split_whitespace().collect();
    if let Some(extra) = extra_scopes {
        for scope in extra.split_whitespace() {
            if !scopes.contains(&scope) {
                scopes.push(scope);
            }
        }
    }
    scopes.join(" ")
}

fn apply_default_scopes(cfg: fsdk::Config, custom_scopes: Option<&str>) -> fsdk::Config {
    cfg.scopes(&merge_feco_scopes(custom_scopes))
}

pub fn default_server_url() -> String {
    std::env::var("VIETCALENDAR_SERVER_URL")
        .ok()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| "http://127.0.0.1:3000".to_string())
}

pub fn has_feco_launch_code() -> bool {
    fsdk::Launch::from_env().is_some()
}

pub fn has_feco_oidc_env() -> bool {
    feco_config_from_env().is_ok()
}

pub trait TokenStore: Send + Sync {
    fn load_refresh_token(&self) -> Option<String>;
    fn save_refresh_token(&self, token: &str);
    fn clear_refresh_token(&self);
}

#[derive(Default)]
pub struct KeyringTokenStore;

impl TokenStore for KeyringTokenStore {
    fn load_refresh_token(&self) -> Option<String> {
        let entry = keyring::Entry::new(KEYRING_SERVICE, KEYRING_USER).ok()?;
        entry.get_password().ok().filter(|s| !s.trim().is_empty())
    }

    fn save_refresh_token(&self, token: &str) {
        if let Ok(entry) = keyring::Entry::new(KEYRING_SERVICE, KEYRING_USER) {
            let _ = entry.set_password(token);
        }
    }

    fn clear_refresh_token(&self) {
        if let Ok(entry) = keyring::Entry::new(KEYRING_SERVICE, KEYRING_USER) {
            let _ = entry.delete_credential();
        }
    }
}

#[derive(Default)]
pub struct InMemoryTokenStore {
    token: Mutex<Option<String>>,
}

impl InMemoryTokenStore {
    pub fn with_token(token: impl Into<String>) -> Self {
        Self {
            token: Mutex::new(Some(token.into())),
        }
    }
}

impl TokenStore for InMemoryTokenStore {
    fn load_refresh_token(&self) -> Option<String> {
        self.token.lock().ok().and_then(|g| g.clone())
    }

    fn save_refresh_token(&self, token: &str) {
        if let Ok(mut g) = self.token.lock() {
            *g = Some(token.to_string());
        }
    }

    fn clear_refresh_token(&self) {
        if let Ok(mut g) = self.token.lock() {
            *g = None;
        }
    }
}

#[derive(Clone)]
pub struct AuthSession {
    pub client: Client,
    pub user: User,
}

pub enum AuthEvent {
    NeedsSignIn,
    Authenticated(AuthSession),
    Failed(String),
}

pub fn spawn_startup_auth(
    rt: &Handle,
    ctx: egui::Context,
    tx: mpsc::Sender<AuthEvent>,
    server_url: String,
    token_store: Arc<dyn TokenStore>,
) {
    rt.spawn(async move {
        let result = try_startup_auth(&server_url, token_store.as_ref()).await;
        let ev = match result {
            Ok(Some(session)) => AuthEvent::Authenticated(session),
            Ok(None) => AuthEvent::NeedsSignIn,
            Err(msg) => AuthEvent::Failed(msg),
        };
        let _ = tx.send(ev);
        ctx.request_repaint();
    });
}

async fn try_startup_auth(
    server_url: &str,
    token_store: &dyn TokenStore,
) -> Result<Option<AuthSession>, String> {
    if let Some(launch) = fsdk::Launch::from_env() {
        let cfg = feco_config_from_env().map_err(|e| format!("Cấu hình F-Eco chưa đủ: {e}"))?;
        let feco_session = fsdk::session_from_launch(&cfg, &launch)
            .await
            .map_err(format_fsdk_error)?;
        return finish_feco_exchange(server_url, feco_session, token_store)
            .await
            .map(Some);
    }

    if let Some(refresh_token) = token_store.load_refresh_token()
        && let Ok(cfg) = feco_config_from_env()
    {
        match fsdk::Session::resume(&cfg, &refresh_token).await {
            Ok(feco_session) => {
                return finish_feco_exchange(server_url, feco_session, token_store)
                    .await
                    .map(Some);
            }
            Err(_) => {
                token_store.clear_refresh_token();
            }
        }
    }

    Ok(None)
}

pub fn spawn_feco_pkce_login(
    rt: &Handle,
    ctx: egui::Context,
    tx: mpsc::Sender<AuthEvent>,
    server_url: String,
    token_store: Arc<dyn TokenStore>,
) {
    rt.spawn(async move {
        let ev = match do_feco_pkce_login(&server_url, token_store.as_ref()).await {
            Ok(session) => AuthEvent::Authenticated(session),
            Err(msg) => AuthEvent::Failed(msg),
        };
        let _ = tx.send(ev);
        ctx.request_repaint();
    });
}

async fn do_feco_pkce_login(
    server_url: &str,
    token_store: &dyn TokenStore,
) -> Result<AuthSession, String> {
    let cfg = feco_config_from_env().map_err(|_| {
        "Thiếu biến môi trường F-Eco (FECO_CLIENT_ID, FECO_ISSUER_URL, FECO_SERVER_URL)."
            .to_string()
    })?;
    let feco_session = fsdk::login_with_browser(&cfg)
        .await
        .map_err(format_fsdk_error)?;
    finish_feco_exchange(server_url, feco_session, token_store).await
}

async fn finish_feco_exchange(
    server_url: &str,
    feco_session: fsdk::Session,
    token_store: &dyn TokenStore,
) -> Result<AuthSession, String> {
    if let Some(rt) = feco_session.refresh_token().await {
        token_store.save_refresh_token(&rt);
    }
    let access_token = feco_session
        .access_token()
        .await
        .map_err(format_fsdk_error)?;
    let client = Client::new(server_url).map_err(format_client_error)?;
    let vc_session = client
        .exchange_feco(&access_token, false)
        .await
        .map_err(format_client_error)?;
    let authed_client = client.with_session(vc_session.access_token);
    Ok(AuthSession {
        client: authed_client,
        user: vc_session.user,
    })
}

pub fn spawn_dev_login(
    rt: &Handle,
    ctx: egui::Context,
    tx: mpsc::Sender<AuthEvent>,
    server_url: String,
    email: String,
    password: String,
) {
    rt.spawn(async move {
        let ev = match do_dev_login(&server_url, &email, &password).await {
            Ok(session) => AuthEvent::Authenticated(session),
            Err(msg) => AuthEvent::Failed(msg),
        };
        let _ = tx.send(ev);
        ctx.request_repaint();
    });
}

async fn do_dev_login(
    server_url: &str,
    email: &str,
    password: &str,
) -> Result<AuthSession, String> {
    let client = Client::new(server_url).map_err(format_client_error)?;
    let session = client
        .login(&Credentials {
            email: email.trim().to_string(),
            password: password.to_string(),
        })
        .await
        .map_err(format_client_error)?;
    let authed_client = client.with_session(session.access_token);
    Ok(AuthSession {
        client: authed_client,
        user: session.user,
    })
}

pub fn format_fsdk_error(err: fsdk::Error) -> String {
    match err {
        fsdk::Error::NotLaunched => "Ứng dụng chưa được F-Launcher khởi chạy.".to_string(),
        fsdk::Error::ConsentRequired => {
            "Cần đăng nhập qua trình duyệt để cấp quyền F-Eco.".to_string()
        }
        fsdk::Error::Config(msg) => format!("Lỗi cấu hình F-Eco: {msg}"),
        fsdk::Error::Network(msg) => format!("Lỗi kết nối F-Eco: {msg}"),
        fsdk::Error::Auth(msg) => format!("Đăng nhập F-Eco thất bại: {msg}"),
        fsdk::Error::Api(api) => {
            if api.message_vi.is_empty() {
                format!("Lỗi F-Eco ({}): {}", api.status, api.message)
            } else {
                api.message_vi
            }
        }
    }
}

pub fn format_client_error(err: vietcal_client::Error) -> String {
    match err {
        vietcal_client::Error::InvalidBaseUrl => {
            "Địa chỉ máy chủ không hợp lệ (cần bắt đầu bằng http:// hoặc https://).".to_string()
        }
        vietcal_client::Error::Transport(e) => {
            format!("Không thể kết nối tới máy chủ VietCalendar: {e}")
        }
        vietcal_client::Error::Http { status, detail } => {
            if status.as_u16() == 401 {
                return "Email hoặc mật khẩu không đúng, hoặc phiên đã hết hạn.".to_string();
            }
            if let Some(d) = detail {
                format!("Máy chủ trả về lỗi {}: {}", status.as_u16(), d.message)
            } else {
                format!("Máy chủ trả về lỗi HTTP {}.", status.as_u16())
            }
        }
        vietcal_client::Error::MissingSession => {
            "Máy chủ không trả về mã phiên đăng nhập.".to_string()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_feco_config_requests_email_scope() {
        let base = fsdk::Config::new(
            "vietcalendar",
            "http://127.0.0.1:4444",
            "http://127.0.0.1:8080",
        )
        .unwrap();

        let unset = apply_default_scopes(base.clone(), None);
        assert_eq!(unset.scopes, "openid offline_access profile email");

        let empty = apply_default_scopes(base.clone(), Some(""));
        assert_eq!(empty.scopes, "openid offline_access profile email");

        let blank = apply_default_scopes(base.clone(), Some("   "));
        assert_eq!(blank.scopes, "openid offline_access profile email");

        let with_purchases = apply_default_scopes(
            base.clone(),
            Some("openid offline_access profile purchases"),
        );
        assert_eq!(
            with_purchases.scopes,
            "openid offline_access profile email purchases"
        );
        assert!(
            with_purchases
                .scopes
                .split_whitespace()
                .any(|s| s == "email")
        );
        assert!(
            with_purchases
                .scopes
                .split_whitespace()
                .any(|s| s == "purchases")
        );

        let with_duplicates =
            apply_default_scopes(base, Some("email purchases profile purchases openid"));
        assert_eq!(
            with_duplicates.scopes,
            "openid offline_access profile email purchases"
        );
    }
}

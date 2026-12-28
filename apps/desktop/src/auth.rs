//! F-Eco SSO (launch code + browser PKCE), OS keychain token storage, and local dev login.

use crate::cache::resolve_app_data_dir;
use crate::single_instance::LaunchHandover;
use std::io::{Read, Write};
use std::net::TcpStream;
use std::path::Path;
use std::sync::{Arc, Mutex, mpsc};
use std::time::Duration;
use tokio::runtime::Handle;
use vietcal_client::{Client, Credentials, User};

const KEYRING_SERVICE: &str = "vietcalendar-desktop";
const KEYRING_USER: &str = "feco-refresh-token";
const SERVER_URL_FILE: &str = "server-url.txt";
const FECO_CONFIG_FILE: &str = "feco-config.json";
pub const DEFAULT_FECO_SCOPES: &str = "openid offline_access profile email";
const LAUNCH_RETRY_BACKOFFS_MS: [u64; 2] = [300, 900];
const SERVER_EXCHANGE_BACKOFFS_MS: [u64; 2] = [500, 1500];

fn env_non_empty(key: &str) -> Option<String> {
    std::env::var(key)
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

pub fn feco_config_from_env() -> fsdk::Result<fsdk::Config> {
    let cfg = fsdk::Config::from_env()?;
    let custom_scopes = std::env::var("FSDK_SCOPES").ok();
    let cfg = apply_default_scopes(cfg, custom_scopes.as_deref());
    save_feco_config(&resolve_app_data_dir(None), &cfg);
    Ok(cfg)
}

pub fn feco_config_from_env_or_saved(data_dir: &Path) -> fsdk::Result<fsdk::Config> {
    match feco_config_from_env() {
        Ok(cfg) => Ok(cfg),
        Err(env_err) => {
            if let Some(saved) = load_saved_feco_config(data_dir) {
                Ok(saved)
            } else {
                Err(env_err)
            }
        }
    }
}

pub fn feco_config_from_handover(
    handover: &LaunchHandover,
    data_dir: &Path,
) -> fsdk::Result<fsdk::Config> {
    if let (Some(client_id), Some(issuer), Some(server)) = (
        handover.client_id.as_deref(),
        handover.issuer_url.as_deref(),
        handover.feco_server_url.as_deref(),
    ) {
        let mut cfg = fsdk::Config::new(client_id, issuer, server)?;
        if let Some(uri) = env_non_empty("FSDK_REDIRECT_URI") {
            cfg = cfg.redirect_uri(&uri);
        }
        let custom_scopes = std::env::var("FSDK_SCOPES").ok();
        let cfg = apply_default_scopes(cfg, custom_scopes.as_deref());
        save_feco_config(data_dir, &cfg);
        return Ok(cfg);
    }
    feco_config_from_env_or_saved(data_dir)
}

fn save_feco_config(data_dir: &Path, cfg: &fsdk::Config) {
    let _ = std::fs::create_dir_all(data_dir);
    let payload = serde_json::json!({
        "client_id": cfg.client_id,
        "issuer_url": cfg.issuer.as_str(),
        "server_url": cfg.server.as_str(),
        "redirect_uri": cfg.redirect_uri,
        "scopes": cfg.scopes,
    });
    let _ = std::fs::write(
        data_dir.join(FECO_CONFIG_FILE),
        serde_json::to_string_pretty(&payload).unwrap_or_default(),
    );
}

fn load_saved_feco_config(data_dir: &Path) -> Option<fsdk::Config> {
    let raw = std::fs::read_to_string(data_dir.join(FECO_CONFIG_FILE)).ok()?;
    let val: serde_json::Value = serde_json::from_str(&raw).ok()?;
    let client_id = val.get("client_id")?.as_str()?;
    let issuer = val.get("issuer_url")?.as_str()?;
    let server = val.get("server_url")?.as_str()?;
    let mut cfg = fsdk::Config::new(client_id, issuer, server).ok()?;
    if let Some(uri) = val.get("redirect_uri").and_then(|v| v.as_str())
        && !uri.trim().is_empty()
    {
        cfg = cfg.redirect_uri(uri);
    }
    let scopes = val.get("scopes").and_then(|v| v.as_str());
    Some(apply_default_scopes(cfg, scopes))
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

/// The test server once built into releases. A saved copy of it no longer configures a server.
const RETIRED_SERVER_HOST: &str = "vietcalendar-api.onrender.com";

/// The configured server address, or an empty string when there is none.
pub fn default_server_url() -> String {
    resolve_server_url_with(
        &resolve_app_data_dir(None),
        env_non_empty("VIETCALENDAR_SERVER_URL").as_deref(),
        env_non_empty("FECO_SERVER_URL").as_deref(),
    )
}

pub fn resolve_server_url_with(
    data_dir: &Path,
    env_server_url: Option<&str>,
    feco_server_url: Option<&str>,
) -> String {
    if let Some(url) = env_server_url.map(str::trim).filter(|s| !s.is_empty()) {
        return url.to_string();
    }
    if let Ok(saved) = std::fs::read_to_string(data_dir.join(SERVER_URL_FILE)) {
        let trimmed = saved.trim();
        if is_configured_saved_url(trimmed) {
            return trimmed.to_string();
        }
    }
    if is_feco_local_dev_server(feco_server_url) {
        return "http://127.0.0.1:3191".to_string();
    }
    String::new()
}

/// Earlier builds saved whatever they used, including their own defaults.
fn is_configured_saved_url(url: &str) -> bool {
    let without_scheme = url.split_once("://").map_or(url, |(_, rest)| rest);
    let host_port = without_scheme
        .split(['/', '?', '#'])
        .next()
        .unwrap_or_default()
        .to_ascii_lowercase();
    let host = host_port.split(':').next().unwrap_or_default();
    !host_port.is_empty()
        && host.trim_end_matches('.') != RETIRED_SERVER_HOST
        && !matches!(host_port.as_str(), "127.0.0.1:3000" | "localhost:3000")
}

fn is_feco_local_dev_server(feco_server_url: Option<&str>) -> bool {
    let Some(raw) = feco_server_url.map(str::trim).filter(|s| !s.is_empty()) else {
        return false;
    };
    let without_scheme = raw
        .strip_prefix("http://")
        .or_else(|| raw.strip_prefix("https://"))
        .unwrap_or(raw);
    let host_port = without_scheme.split('/').next().unwrap_or_default();
    matches!(host_port, "127.0.0.1:8080" | "localhost:8080")
}

pub fn save_server_url(data_dir: &Path, server_url: &str) {
    let trimmed = server_url.trim();
    if trimmed.is_empty() {
        return;
    }
    let _ = std::fs::create_dir_all(data_dir);
    let _ = std::fs::write(data_dir.join(SERVER_URL_FILE), format!("{trimmed}\n"));
}

pub fn has_feco_launch_code() -> bool {
    fsdk::Launch::from_env().is_some()
}

pub fn has_feco_oidc_env() -> bool {
    feco_config_from_env_or_saved(&resolve_app_data_dir(None)).is_ok()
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
    Status(String),
    NeedsSignIn,
    Authenticated(AuthSession),
    Failed(String),
}

/// Requests a fresh single-use launch code from F-Launcher's local broker
/// (`POST {FECO_LAUNCHER_URL}v1/launch-code`).
pub async fn request_fresh_launch_code(
    launcher_url: &str,
    launcher_secret: &str,
    client_id: &str,
) -> Result<String, String> {
    let url = launcher_url.trim().to_string();
    let secret = launcher_secret.trim().to_string();
    let cid = client_id.trim().to_string();
    tokio::task::spawn_blocking(move || request_fresh_launch_code_blocking(&url, &secret, &cid))
        .await
        .map_err(|e| format!("Không thể xin mã khởi chạy mới từ F-Launcher: {e}"))?
}

fn parse_http_host_port_and_base(raw_url: &str) -> Result<(String, String), String> {
    let stripped = raw_url
        .strip_prefix("http://")
        .ok_or_else(|| "Địa chỉ broker F-Launcher phải dùng http://".to_string())?;
    let (host_port, base_path) = match stripped.find('/') {
        Some(idx) => (&stripped[..idx], &stripped[idx..]),
        None => (stripped, "/"),
    };
    let normalized_base = if base_path.ends_with('/') {
        base_path.to_string()
    } else {
        format!("{base_path}/")
    };
    if host_port.is_empty() {
        return Err("Thiếu địa chỉ máy chủ broker F-Launcher.".to_string());
    }
    Ok((host_port.to_string(), normalized_base))
}

fn request_fresh_launch_code_blocking(
    launcher_url: &str,
    launcher_secret: &str,
    client_id: &str,
) -> Result<String, String> {
    let (host_port, base_path) = parse_http_host_port_and_base(launcher_url)?;
    let mut stream = TcpStream::connect(&host_port)
        .map_err(|e| format!("Không kết nối được broker F-Launcher ({host_port}): {e}"))?;
    let _ = stream.set_read_timeout(Some(Duration::from_secs(5)));
    let _ = stream.set_write_timeout(Some(Duration::from_secs(5)));

    let body = serde_json::json!({ "client_id": client_id }).to_string();
    let path = format!("{base_path}v1/launch-code");
    let req = format!(
        "POST {path} HTTP/1.1\r\nHost: {host_port}\r\nAuthorization: Bearer {launcher_secret}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
    stream
        .write_all(req.as_bytes())
        .and_then(|_| stream.flush())
        .map_err(|e| format!("Lỗi gửi yêu cầu xin mã khởi chạy mới: {e}"))?;

    let mut response = String::new();
    stream
        .read_to_string(&mut response)
        .map_err(|e| format!("Lỗi đọc phản hồi từ broker F-Launcher: {e}"))?;

    let (head, resp_body) = response
        .split_once("\r\n\r\n")
        .or_else(|| response.split_once("\n\n"))
        .ok_or_else(|| "Phản hồi từ broker F-Launcher không hợp lệ.".to_string())?;
    let status_code: u16 = head
        .lines()
        .next()
        .and_then(|l| l.split_whitespace().nth(1))
        .and_then(|s| s.parse().ok())
        .unwrap_or(0);
    let json: serde_json::Value =
        serde_json::from_str(resp_body.trim()).unwrap_or_else(|_| serde_json::json!({}));

    if (200..300).contains(&status_code) {
        json.get("code")
            .and_then(|c| c.as_str())
            .map(str::trim)
            .filter(|c| !c.is_empty())
            .map(str::to_string)
            .ok_or_else(|| "Broker F-Launcher không trả về mã khởi chạy.".to_string())
    } else {
        let msg = json
            .get("message_vi")
            .and_then(|m| m.as_str())
            .filter(|m| !m.is_empty())
            .map(str::to_string)
            .unwrap_or_else(|| {
                format!("Broker F-Launcher từ chối cấp mã mới (HTTP {status_code}).")
            });
        Err(msg)
    }
}

fn is_retryable_launch_error(err: &fsdk::Error) -> bool {
    match err {
        fsdk::Error::ConsentRequired | fsdk::Error::Config(_) => false,
        fsdk::Error::Network(_) => true,
        fsdk::Error::Auth(_) => true,
        fsdk::Error::Api(api) => {
            api.status >= 500
                || api.error == "invalid_grant"
                || api.error == "temporarily_unavailable"
        }
        fsdk::Error::NotLaunched => false,
    }
}

pub async fn exchange_launch_code_with_retry<F, Fut, B, BFut>(
    initial_code: String,
    has_broker: bool,
    mut exchange_fn: F,
    mut broker_fn: B,
) -> fsdk::Result<fsdk::Session>
where
    F: FnMut(String) -> Fut,
    Fut: std::future::Future<Output = fsdk::Result<fsdk::Session>>,
    B: FnMut() -> BFut,
    BFut: std::future::Future<Output = Result<String, String>>,
{
    let mut code = initial_code;
    let mut attempt = 0;
    loop {
        match exchange_fn(code.clone()).await {
            Ok(session) => return Ok(session),
            Err(err) => {
                if !is_retryable_launch_error(&err) || attempt >= LAUNCH_RETRY_BACKOFFS_MS.len() {
                    return Err(err);
                }
                tokio::time::sleep(Duration::from_millis(LAUNCH_RETRY_BACKOFFS_MS[attempt])).await;
                attempt += 1;
                if has_broker {
                    if let Ok(fresh) = broker_fn().await {
                        code = fresh;
                    }
                } else if matches!(err, fsdk::Error::Api(ref a) if a.error == "invalid_grant") {
                    // Single-use code is already burned/expired and we have no broker to mint a new one.
                    return Err(err);
                }
            }
        }
    }
}

pub fn spawn_startup_auth(
    rt: &Handle,
    ctx: egui::Context,
    tx: mpsc::Sender<AuthEvent>,
    server_url: String,
    token_store: Arc<dyn TokenStore>,
) {
    rt.spawn(async move {
        let result = try_startup_auth(&server_url, token_store.as_ref(), &tx, &ctx).await;
        let ev = match result {
            Ok(Some(session)) => AuthEvent::Authenticated(session),
            Ok(None) => AuthEvent::NeedsSignIn,
            Err(msg) => AuthEvent::Failed(msg),
        };
        let _ = tx.send(ev);
        ctx.request_repaint();
    });
}

pub fn spawn_launch_code_auth(
    rt: &Handle,
    ctx: egui::Context,
    tx: mpsc::Sender<AuthEvent>,
    server_url: String,
    handover: LaunchHandover,
    token_store: Arc<dyn TokenStore>,
) {
    rt.spawn(async move {
        let data_dir = resolve_app_data_dir(None);
        let result = try_launch_code_auth(
            &server_url,
            &handover,
            &data_dir,
            token_store.as_ref(),
            &tx,
            &ctx,
        )
        .await;
        let ev = match result {
            Ok(session) => AuthEvent::Authenticated(session),
            Err(msg) => AuthEvent::Failed(msg),
        };
        let _ = tx.send(ev);
        ctx.request_repaint();
    });
}

async fn try_startup_auth(
    server_url: &str,
    token_store: &dyn TokenStore,
    tx: &mpsc::Sender<AuthEvent>,
    ctx: &egui::Context,
) -> Result<Option<AuthSession>, String> {
    // Without a server there is nothing to sign in to: no request, and saved sign-ins stay.
    if server_url.trim().is_empty() {
        return Ok(None);
    }
    let data_dir = resolve_app_data_dir(None);
    if fsdk::Launch::from_env().is_some() {
        let handover = LaunchHandover::from_env_and_args();
        return try_launch_code_auth(server_url, &handover, &data_dir, token_store, tx, ctx)
            .await
            .map(Some);
    }

    if let Some(refresh_token) = token_store.load_refresh_token()
        && let Ok(cfg) = feco_config_from_env_or_saved(&data_dir)
    {
        let _ = tx.send(AuthEvent::Status(
            "Đang khôi phục phiên F-Eco...".to_string(),
        ));
        ctx.request_repaint();
        match fsdk::Session::resume(&cfg, &refresh_token).await {
            Ok(feco_session) => {
                return finish_feco_exchange(
                    server_url,
                    feco_session,
                    token_store,
                    Some(&data_dir),
                )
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

async fn try_launch_code_auth(
    server_url: &str,
    handover: &LaunchHandover,
    data_dir: &Path,
    token_store: &dyn TokenStore,
    tx: &mpsc::Sender<AuthEvent>,
    ctx: &egui::Context,
) -> Result<AuthSession, String> {
    let launch_code = handover
        .launch_code
        .clone()
        .or_else(|| fsdk::Launch::from_env().map(|l| l.code))
        .ok_or_else(|| "Thiếu mã khởi chạy từ F-Launcher.".to_string())?;
    let cfg = feco_config_from_handover(handover, data_dir)
        .map_err(|e| format!("Cấu hình F-Eco chưa đủ: {e}"))?;

    let launcher_url = handover
        .launcher_url
        .clone()
        .or_else(|| env_non_empty("FECO_LAUNCHER_URL"));
    let launcher_secret = handover
        .launcher_secret
        .clone()
        .or_else(|| env_non_empty("FECO_LAUNCHER_SECRET"));
    let has_broker = launcher_url.is_some() && launcher_secret.is_some();

    let _ = tx.send(AuthEvent::Status(
        "Đang đăng nhập qua F-Launcher...".to_string(),
    ));
    ctx.request_repaint();

    let cfg_for_exchange = cfg.clone();
    let cid = cfg.client_id.clone();
    let launch_res = exchange_launch_code_with_retry(
        launch_code,
        has_broker,
        move |code| {
            let c = cfg_for_exchange.clone();
            async move { fsdk::session_from_launch(&c, &fsdk::Launch { code }).await }
        },
        move || {
            let url = launcher_url.clone().unwrap_or_default();
            let sec = launcher_secret.clone().unwrap_or_default();
            let c = cid.clone();
            async move { request_fresh_launch_code(&url, &sec, &c).await }
        },
    )
    .await;

    let feco_session = match launch_res {
        Ok(session) => session,
        Err(fsdk::Error::ConsentRequired) => {
            let _ = tx.send(AuthEvent::Status(
                "Cần cấp quyền F-Eco — đang mở trình duyệt...".to_string(),
            ));
            ctx.request_repaint();
            fsdk::login_with_browser(&cfg)
                .await
                .map_err(format_fsdk_error)?
        }
        Err(err) => return Err(format_fsdk_error(err)),
    };

    let _ = tx.send(AuthEvent::Status(
        "Đang kết nối máy chủ VietCalendar...".to_string(),
    ));
    ctx.request_repaint();
    finish_feco_exchange(server_url, feco_session, token_store, Some(data_dir)).await
}

pub fn spawn_feco_pkce_login(
    rt: &Handle,
    ctx: egui::Context,
    tx: mpsc::Sender<AuthEvent>,
    server_url: String,
    token_store: Arc<dyn TokenStore>,
) {
    rt.spawn(async move {
        let _ = tx.send(AuthEvent::Status(
            "Đang mở trình duyệt để đăng nhập V-Eco...".to_string(),
        ));
        ctx.request_repaint();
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
    let data_dir = resolve_app_data_dir(None);
    let cfg = feco_config_from_env_or_saved(&data_dir).map_err(|_| {
        "Thiếu biến môi trường F-Eco (FECO_CLIENT_ID, FECO_ISSUER_URL, FECO_SERVER_URL). Hãy mở ứng dụng từ F-Launcher hoặc dùng đăng nhập nội bộ bên dưới."
            .to_string()
    })?;
    let feco_session = fsdk::login_with_browser(&cfg)
        .await
        .map_err(format_fsdk_error)?;
    finish_feco_exchange(server_url, feco_session, token_store, Some(&data_dir)).await
}

fn is_retryable_server_error(err: &vietcal_client::Error) -> bool {
    match err {
        vietcal_client::Error::Transport(_) => true,
        vietcal_client::Error::Http { status, .. } => {
            matches!(status.as_u16(), 502..=504)
        }
        _ => false,
    }
}

async fn exchange_with_vietcal_server_retry(
    client: &Client,
    access_token: &str,
) -> Result<vietcal_client::BearerSession, vietcal_client::Error> {
    let mut attempt = 0;
    loop {
        match client.exchange_feco(access_token, false).await {
            Ok(session) => return Ok(session),
            Err(err) => {
                if !is_retryable_server_error(&err) || attempt >= SERVER_EXCHANGE_BACKOFFS_MS.len()
                {
                    return Err(err);
                }
                tokio::time::sleep(Duration::from_millis(SERVER_EXCHANGE_BACKOFFS_MS[attempt]))
                    .await;
                attempt += 1;
            }
        }
    }
}

async fn finish_feco_exchange(
    server_url: &str,
    feco_session: fsdk::Session,
    token_store: &dyn TokenStore,
    data_dir: Option<&Path>,
) -> Result<AuthSession, String> {
    if let Some(rt) = feco_session.refresh_token().await {
        token_store.save_refresh_token(&rt);
    }
    let access_token = feco_session
        .access_token()
        .await
        .map_err(format_fsdk_error)?;
    let client =
        Client::new(server_url).map_err(|e| format_client_error_for_server(e, server_url))?;
    let vc_session = exchange_with_vietcal_server_retry(&client, &access_token)
        .await
        .map_err(|e| format_client_error_for_server(e, server_url))?;
    if let Some(dir) = data_dir {
        save_server_url(dir, server_url);
    }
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
        let _ = tx.send(AuthEvent::Status("Đang đăng nhập nội bộ...".to_string()));
        ctx.request_repaint();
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
    let client =
        Client::new(server_url).map_err(|e| format_client_error_for_server(e, server_url))?;
    let session = client
        .login(&Credentials {
            email: email.trim().to_string(),
            password: password.to_string(),
        })
        .await
        .map_err(|e| format_client_error_for_server(e, server_url))?;
    save_server_url(&resolve_app_data_dir(None), server_url);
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
        fsdk::Error::Network(msg) => format!("Không thể kết nối tới máy chủ F-Eco: {msg}"),
        fsdk::Error::Auth(msg) => format!("Đăng nhập V-Eco thất bại: {msg}"),
        fsdk::Error::Api(api) => {
            if api.error == "invalid_grant" {
                return "Mã khởi chạy F-Launcher đã hết hạn hoặc đã được sử dụng. Vui lòng bấm \"Đăng nhập bằng V-Eco\" hoặc mở lại từ F-Launcher.".to_string();
            }
            if api.message_vi.is_empty() {
                format!("Lỗi F-Eco ({}): {}", api.status, api.message)
            } else {
                api.message_vi
            }
        }
    }
}

pub fn format_client_error(err: vietcal_client::Error) -> String {
    format_client_error_for_server(err, "")
}

pub fn format_client_error_for_server(err: vietcal_client::Error, server_url: &str) -> String {
    match err {
        vietcal_client::Error::InvalidBaseUrl => {
            "Địa chỉ máy chủ không hợp lệ (cần bắt đầu bằng http:// hoặc https://).".to_string()
        }
        vietcal_client::Error::Transport(e) => {
            if server_url.trim().is_empty() {
                format!("Không thể kết nối tới máy chủ VietCalendar: {e}")
            } else {
                format!(
                    "Không thể kết nối tới máy chủ VietCalendar ({server_url}): {e}. Hãy kiểm tra địa chỉ máy chủ."
                )
            }
        }
        vietcal_client::Error::Http { status, detail } => {
            if status.as_u16() == 401 {
                return "Email hoặc mật khẩu không đúng, hoặc phiên đã hết hạn.".to_string();
            }
            if status.as_u16() == 503 {
                return "Máy chủ VietCalendar chưa sẵn sàng hoặc chưa bật đăng nhập F-Eco (HTTP 503).".to_string();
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
    use std::net::TcpListener;
    use std::sync::atomic::{AtomicUsize, Ordering};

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
        assert_eq!(unset.redirect_uri, fsdk::DEFAULT_REDIRECT_URI);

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

        let with_duplicates =
            apply_default_scopes(base, Some("email purchases profile purchases openid"));
        assert_eq!(
            with_duplicates.scopes,
            "openid offline_access profile email purchases"
        );
    }

    #[test]
    fn resolve_server_url_needs_an_explicit_address() {
        let dir =
            std::env::temp_dir().join(format!("vietcal-server-url-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();

        // Nothing configured: no built-in address
        assert_eq!(resolve_server_url_with(&dir, None, None), "");
        // F-Eco dev server (127.0.0.1:8080) -> VietCalendar dev 3191
        assert_eq!(
            resolve_server_url_with(&dir, None, Some("http://127.0.0.1:8080/")),
            "http://127.0.0.1:3191"
        );
        // The retired test server and the old implicit default are ignored and left on disk
        for saved in [
            "https://vietcalendar-api.onrender.com",
            "HTTPS://VietCalendar-API.onrender.com:443/",
            "http://127.0.0.1:3000",
            "http://localhost:3000/",
        ] {
            save_server_url(&dir, saved);
            assert_eq!(resolve_server_url_with(&dir, None, None), "", "{saved}");
            assert!(dir.join(SERVER_URL_FILE).exists());
        }
        // Saved URL overrides F-Eco dev default
        save_server_url(&dir, "http://127.0.0.1:4100");
        assert_eq!(
            resolve_server_url_with(&dir, None, Some("http://127.0.0.1:8080/")),
            "http://127.0.0.1:4100"
        );
        // Explicit env overrides saved URL
        assert_eq!(
            resolve_server_url_with(
                &dir,
                Some("http://127.0.0.1:5200"),
                Some("http://127.0.0.1:8080/")
            ),
            "http://127.0.0.1:5200"
        );

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn feco_config_persists_and_reloads_for_pkce() {
        let dir =
            std::env::temp_dir().join(format!("vietcal-feco-cfg-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let cfg = apply_default_scopes(
            fsdk::Config::new(
                "vc-client-1",
                "http://127.0.0.1:4444/",
                "http://127.0.0.1:8080/",
            )
            .unwrap(),
            None,
        );
        save_feco_config(&dir, &cfg);
        let loaded = load_saved_feco_config(&dir).expect("should reload saved config");
        assert_eq!(loaded.client_id, "vc-client-1");
        assert_eq!(loaded.issuer.as_str(), "http://127.0.0.1:4444/");
        assert_eq!(loaded.server.as_str(), "http://127.0.0.1:8080/");
        assert_eq!(loaded.redirect_uri, fsdk::DEFAULT_REDIRECT_URI);
        assert_eq!(loaded.scopes, DEFAULT_FECO_SCOPES);

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn launch_code_retry_requests_fresh_code_from_broker() {
        let broker_calls = Arc::new(AtomicUsize::new(0));
        let broker_calls_clone = Arc::clone(&broker_calls);
        let seen_codes = Arc::new(Mutex::new(Vec::<String>::new()));
        let seen_codes_clone = Arc::clone(&seen_codes);

        // Expect ConsentRequired to stop immediately or invalid_grant to trigger broker
        let err = exchange_launch_code_with_retry(
            "expired-code".to_string(),
            true,
            move |code| {
                seen_codes_clone.lock().unwrap().push(code.clone());
                async move {
                    if code == "fresh-code-2" {
                        Err(fsdk::Error::ConsentRequired)
                    } else {
                        Err(fsdk::Error::Api(fsdk::ApiError {
                            status: 400,
                            error: "invalid_grant".to_string(),
                            ..Default::default()
                        }))
                    }
                }
            },
            move || {
                let n = broker_calls_clone.fetch_add(1, Ordering::SeqCst) + 1;
                async move { Ok(format!("fresh-code-{n}")) }
            },
        )
        .await
        .unwrap_err();

        assert!(matches!(err, fsdk::Error::ConsentRequired));
        assert_eq!(broker_calls.load(Ordering::SeqCst), 2);
        assert_eq!(
            *seen_codes.lock().unwrap(),
            vec!["expired-code", "fresh-code-1", "fresh-code-2"]
        );
    }

    #[tokio::test]
    async fn broker_http_client_parses_fresh_launch_code() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let mut buf = [0u8; 1024];
            let n = stream.read(&mut buf).unwrap();
            let req = String::from_utf8_lossy(&buf[..n]);
            assert!(req.starts_with("POST /v1/launch-code HTTP/1.1"));
            assert!(req.contains("Authorization: Bearer sec-123"));
            assert!(req.contains("\"client_id\":\"cid-abc\""));
            let body = r#"{"code":"fresh-999","expires_in":60}"#;
            let resp = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            );
            stream.write_all(resp.as_bytes()).unwrap();
        });

        let code = request_fresh_launch_code(&format!("http://{addr}/"), "sec-123", "cid-abc")
            .await
            .expect("broker should return fresh code");
        assert_eq!(code, "fresh-999");
    }
}

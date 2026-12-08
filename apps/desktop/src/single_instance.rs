//! Single-instance lock and launch handover over loopback TCP.
//!
//! Ensures rapid or repeated launches from F-Launcher focus the existing window
//! and hand over the new launch code / deep link instead of opening multiple windows.

use std::fs::{File, OpenOptions};
use std::io::{BufRead, BufReader, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, mpsc};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

const LOCK_FILE: &str = "single-instance.lock";
const PORT_FILE: &str = "single-instance.port";

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LaunchHandover {
    pub launch_code: Option<String>,
    pub launcher_url: Option<String>,
    pub launcher_secret: Option<String>,
    pub client_id: Option<String>,
    pub issuer_url: Option<String>,
    pub feco_server_url: Option<String>,
    pub server_url: Option<String>,
    pub deep_link: Option<String>,
}

impl LaunchHandover {
    pub fn from_env_and_args() -> Self {
        let env_opt = |k: &str| {
            std::env::var(k)
                .ok()
                .map(|v| v.trim().to_string())
                .filter(|v| !v.is_empty())
        };
        let deep_link = std::env::args()
            .skip(1)
            .find(|arg| arg.starts_with("vietcalendar://"));
        Self {
            launch_code: env_opt("FECO_LAUNCH_CODE"),
            launcher_url: env_opt("FECO_LAUNCHER_URL"),
            launcher_secret: env_opt("FECO_LAUNCHER_SECRET"),
            client_id: env_opt("FECO_CLIENT_ID"),
            issuer_url: env_opt("FECO_ISSUER_URL"),
            feco_server_url: env_opt("FECO_SERVER_URL"),
            server_url: env_opt("VIETCALENDAR_SERVER_URL"),
            deep_link,
        }
    }

    fn to_json_value(&self) -> serde_json::Value {
        serde_json::json!({
            "launch_code": self.launch_code,
            "launcher_url": self.launcher_url,
            "launcher_secret": self.launcher_secret,
            "client_id": self.client_id,
            "issuer_url": self.issuer_url,
            "feco_server_url": self.feco_server_url,
            "server_url": self.server_url,
            "deep_link": self.deep_link,
        })
    }

    fn from_json_value(v: &serde_json::Value) -> Self {
        let s = |k: &str| {
            v.get(k)
                .and_then(|x| x.as_str())
                .map(str::trim)
                .filter(|x| !x.is_empty())
                .map(str::to_string)
        };
        Self {
            launch_code: s("launch_code"),
            launcher_url: s("launcher_url"),
            launcher_secret: s("launcher_secret"),
            client_id: s("client_id"),
            issuer_url: s("issuer_url"),
            feco_server_url: s("feco_server_url"),
            server_url: s("server_url"),
            deep_link: s("deep_link"),
        }
    }
}

pub struct SingleInstancePrimary {
    pub rx: mpsc::Receiver<LaunchHandover>,
    repaint_ctx: Arc<Mutex<Option<egui::Context>>>,
    _guard: SingleInstanceGuard,
}

impl SingleInstancePrimary {
    pub fn set_egui_ctx(&self, ctx: egui::Context) {
        if let Ok(mut guard) = self.repaint_ctx.lock() {
            *guard = Some(ctx);
        }
    }
}

struct SingleInstanceGuard {
    port_file: PathBuf,
    expected_contents: String,
}

impl Drop for SingleInstanceGuard {
    fn drop(&mut self) {
        if let Ok(current) = std::fs::read_to_string(&self.port_file)
            && current == self.expected_contents
        {
            let _ = std::fs::remove_file(&self.port_file);
        }
    }
}

pub enum SingleInstanceOutcome {
    Primary(SingleInstancePrimary),
    HandedOff,
}

fn acquire_lock(lock_path: &Path) -> std::io::Result<File> {
    let file = OpenOptions::new()
        .create(true)
        .read(true)
        .write(true)
        .truncate(false)
        .open(lock_path)?;
    file.lock()?;
    Ok(file)
}

fn read_port_file(path: &Path) -> Option<(u16, String)> {
    let content = std::fs::read_to_string(path).ok()?;
    let mut lines = content.lines();
    let port: u16 = lines.next()?.trim().parse().ok()?;
    let token = lines.next()?.trim().to_string();
    if token.is_empty() {
        return None;
    }
    Some((port, token))
}

fn try_send_handover(port: u16, token: &str, handover: &LaunchHandover) -> bool {
    let addr: SocketAddr = ([127, 0, 0, 1], port).into();
    let Ok(mut stream) = TcpStream::connect_timeout(&addr, Duration::from_millis(500)) else {
        return false;
    };
    let _ = stream.set_read_timeout(Some(Duration::from_secs(2)));
    let _ = stream.set_write_timeout(Some(Duration::from_secs(2)));
    let payload = serde_json::json!({
        "token": token,
        "handover": handover.to_json_value(),
    });
    let Ok(line) = serde_json::to_string(&payload) else {
        return false;
    };
    if stream.write_all(line.as_bytes()).is_err() || stream.write_all(b"\n").is_err() {
        return false;
    }
    if stream.flush().is_err() {
        return false;
    }
    let mut reader = BufReader::new(stream);
    let mut resp = String::new();
    reader.read_line(&mut resp).is_ok() && resp.trim() == "OK"
}

fn generate_token() -> String {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    format!("{:x}-{:x}", std::process::id(), nanos)
}

/// Acquires the primary single-instance lock for `data_dir` or hands off `handover`
/// to the already-running primary instance.
pub fn try_acquire_or_handover(
    data_dir: &Path,
    handover: &LaunchHandover,
) -> std::io::Result<SingleInstanceOutcome> {
    std::fs::create_dir_all(data_dir)?;
    let _lock = acquire_lock(&data_dir.join(LOCK_FILE))?;
    let port_file = data_dir.join(PORT_FILE);

    if let Some((port, token)) = read_port_file(&port_file)
        && try_send_handover(port, &token, handover)
    {
        return Ok(SingleInstanceOutcome::HandedOff);
    }

    let listener = TcpListener::bind(("127.0.0.1", 0))?;
    let port = listener.local_addr()?.port();
    let token = generate_token();
    let expected_contents = format!("{port}\n{token}\n");
    std::fs::write(&port_file, &expected_contents)?;

    let (tx, rx) = mpsc::channel();
    let repaint_ctx: Arc<Mutex<Option<egui::Context>>> = Arc::new(Mutex::new(None));
    let repaint_clone = Arc::clone(&repaint_ctx);
    let expected_token = token.clone();

    std::thread::Builder::new()
        .name("vietcalendar-single-instance".to_string())
        .spawn(move || {
            for conn in listener.incoming() {
                let Ok(mut stream) = conn else {
                    break;
                };
                let _ = stream.set_read_timeout(Some(Duration::from_secs(2)));
                let mut reader = BufReader::new(&stream);
                let mut line = String::new();
                if reader.read_line(&mut line).is_err() {
                    continue;
                }
                let Ok(msg) = serde_json::from_str::<serde_json::Value>(line.trim()) else {
                    continue;
                };
                if msg.get("token").and_then(|t| t.as_str()) != Some(expected_token.as_str()) {
                    continue;
                }
                let handover = msg
                    .get("handover")
                    .map(LaunchHandover::from_json_value)
                    .unwrap_or_default();
                let _ = tx.send(handover);
                if let Ok(guard) = repaint_clone.lock()
                    && let Some(ctx) = guard.as_ref()
                {
                    ctx.request_repaint();
                }
                let _ = stream.write_all(b"OK\n");
                let _ = stream.flush();
            }
        })?;

    Ok(SingleInstanceOutcome::Primary(SingleInstancePrimary {
        rx,
        repaint_ctx,
        _guard: SingleInstanceGuard {
            port_file,
            expected_contents,
        },
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn second_launch_hands_over_launch_code_to_primary() {
        let dir =
            std::env::temp_dir().join(format!("vietcal-single-instance-test-{}", generate_token()));
        let first = LaunchHandover {
            launch_code: Some("code-1".to_string()),
            ..Default::default()
        };
        let primary = match try_acquire_or_handover(&dir, &first).expect("primary acquire") {
            SingleInstanceOutcome::Primary(p) => p,
            SingleInstanceOutcome::HandedOff => panic!("first instance should be primary"),
        };

        let second = LaunchHandover {
            launch_code: Some("code-2".to_string()),
            launcher_url: Some("http://127.0.0.1:41234/".to_string()),
            launcher_secret: Some("sec-2".to_string()),
            deep_link: Some("vietcalendar://event/evt-1".to_string()),
            ..Default::default()
        };
        let outcome = try_acquire_or_handover(&dir, &second).expect("second handover");
        assert!(matches!(outcome, SingleInstanceOutcome::HandedOff));

        let received = primary
            .rx
            .recv_timeout(Duration::from_secs(2))
            .expect("primary should receive handover");
        assert_eq!(received, second);

        drop(primary);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn stale_port_file_is_replaced_by_new_primary() {
        let dir = std::env::temp_dir().join(format!(
            "vietcal-single-instance-stale-{}",
            generate_token()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        // Bind and immediately drop a listener to get an unused port
        let dead_port = TcpListener::bind(("127.0.0.1", 0))
            .unwrap()
            .local_addr()
            .unwrap()
            .port();
        std::fs::write(dir.join(PORT_FILE), format!("{dead_port}\nstale-token\n")).unwrap();

        let outcome = try_acquire_or_handover(&dir, &LaunchHandover::default())
            .expect("stale port should be replaced");
        assert!(matches!(outcome, SingleInstanceOutcome::Primary(_)));

        drop(outcome);
        let _ = std::fs::remove_dir_all(&dir);
    }
}

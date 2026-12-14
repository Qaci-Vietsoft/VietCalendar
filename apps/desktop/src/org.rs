//! Organization people search, follow overlays, and availability types matching the
//! Store contract in `openspec/changes/add-org-calendars-for-linked-accounts/design.md`.
//!
//! Kept isolated in `apps/desktop` so the frontend can wire against both a local fake
//! and the real `vietcal-store` facade once landed.

use chrono::NaiveDateTime;
use std::str::FromStr;
use vietcal_store::{AccountId, GroupStatus, OrgSource as StoreOrgSource};

/// Provider backing a colleague directory source.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum OrgProvider {
    VietCalendar,
    GoogleWorkspace,
    Microsoft365,
}

impl OrgProvider {
    pub fn display_label(self) -> &'static str {
        match self {
            Self::VietCalendar => "Tổ chức VietCalendar",
            Self::GoogleWorkspace => "Google Workspace",
            Self::Microsoft365 => "Microsoft 365",
        }
    }
}

/// Stable identifier of a directory source (provider + local account / server user key).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct OrgSource {
    pub provider: OrgProvider,
    pub account_key: String,
    pub server_url: Option<String>,
    pub user_id: Option<String>,
}

impl OrgSource {
    pub fn vietcalendar(user_id: impl Into<String>) -> Self {
        let uid = user_id.into();
        Self {
            provider: OrgProvider::VietCalendar,
            account_key: format!("vietcalendar:{uid}"),
            server_url: None,
            user_id: Some(uid),
        }
    }

    pub fn vietcalendar_session(server: impl Into<String>, user_id: impl Into<String>) -> Self {
        let server = server.into();
        let uid = user_id.into();
        Self {
            provider: OrgProvider::VietCalendar,
            account_key: format!("vietcalendar:{server}:{uid}"),
            server_url: Some(server),
            user_id: Some(uid),
        }
    }

    pub fn google_workspace(account_key: impl Into<String>) -> Self {
        Self {
            provider: OrgProvider::GoogleWorkspace,
            account_key: account_key.into(),
            server_url: None,
            user_id: None,
        }
    }

    pub fn microsoft_365(account_key: impl Into<String>) -> Self {
        Self {
            provider: OrgProvider::Microsoft365,
            account_key: account_key.into(),
            server_url: None,
            user_id: None,
        }
    }

    pub fn from_store(source: &StoreOrgSource) -> Self {
        match source {
            StoreOrgSource::VietCalendar { server, user_id } => {
                Self::vietcalendar_session(server.clone(), user_id.clone())
            }
            StoreOrgSource::Google(id) => Self::google_workspace(id.to_string()),
            StoreOrgSource::Microsoft(id) => Self::microsoft_365(id.to_string()),
        }
    }

    pub fn to_store(&self) -> Option<StoreOrgSource> {
        match self.provider {
            OrgProvider::VietCalendar => Some(StoreOrgSource::VietCalendar {
                server: self.server_url.clone()?,
                user_id: self.user_id.clone()?,
            }),
            OrgProvider::GoogleWorkspace => AccountId::from_str(&self.account_key)
                .ok()
                .map(StoreOrgSource::Google),
            OrgProvider::Microsoft365 => AccountId::from_str(&self.account_key)
                .ok()
                .map(StoreOrgSource::Microsoft),
        }
    }
}

/// Convert a `vietcal_store::PeopleGroup` into the UI `OrgSearchGroup`.
pub fn group_from_store(group: vietcal_store::PeopleGroup) -> OrgSearchGroup {
    let explanation = group.status.explanation(&group.source).map(str::to_string);
    let source = OrgSource::from_store(&group.source);
    let status = match group.status {
        GroupStatus::Ready => OrgSearchStatus::Ready,
        GroupStatus::ConsentRequired => OrgSearchStatus::ConsentRequired,
        GroupStatus::PersonalUnsupported => OrgSearchStatus::PersonalUnsupported {
            account_email: group.label.clone(),
        },
        GroupStatus::AdminRestricted => OrgSearchStatus::AdminRestricted,
        GroupStatus::Offline => OrgSearchStatus::Offline,
        GroupStatus::Failed => OrgSearchStatus::Failed(
            explanation.unwrap_or_else(|| "Chưa tải được danh bạ. Hãy thử lại.".to_string()),
        ),
    };
    let people = group
        .people
        .into_iter()
        .map(|p| OrgPerson {
            opaque_id: p.opaque_id,
            name: p.name,
            email: p.email,
            department: None,
        })
        .collect();
    OrgSearchGroup {
        source,
        label: group.label,
        status,
        people,
    }
}

/// Availability / authorization status of a source group in `Tìm người`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OrgSearchStatus {
    Ready,
    ConsentRequired,
    PersonalUnsupported { account_email: String },
    AdminRestricted,
    Offline,
    Failed(String),
}

/// A colleague or candidate returned from a directory source.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OrgPerson {
    pub opaque_id: String,
    pub name: String,
    pub email: String,
    pub department: Option<String>,
}

/// Grouped results for one source under `Tìm người`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OrgSearchGroup {
    pub source: OrgSource,
    pub label: String,
    pub status: OrgSearchStatus,
    pub people: Vec<OrgPerson>,
}

/// Access level resolved when adding a colleague's calendar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OrgFollowMode {
    Details,
    BusyOnly,
}

/// Outcome of an explicit `Thêm` action on a search result.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AddPersonOutcome {
    /// Async store request started; wait for `take_org_add_result`.
    Pending,
    Added {
        id: String,
        source: OrgSource,
        person: OrgPerson,
        mode: OrgFollowMode,
    },
    Denied(String),
    ConsentRequired(OrgSource),
    Failed(String),
}

/// Availability of one subject (guest or followed colleague) over a requested range.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SubjectAvailability {
    /// Known busy intervals (half-open `[start, end)` in local display time).
    /// An empty list means the subject is confirmed free for the entire range.
    Known(Vec<(NaiveDateTime, NaiveDateTime)>),
    /// Viewer has no permission to read availability for this subject.
    Denied,
    /// Schedule could not be determined (offline, external email, or provider error).
    Unavailable(String),
}

/// Returns true if an email address belongs to a personal Google consumer account.
pub fn is_personal_google_email(email: &str) -> bool {
    let lower = email.trim().to_ascii_lowercase();
    lower.ends_with("@gmail.com") || lower.ends_with("@googlemail.com")
}

/// Returns true if an email address belongs to a personal Microsoft consumer account.
pub fn is_personal_microsoft_email(email: &str) -> bool {
    let lower = email.trim().to_ascii_lowercase();
    lower.ends_with("@outlook.com")
        || lower.ends_with("@hotmail.com")
        || lower.ends_with("@live.com")
        || lower.ends_with("@msn.com")
}

/// Human-readable Vietnamese explanation for non-ready source statuses.
pub fn status_explanation(provider: OrgProvider, status: &OrgSearchStatus) -> Option<String> {
    match status {
        OrgSearchStatus::Ready => None,
        OrgSearchStatus::ConsentRequired => Some(match provider {
            OrgProvider::GoogleWorkspace => {
                "Cần cấp quyền đọc danh bạ Google Workspace để tìm đồng nghiệp.".to_string()
            }
            OrgProvider::Microsoft365 => {
                "Cần cấp quyền đọc danh bạ Microsoft 365 để tìm đồng nghiệp.".to_string()
            }
            OrgProvider::VietCalendar => {
                "Đăng nhập tài khoản Tổ chức VietCalendar để tìm đồng nghiệp.".to_string()
            }
        }),
        OrgSearchStatus::PersonalUnsupported { account_email } => Some(match provider {
            OrgProvider::GoogleWorkspace => {
                format!("{account_email} là tài khoản Gmail cá nhân nên không có danh bạ tổ chức.")
            }
            OrgProvider::Microsoft365 => format!(
                "{account_email} là tài khoản Outlook cá nhân nên không có danh bạ tổ chức."
            ),
            OrgProvider::VietCalendar => {
                "Tài khoản cá nhân chưa thuộc tổ chức VietCalendar.".to_string()
            }
        }),
        OrgSearchStatus::AdminRestricted => Some(
            "Quản trị viên tổ chức đã tắt tìm kiếm danh bạ hoặc yêu cầu phê duyệt quyền."
                .to_string(),
        ),
        OrgSearchStatus::Offline => {
            Some("Đang ngoại tuyến · không thể tìm danh bạ lúc này.".to_string())
        }
        OrgSearchStatus::Failed(msg) => Some(msg.clone()),
    }
}

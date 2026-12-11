//! Meeting link validation and provider recognition (VietMeet, Teams, Google Meet, Zoom, etc.).

use crate::{Result, error};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MeetingProvider {
    VietMeet,
    MicrosoftTeams,
    GoogleMeet,
    Zoom,
    Other,
}

impl MeetingProvider {
    pub fn label(self) -> &'static str {
        match self {
            Self::VietMeet => "VietMeet",
            Self::MicrosoftTeams => "Microsoft Teams",
            Self::GoogleMeet => "Google Meet",
            Self::Zoom => "Zoom",
            Self::Other => "Họp trực tuyến",
        }
    }
}

/// Validates that `raw` is a syntactically valid `http://` or `https://` URL with a non-empty host.
pub fn validate_meeting_url(raw: &str) -> Result<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(error("Meeting URL is empty"));
    }
    if trimmed.len() > 2048 {
        return Err(error("Meeting URL is too long"));
    }
    if trimmed.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return Err(error("Meeting URL must not contain whitespace"));
    }
    let lower = trimmed.to_ascii_lowercase();
    let rest = if let Some(r) = lower.strip_prefix("https://") {
        r
    } else if let Some(r) = lower.strip_prefix("http://") {
        r
    } else {
        return Err(error("Meeting URL must start with http:// or https://"));
    };
    let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
    let host_port = authority.rsplit('@').next().unwrap_or("");
    let host = if host_port.starts_with('[') {
        host_port
            .split_once(']')
            .map(|(h, _)| &h[1..])
            .unwrap_or("")
    } else {
        host_port.split(':').next().unwrap_or("")
    };
    if host.is_empty() || host.starts_with('.') || host.ends_with('.') || host.contains("..") {
        return Err(error("Meeting URL has an invalid host"));
    }
    Ok(trimmed.to_string())
}

/// Detects the meeting provider for a valid HTTP/HTTPS meeting URL.
/// Returns `None` if the URL is not a valid HTTP/HTTPS meeting link.
pub fn detect_provider(raw: &str) -> Option<MeetingProvider> {
    let valid = validate_meeting_url(raw).ok()?;
    let lower = valid.to_ascii_lowercase();
    let rest = lower
        .strip_prefix("https://")
        .or_else(|| lower.strip_prefix("http://"))?;
    let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
    let host_port = authority.rsplit('@').next().unwrap_or("");
    let host = host_port.split(':').next().unwrap_or("");

    if host == "vietmeet.vn"
        || host.ends_with(".vietmeet.vn")
        || host.contains("vietmeet")
        || host.starts_with("meet.vietsoft.")
    {
        Some(MeetingProvider::VietMeet)
    } else if host == "teams.microsoft.com"
        || host.ends_with(".teams.microsoft.com")
        || host == "teams.live.com"
        || host.ends_with(".teams.live.com")
    {
        Some(MeetingProvider::MicrosoftTeams)
    } else if host == "meet.google.com" {
        Some(MeetingProvider::GoogleMeet)
    } else if host == "zoom.us"
        || host.ends_with(".zoom.us")
        || host == "zoom.com"
        || host.ends_with(".zoom.com")
    {
        Some(MeetingProvider::Zoom)
    } else {
        Some(MeetingProvider::Other)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recognizes_major_and_other_meeting_providers() {
        assert_eq!(
            detect_provider("https://meet.vietmeet.vn/room/abc"),
            Some(MeetingProvider::VietMeet)
        );
        assert_eq!(
            detect_provider("https://teams.microsoft.com/l/meetup-join/123"),
            Some(MeetingProvider::MicrosoftTeams)
        );
        assert_eq!(
            detect_provider("https://meet.google.com/abc-defg-hij"),
            Some(MeetingProvider::GoogleMeet)
        );
        assert_eq!(
            detect_provider("https://us05web.zoom.us/j/123456789"),
            Some(MeetingProvider::Zoom)
        );
        assert_eq!(
            detect_provider("https://jitsi.example.edu.vn/lop-cs101"),
            Some(MeetingProvider::Other)
        );
        assert_eq!(
            detect_provider("http://localhost:8080/meet"),
            Some(MeetingProvider::Other)
        );
    }

    #[test]
    fn rejects_invalid_or_non_http_urls() {
        assert!(validate_meeting_url("").is_err());
        assert!(validate_meeting_url("javascript:alert(1)").is_err());
        assert!(validate_meeting_url("ftp://example.com/room").is_err());
        assert!(validate_meeting_url("https://").is_err());
        assert!(validate_meeting_url("https://meet.google.com/has space").is_err());
        assert_eq!(detect_provider("not-a-url"), None);
    }
}

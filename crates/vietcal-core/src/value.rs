use crate::{Result, error};
use chrono::{DateTime, SecondsFormat};
use serde_json::Value;

pub fn text(v: &Value) -> &str {
    v.as_str().unwrap_or("")
}

pub fn items(v: &Value) -> &[Value] {
    v.as_array().map(Vec::as_slice).unwrap_or_default()
}

pub fn int(v: &Value) -> i64 {
    v.as_i64().unwrap_or_default()
}

pub fn flag(v: &Value) -> bool {
    v.as_bool().unwrap_or_default()
}

pub fn iso(ms: i64) -> Result<String> {
    DateTime::from_timestamp_millis(ms)
        .map(|d| d.to_rfc3339_opts(SecondsFormat::Millis, true))
        .ok_or_else(|| error("Date-time out of range"))
}

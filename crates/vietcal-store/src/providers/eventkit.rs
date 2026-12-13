use super::*;
use chrono::{Datelike, TimeZone, Utc};
use serde_json::{Value, json};
use std::ffi::{CStr, CString, c_char};

unsafe extern "C" {
    fn vietcal_eventkit(json: *const c_char) -> *mut c_char;
    fn vietcal_eventkit_free(value: *mut c_char);
}

async fn operation(input: Value) -> Result<Value, StoreError> {
    tokio::task::spawn_blocking(move || {
        let input =
            CString::new(serde_json::to_vec(&input)?).map_err(|_| StoreError::InvalidSource)?;
        // The bridge takes a borrowed NUL-terminated request and returns its own allocation.
        let output = unsafe { vietcal_eventkit(input.as_ptr()) };
        if output.is_null() {
            return Err(StoreError::InvalidSource);
        }
        // Deserialize before freeing the bridge allocation.
        let value: Result<Value, _> =
            unsafe { serde_json::from_slice(CStr::from_ptr(output).to_bytes()) };
        unsafe { vietcal_eventkit_free(output) };
        let value = value?;
        match value["status"].as_str() {
            Some("unconfigured") => Err(StoreError::NotConfigured),
            Some("denied") => Err(StoreError::ReauthRequired),
            Some("readonly") => Err(StoreError::ReadOnly),
            Some("error") | None => Err(StoreError::InvalidSource),
            _ => Ok(value),
        }
    })
    .await
    .map_err(|_| StoreError::InvalidSource)?
}

pub(super) async fn discover(prompt: bool) -> Result<Vec<RemoteCalendar>, StoreError> {
    let result = operation(json!({"action":"discover","prompt":prompt})).await?;
    result["items"]
        .as_array()
        .ok_or(StoreError::InvalidSource)?
        .iter()
        .map(|item| {
            Ok(RemoteCalendar {
                locator: field(item, "id")?.into(),
                label: field(item, "name")?.into(),
                color: item["color"].as_str().map(str::to_owned),
                writable: item["writable"] == true,
            })
        })
        .collect()
}

pub(super) async fn pull(calendar: &str) -> Result<Subscription, StoreError> {
    let year = Utc::now().year();
    let boundary = |year| {
        Utc.with_ymd_and_hms(year, 1, 1, 0, 0, 0)
            .single()
            .map(|date| date.timestamp())
            .ok_or(StoreError::InvalidSource)
    };
    let result = operation(json!({"action":"pull","calendar":calendar,"from":boundary(year-4)?,"to":boundary(year+6)?})).await?;
    let items = result["items"]
        .as_array()
        .ok_or(StoreError::InvalidSource)?;
    let changes = items
        .iter()
        .map(|item| {
            Ok(RemoteChange {
                remote_id: field(item, "id")?.into(),
                version: item["changeKey"].as_str().map(str::to_owned),
                snapshot: Some(cloud::graph::decode(item)?),
            })
        })
        .collect::<Result<Vec<_>, StoreError>>()?;
    Ok(Subscription {
        changes,
        cursor: None,
        full: true,
    })
}

pub(super) async fn fetch_version(edit: &Edit) -> Result<Option<Written>, StoreError> {
    let Some(id) = &edit.remote_id else {
        return Ok(None);
    };
    let value = operation(json!({"action":"version","calendar":edit.locator,"id":id})).await?;
    if value["status"] == "missing" {
        return Ok(None);
    }
    Ok(Some(written(&value)?))
}

pub(super) async fn write(edit: &Edit) -> Result<WriteResult, StoreError> {
    let mut query = json!({
        "action":if edit.snapshot.is_some() {"save"} else {"delete"},
        "calendar":edit.locator,"operation":edit.operation,
    });
    if let Some(id) = &edit.remote_id {
        query["id"] = json!(id);
    } else if edit.snapshot.is_none() {
        return Ok(WriteResult::Applied(None));
    }
    if let Some(version) = &edit.version {
        query["version"] = json!(version);
    }
    if let Some(snapshot) = &edit.snapshot {
        query["event"] = cloud::graph::encode(snapshot, None)?;
    }
    let value = operation(query).await?;
    match value["status"].as_str() {
        Some("conflict") => Ok(WriteResult::Conflict),
        Some("missing") => Ok(WriteResult::Missing),
        Some("ok") if edit.snapshot.is_some() => Ok(WriteResult::Applied(Some(written(&value)?))),
        Some("ok") => Ok(WriteResult::Applied(None)),
        _ => Err(StoreError::InvalidSource),
    }
}

fn field<'a>(object: &'a Value, key: &str) -> Result<&'a str, StoreError> {
    object[key].as_str().ok_or(StoreError::InvalidSource)
}

fn written(value: &Value) -> Result<Written, StoreError> {
    Ok(Written {
        remote_id: field(value, "id")?.into(),
        version: value["version"].as_str().map(str::to_owned),
    })
}

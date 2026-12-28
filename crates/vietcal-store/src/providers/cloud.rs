mod google;
pub(super) mod graph;
mod meeting;
pub(crate) mod org;

use super::*;
use serde_json::{Value, json};
use vietcal_client::{
    AllDay, EventKind, Reminder, ReminderChannel, Repeat, SolarRule, Timed, When,
};

/// Changing one of these on a meeting tells its guests.
const NOTIFY_FIELDS: [&str; 5] = ["start", "end", "location", "summary", "recurrence"];
/// What a guest may change on their own copy of a meeting.
const OWN_FIELDS: [&str; 3] = ["reminders", "isReminderOn", "reminderMinutesBeforeStart"];

pub(crate) struct Session {
    provider: Provider,
    base: Url,
    token: String,
}

impl Session {
    pub fn new(provider: Provider, token: String) -> Result<Self, StoreError> {
        let base = https_url(match provider {
            Provider::Google => "https://www.googleapis.com/calendar/v3/",
            Provider::Microsoft => "https://graph.microsoft.com/v1.0/",
            _ => return Err(StoreError::InvalidSource),
        })?;
        Ok(Self {
            provider,
            base,
            token,
        })
    }

    fn url(&self, segments: &[&str]) -> Result<Url, StoreError> {
        let mut url = self.base.clone();
        url.path_segments_mut()
            .map_err(|_| StoreError::InvalidSource)?
            .pop_if_empty()
            .extend(segments);
        Ok(url)
    }

    fn next_link(&self, value: &str) -> Result<Url, StoreError> {
        let url = Url::parse(value).map_err(|_| StoreError::InvalidSource)?;
        if url.origin() != self.base.origin()
            || !url.path().starts_with(self.base.path())
            || !url.username().is_empty()
            || url.password().is_some()
            || url.fragment().is_some()
        {
            return Err(StoreError::InvalidSource);
        }
        Ok(url)
    }

    fn request(
        &self,
        http: &reqwest::Client,
        method: reqwest::Method,
        url: Url,
    ) -> reqwest::RequestBuilder {
        let request = http.request(method, url).bearer_auth(&self.token);
        if self.provider == Provider::Microsoft {
            request.header(
                "Prefer",
                r#"IdType="ImmutableId", outlook.timezone="UTC", outlook.body-content-type="text""#,
            )
        } else {
            request
        }
    }

    async fn get(&self, http: &reqwest::Client, url: Url) -> Result<Response, StoreError> {
        send(self.request(http, reqwest::Method::GET, url)).await
    }

    pub async fn discover(
        &self,
        http: &reqwest::Client,
    ) -> Result<Vec<RemoteCalendar>, StoreError> {
        match self.provider {
            Provider::Google => self.google_discover(http).await,
            _ => self.graph_discover(http).await,
        }
    }

    pub async fn pull(
        &self,
        http: &reqwest::Client,
        locator: &str,
        cursor: Option<&str>,
        range: Option<&Range>,
    ) -> Result<Subscription, StoreError> {
        match self.provider {
            Provider::Google => self.google_pull(http, locator, cursor).await,
            _ => self.graph_pull(http, locator, cursor, range).await,
        }
    }

    fn event_url(&self, locator: &str, id: Option<&str>) -> Result<Url, StoreError> {
        let mut path = match self.provider {
            Provider::Google => vec!["calendars", locator, "events"],
            _ => vec!["me", "calendars", graph::calendar_id(locator), "events"],
        };
        path.extend(id);
        self.url(&path)
    }

    fn version(&self, body: &Value) -> Option<String> {
        if self.provider == Provider::Google {
            optional(body, "etag")
        } else {
            optional(body, "@odata.etag")
                .or_else(|| optional(body, "changeKey").map(|key| format!("W/\"{key}\"")))
        }
    }

    fn written(&self, body: &Value) -> Result<Written, StoreError> {
        Ok(Written {
            remote_id: required(body, "id")?.into(),
            version: self.version(body),
        })
    }

    pub async fn fetch_version(
        &self,
        http: &reqwest::Client,
        edit: &Edit,
    ) -> Result<Option<Written>, StoreError> {
        let id = edit.remote_id.as_deref();
        if id.is_none() && self.provider != Provider::Google {
            return Ok(None);
        }
        let fallback = google::operation_id(&edit.operation);
        let response = self
            .get(http, self.event_url(&edit.locator, id.or(Some(&fallback)))?)
            .await?;
        if response.status() == StatusCode::NOT_FOUND || response.status() == StatusCode::GONE {
            return Ok(None);
        }
        let item = json_response::<Value>(response).await?;
        if item["status"] == "cancelled" {
            return Ok(None);
        }
        let mut written = self.written(&item)?;
        if id.is_some() && self.decode(&item)?.meeting.is_some() {
            // Without a version the next write reads the meeting and merges into it.
            written.version = None;
        }
        Ok(Some(written))
    }

    fn decode(&self, item: &Value) -> Result<Snapshot, StoreError> {
        match self.provider {
            Provider::Google => google::decode(item, None),
            _ => graph::decode(item),
        }
    }

    /// Drop the fields of `payload` that `other` already holds. Times are compared as instants.
    fn drop_equal(&self, payload: &mut Value, wanted: &Snapshot, other: &Snapshot, zone: bool) {
        let Ok(theirs) = encode(self.provider, &other.without_shared_changes(other), None) else {
            return;
        };
        let same_when = same_when(&wanted.body.when, &other.body.when, zone);
        let place = |value: &Value| value.get("displayName").unwrap_or(value).clone();
        if let Some(fields) = payload.as_object_mut() {
            fields.retain(|key, value| match key.as_str() {
                "start" | "end" => !same_when,
                "description" | "summary" | "subject" => !same_text(value, &theirs[key]),
                "location" => !same_text(&place(value), &place(&theirs[key])),
                "body" => !same_text(&value["content"], &theirs[key]["content"]),
                _ => theirs.get(key) != Some(value),
            });
        }
    }

    /// Whether the provider named a time zone we can compare with the local one.
    fn zone_known(&self, item: &Value) -> bool {
        match self.provider {
            Provider::Google => item["start"]["timeZone"].as_str(),
            _ => item["originalStartTimeZone"].as_str(),
        }
        .is_some_and(|zone| vietcal_core::time::zone(zone).is_ok())
    }

    pub async fn write(
        &self,
        http: &reqwest::Client,
        edit: &Edit,
    ) -> Result<WriteResult, StoreError> {
        use reqwest::Method;
        let creating = edit.remote_id.is_none();
        let method = match (creating, &edit.snapshot) {
            (true, None) => return Ok(WriteResult::Applied(None)),
            (true, Some(_)) => Method::POST,
            (false, None) => Method::DELETE,
            (false, Some(_)) => Method::PATCH,
        };
        let mut url = self.event_url(&edit.locator, edit.remote_id.as_deref())?;
        let before = edit.previous.as_ref();
        let after = edit.snapshot.as_ref();
        let guests_before = before
            .map(|snapshot| snapshot.body.guests.as_slice())
            .unwrap_or_default();
        let guests_after = after
            .map(|snapshot| snapshot.body.guests.as_slice())
            .unwrap_or_default();
        let mut version = edit.version.clone();
        let mut notify = creating && !guests_after.is_empty();
        let mut payload = after
            .map(|snapshot| match before.filter(|_| !creating) {
                Some(before) => {
                    let series = snapshot.without_shared_changes(before);
                    encode(self.provider, &series, None)
                }
                None => {
                    let operation = creating.then_some(edit.operation.as_str());
                    encode(self.provider, snapshot, operation)
                }
            })
            .transpose()?;
        let mut meeting = false;
        if creating {
            if after.is_some_and(Snapshot::is_invitation) {
                // Someone else's meeting must never be sent again as our own.
                return Err(StoreError::ReadOnly);
            }
            if notify {
                payload.as_mut().ok_or(StoreError::InvalidSource)?["attendees"] =
                    meeting::new_attendees(self.provider, guests_after);
            }
        } else {
            meeting = !guests_before.is_empty()
                || !guests_after.is_empty()
                || before.is_some_and(|snapshot| snapshot.meeting.is_some());
            // A guest's answer changes the version, and a lost response hides a write that
            // worked. Read the meeting first and send only what it does not hold yet.
            let current = if meeting || before.is_none() || version.is_none() || edit.undoing {
                let response = self.get(http, url.clone()).await?;
                let item = if matches!(response.status(), StatusCode::NOT_FOUND | StatusCode::GONE)
                {
                    json!({"status":"cancelled"})
                } else {
                    json_response(response).await?
                };
                if item["status"] == "cancelled" || after.is_some() && item["isCancelled"] == true {
                    return match after {
                        None => Ok(WriteResult::Applied(None)),
                        Some(after) if meeting && (!edit.restoring || after.is_invitation()) => {
                            Err(StoreError::StaleRevision)
                        }
                        Some(_) => Ok(WriteResult::Missing),
                    };
                }
                let remote = self.decode(&item)?;
                version = self.version(&item);
                meeting |= remote.meeting.is_some() || item["attendeesOmitted"] == true;
                Some((item, remote))
            } else {
                None
            };
            let remote = current.as_ref().map(|(_, remote)| remote);
            let invited = remote.is_some_and(Snapshot::is_invitation);
            if remote.is_some_and(Snapshot::is_someone_elses) {
                return Err(StoreError::ReadOnly);
            }
            if let (Some(payload), Some(after)) = (&mut payload, after) {
                if let Some(before) = before {
                    self.drop_equal(payload, after, before, true);
                    if let Some((item, remote)) = current.as_ref().filter(|_| edit.undoing) {
                        // Take back only what the undone edit left there.
                        let undone = before.without_shared_changes(before);
                        let mut changed = encode(self.provider, &undone, None)?;
                        self.drop_equal(&mut changed, before, remote, self.zone_known(item));
                        if let Some(fields) = payload.as_object_mut() {
                            fields.retain(|key, _| changed.get(key).is_none());
                        }
                    }
                }
                if let Some((item, remote)) = &current {
                    self.drop_equal(payload, after, remote, self.zone_known(item));
                    let changes = meeting::GuestChanges::between(guests_before, guests_after);
                    if !changes.is_empty() && !meeting::is_organizer(self.provider, item) {
                        return Err(StoreError::ReadOnly);
                    }
                    if let Some(attendees) = changes.merge(self.provider, item)? {
                        payload["attendees"] = attendees;
                        notify = true;
                    }
                    let mut fields = payload.as_object().into_iter().flat_map(|o| o.keys());
                    if remote.meeting.as_ref().is_some_and(|m| !m.editable) {
                        if fields.any(|key| !OWN_FIELDS.contains(&key.as_str())) {
                            return Err(StoreError::ReadOnly);
                        }
                    } else if !invited && remote.meeting.is_some() {
                        notify |= fields.any(|key| NOTIFY_FIELDS.contains(&key.as_str()));
                    }
                }
                if payload.as_object().is_some_and(|fields| fields.is_empty()) {
                    return Ok(WriteResult::Applied(Some(Written {
                        remote_id: edit.remote_id.clone().ok_or(StoreError::InvalidSource)?,
                        version,
                    })));
                }
            } else {
                // A guest only removes the meeting from their own calendar.
                notify = meeting && !invited;
            }
        }
        if notify && self.provider == Provider::Google {
            url.query_pairs_mut().append_pair("sendUpdates", "all");
        }
        let mut request = self.request(http, method, url.clone());
        if !creating {
            let Some(version) = &version else {
                return Ok(WriteResult::Conflict);
            };
            request = request.header(reqwest::header::IF_MATCH, version);
        }
        if let Some(payload) = &payload {
            request = request.json(payload);
        }
        let response = send_tracked(request, &edit.sent).await?;
        match response.status() {
            StatusCode::CONFLICT if creating && self.provider == Provider::Google => {
                Ok(match self.fetch_version(http, edit).await? {
                    Some(written) => WriteResult::Applied(Some(written)),
                    None => WriteResult::Conflict,
                })
            }
            StatusCode::PRECONDITION_FAILED | StatusCode::CONFLICT => Ok(WriteResult::Conflict),
            StatusCode::NOT_FOUND | StatusCode::GONE
                if meeting && after.is_some() && !edit.restoring =>
            {
                Err(StoreError::StaleRevision)
            }
            StatusCode::NOT_FOUND | StatusCode::GONE => Ok(WriteResult::Missing),
            StatusCode::FORBIDDEN => {
                let insufficient_scope = response
                    .headers()
                    .get(reqwest::header::WWW_AUTHENTICATE)
                    .and_then(|value| value.to_str().ok())
                    .is_some_and(|value| value.contains(r#"error="insufficient_scope""#));
                if insufficient_scope {
                    return Err(StoreError::ReauthRequired);
                }
                if self.provider == Provider::Google
                    && let Ok(body) = json_response_body::<Value>(response).await
                    && (body["error"]["errors"].as_array().is_some_and(|errors| {
                        errors
                            .iter()
                            .any(|error| error["reason"] == "insufficientPermissions")
                    }) || body["error"]["details"].as_array().is_some_and(|details| {
                        details
                            .iter()
                            .any(|detail| detail["reason"] == "ACCESS_TOKEN_SCOPE_INSUFFICIENT")
                    }))
                {
                    return Err(StoreError::ReauthRequired);
                }
                Err(StoreError::ReadOnly)
            }
            status if status.is_success() => {
                let result = if edit.snapshot.is_none() {
                    None
                } else {
                    Some(self.written(&json_response_body(response).await?)?)
                };
                Ok(WriteResult::Applied(result))
            }
            _ => Err(StoreError::InvalidSource),
        }
    }
}

pub(crate) fn encode(
    provider: Provider,
    snapshot: &Snapshot,
    operation: Option<&str>,
) -> Result<Value, StoreError> {
    match provider {
        Provider::Google => google::encode(snapshot, operation),
        Provider::Microsoft => graph::encode(snapshot, operation),
        _ => Err(StoreError::InvalidSource),
    }
}

fn same_text(a: &Value, b: &Value) -> bool {
    let text = |value: &Value| {
        value
            .as_str()
            .unwrap_or_default()
            .replace("\r\n", "\n")
            .trim()
            .to_owned()
    };
    text(a) == text(b)
}

fn same_when(a: &When, b: &When, zone: bool) -> bool {
    match (a, b) {
        (When::AllDay(a), When::AllDay(b)) => {
            (&a.start_date, &a.end_date) == (&b.start_date, &b.end_date)
        }
        (When::Timed(a), When::Timed(b)) => {
            let instant = |text: &str| vietcal_core::time::instant(text).ok();
            instant(&a.start).is_some()
                && instant(&a.start) == instant(&b.start)
                && instant(&a.end) == instant(&b.end)
                && (!zone || a.timezone == b.timezone)
        }
        _ => false,
    }
}

fn required<'a>(object: &'a Value, field: &str) -> Result<&'a str, StoreError> {
    object[field]
        .as_str()
        .filter(|value| !value.is_empty())
        .ok_or(StoreError::InvalidSource)
}

fn optional(object: &Value, field: &str) -> Option<String> {
    required(object, field).ok().map(str::to_owned)
}

fn items<'a>(object: &'a Value, field: &str) -> Result<&'a [Value], StoreError> {
    object[field]
        .as_array()
        .map(Vec::as_slice)
        .ok_or(StoreError::InvalidSource)
}

fn event_input(title: &str, when: When) -> EventInput {
    EventInput {
        calendar_id: String::new(),
        title: title.to_owned(),
        when,
        kind: EventKind::Event,
        busy: true,
        guests: vec![],
        resource_ids: vec![],
        reminders: vec![],
        repeat: None,
        description: None,
        location: None,
        meeting_url: None,
    }
}

fn timezone(zone: Option<&str>) -> String {
    zone.filter(|zone| vietcal_core::time::zone(zone).is_ok())
        .unwrap_or("UTC")
        .into()
}

#[cfg(test)]
pub(crate) mod tests;

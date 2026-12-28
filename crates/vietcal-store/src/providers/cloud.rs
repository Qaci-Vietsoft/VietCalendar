mod google;
pub(super) mod graph;
mod meeting;
pub(crate) mod org;

use super::*;
use serde_json::{Value, json};
use vietcal_client::{
    AllDay, EventKind, Reminder, ReminderChannel, Repeat, SolarRule, Timed, When,
};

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
        if id.is_some() && item["attendees"].as_array().is_some_and(|a| !a.is_empty()) {
            // A legacy or stale local copy can be missing the attendee list entirely.
            return Err(StoreError::StaleRevision);
        }
        Ok(Some(self.written(&item)?))
    }

    fn decode(&self, item: &Value) -> Result<Snapshot, StoreError> {
        match self.provider {
            Provider::Google => google::decode(item, None),
            _ => graph::decode(item),
        }
    }

    fn patch_already_applied(
        &self,
        payload: Option<&Value>,
        current: &Snapshot,
        guest_changes: &meeting::GuestChanges<'_>,
        item: &Value,
    ) -> Result<bool, StoreError> {
        let Some(payload) = payload.and_then(Value::as_object) else {
            return Ok(false);
        };
        let current = encode(self.provider, current, None)?;
        Ok(payload
            .iter()
            .all(|(key, value)| key == "attendees" || current.get(key) == Some(value))
            && guest_changes.merge(self.provider, item)?.is_none())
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
        let guest_changes = meeting::GuestChanges::between(guests_before, guests_after);
        let mut meeting = !guests_before.is_empty()
            || !guests_after.is_empty()
            || before.is_some_and(|snapshot| snapshot.meeting.is_some());
        let mut notify = creating && !guests_after.is_empty();
        let mut payload = after
            .map(|snapshot| {
                encode(
                    self.provider,
                    snapshot,
                    creating.then_some(edit.operation.as_str()),
                )
            })
            .transpose()?;
        if creating {
            if !guests_after.is_empty() {
                payload.as_mut().ok_or(StoreError::InvalidSource)?["attendees"] =
                    meeting::new_attendees(self.provider, guests_after);
            }
        } else {
            // For meeting writes, read before a retry as well as checking the ETag on the write.
            // This also lets a queued v0.1.3 edit discover attendees it did not cache.
            let current = if meeting || before.is_none() {
                let response = self.get(http, url.clone()).await?;
                if matches!(response.status(), StatusCode::NOT_FOUND | StatusCode::GONE) {
                    return if after.is_none() {
                        Ok(WriteResult::Applied(None))
                    } else if meeting {
                        Err(StoreError::StaleRevision)
                    } else {
                        Ok(WriteResult::Missing)
                    };
                }
                let item: Value = json_response(response).await?;
                if item["status"] == "cancelled" {
                    return if after.is_none() {
                        Ok(WriteResult::Applied(None))
                    } else {
                        Err(StoreError::StaleRevision)
                    };
                }
                let remote = self.decode(&item)?;
                meeting |= remote.meeting.is_some() || item["attendeesOmitted"] == true;
                if remote.meeting.as_ref().is_some_and(|m| !m.editable) {
                    return Err(StoreError::ReadOnly);
                }
                Some((item, remote))
            } else {
                None
            };
            if let Some(payload) = &mut payload {
                let original = before.or_else(|| current.as_ref().map(|(_, snapshot)| snapshot));
                if let Some(previous) =
                    original.and_then(|snapshot| encode(self.provider, snapshot, None).ok())
                {
                    payload
                        .as_object_mut()
                        .expect("event payload is an object")
                        .retain(|key, value| previous.get(key) != Some(value));
                }
                if let Some((item, _)) = &current
                    && let Some(attendees) = guest_changes.merge(self.provider, item)?
                {
                    payload["attendees"] = attendees;
                    notify = true;
                }
                // Notify for meeting updates on events this app created. A regular edit
                // of a provider-created meeting leaves its attendees and mail settings alone.
                let app_meeting = edit
                    .remote_id
                    .as_deref()
                    .is_some_and(google::has_generated_id);
                notify |= meeting
                    && (payload.get("recurrence").is_some()
                        || app_meeting
                            && payload
                                .as_object()
                                .is_some_and(|fields| fields.keys().any(|key| key != "reminders")));
            } else {
                notify = meeting;
            }
            if let Some((item, remote)) = &current {
                let written = self.written(item)?;
                if meeting && written.version != edit.version {
                    if self.patch_already_applied(payload.as_ref(), remote, &guest_changes, item)? {
                        return Ok(WriteResult::Applied(Some(written)));
                    }
                    return Err(StoreError::StaleRevision);
                }
            }
            if payload
                .as_ref()
                .and_then(Value::as_object)
                .is_some_and(|p| p.is_empty())
            {
                let written = if let Some((item, _)) = &current {
                    self.written(item)?
                } else {
                    Written {
                        remote_id: edit.remote_id.clone().ok_or(StoreError::InvalidSource)?,
                        version: edit.version.clone(),
                    }
                };
                return Ok(WriteResult::Applied(Some(written)));
            }
        }
        if notify && self.provider == Provider::Google {
            url.query_pairs_mut().append_pair("sendUpdates", "all");
        }
        let mut request = self.request(http, method, url.clone());
        if !creating {
            let Some(version) = &edit.version else {
                return Ok(WriteResult::Conflict);
            };
            request = request.header(reqwest::header::IF_MATCH, version);
        }
        if let Some(payload) = &payload {
            request = request.json(payload);
        }
        let response = send(request).await?;
        match response.status() {
            StatusCode::CONFLICT if creating && self.provider == Provider::Google => {
                Ok(match self.fetch_version(http, edit).await? {
                    Some(written) => WriteResult::Applied(Some(written)),
                    None => WriteResult::Conflict,
                })
            }
            StatusCode::PRECONDITION_FAILED | StatusCode::CONFLICT if meeting && !creating => {
                // A successful write with a lost response changes the ETag. Never rebase a
                // meeting write and send it twice. Accept a retry only if its effect is visible.
                url.set_query(None);
                let response = self.get(http, url).await?;
                if matches!(response.status(), StatusCode::NOT_FOUND | StatusCode::GONE) {
                    return if after.is_none() {
                        Ok(WriteResult::Applied(None))
                    } else {
                        Err(StoreError::StaleRevision)
                    };
                }
                let item: Value = json_response(response).await?;
                if item["status"] == "cancelled" && after.is_none() {
                    return Ok(WriteResult::Applied(None));
                }
                let current = self.decode(&item)?;
                if self.patch_already_applied(payload.as_ref(), &current, &guest_changes, &item)? {
                    return Ok(WriteResult::Applied(Some(self.written(&item)?)));
                }
                Err(StoreError::StaleRevision)
            }
            StatusCode::PRECONDITION_FAILED | StatusCode::CONFLICT => Ok(WriteResult::Conflict),
            StatusCode::NOT_FOUND | StatusCode::GONE if meeting && after.is_some() => {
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

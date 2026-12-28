use super::*;
use chrono::{DateTime, Utc};
use std::collections::HashMap;

impl Session {
    pub(super) async fn google_discover(
        &self,
        http: &reqwest::Client,
    ) -> Result<Vec<RemoteCalendar>, StoreError> {
        let mut url = self.url(&["users", "me", "calendarList"])?;
        let mut calendars = Vec::new();
        loop {
            let page: Value = json_response(self.get(http, url.clone()).await?).await?;
            for item in items(&page, "items")? {
                calendars.push(RemoteCalendar {
                    locator: required(item, "id")?.into(),
                    label: item["summaryOverride"]
                        .as_str()
                        .or_else(|| item["summary"].as_str())
                        .unwrap_or("Google")
                        .into(),
                    color: optional(item, "backgroundColor"),
                    writable: matches!(item["accessRole"].as_str(), Some("owner" | "writer")),
                });
            }
            let Some(next) = page["nextPageToken"].as_str() else {
                return Ok(calendars);
            };
            url = self.url(&["users", "me", "calendarList"])?;
            url.query_pairs_mut().append_pair("pageToken", next);
        }
    }

    pub(super) async fn google_pull(
        &self,
        http: &reqwest::Client,
        locator: &str,
        cursor: Option<&str>,
    ) -> Result<Subscription, StoreError> {
        let mut cursor = cursor;
        loop {
            let Some((events, token, zone)) = self.google_events(http, locator, cursor).await?
            else {
                if cursor.take().is_some() {
                    continue;
                }
                return Err(StoreError::InvalidSource);
            };
            // An exception is part of a series in the local store. Read the whole collection
            // when exceptions change so untouched exceptions remain attached to their master.
            if cursor.is_some()
                && events.iter().any(|item| {
                    item["recurringEventId"].is_string() || item["recurrence"].is_array()
                })
            {
                cursor = None;
                continue;
            }
            let mut changes = HashMap::new();
            let mut exceptions = Vec::new();
            for item in events {
                if item["recurringEventId"].is_string() {
                    exceptions.push(item);
                    continue;
                }
                let remote_id = required(&item, "id")?.to_owned();
                let snapshot = if item["status"] == "cancelled" {
                    None
                } else {
                    Some(decode(&item, zone.as_deref())?)
                };
                changes.insert(
                    remote_id.clone(),
                    RemoteChange {
                        remote_id,
                        snapshot,
                        version: self.version(&item),
                    },
                );
            }
            for item in exceptions {
                let id = required(&item, "recurringEventId")?;
                let Some(master) = changes
                    .get_mut(id)
                    .and_then(|change| change.snapshot.as_mut())
                else {
                    continue;
                };
                let key = date_key(&item["originalStartTime"])?;
                let replacement = if item["status"] == "cancelled" {
                    None
                } else {
                    let decoded = decode(&item, zone.as_deref())?;
                    if let Some(meeting) = decoded.meeting {
                        master.exception_meetings.insert(key.clone(), meeting);
                    }
                    // A guest's answer alone does not make the date differ from the series.
                    if master.generates(&key, &decoded.body)? {
                        continue;
                    }
                    Some(decoded.body)
                };
                master.exceptions.insert(key, replacement);
            }
            return Ok(Subscription {
                changes: changes.into_values().collect(),
                cursor: Some(token),
                full: cursor.is_none(),
            });
        }
    }

    async fn google_events(
        &self,
        http: &reqwest::Client,
        locator: &str,
        cursor: Option<&str>,
    ) -> Result<Option<(Vec<Value>, String, Option<String>)>, StoreError> {
        let mut base = self.event_url(locator, None)?;
        base.query_pairs_mut()
            .extend_pairs([("showDeleted", "true"), ("singleEvents", "false")]);
        if let Some(cursor) = cursor {
            base.query_pairs_mut().append_pair("syncToken", cursor);
        }
        let mut url = base.clone();
        let mut events = Vec::new();
        loop {
            let response = self.get(http, url).await?;
            if response.status() == StatusCode::GONE {
                return Ok(None);
            }
            let mut page: Value = json_response(response).await?;
            let items = page["items"]
                .as_array_mut()
                .ok_or(StoreError::InvalidSource)?;
            events.append(items);
            let Some(next) = page["nextPageToken"].as_str() else {
                return Ok(Some((
                    events,
                    required(&page, "nextSyncToken")?.into(),
                    optional(&page, "timeZone"),
                )));
            };
            url = base.clone();
            url.query_pairs_mut().append_pair("pageToken", next);
        }
    }
}

fn date_key(time: &Value) -> Result<String, StoreError> {
    if let Some(day) = optional(time, "date") {
        return Ok(day);
    }
    let instant = DateTime::parse_from_rfc3339(required(time, "dateTime")?)
        .map_err(|_| StoreError::InvalidSource)?;
    Ok(instant
        .with_timezone(&Utc)
        .format("%Y-%m-%dT%H:%M:%S%.3fZ")
        .to_string())
}

pub(super) fn decode(item: &Value, calendar_zone: Option<&str>) -> Result<Snapshot, StoreError> {
    let start = &item["start"];
    let end = &item["end"];
    let tz = timezone(start["timeZone"].as_str().or(calendar_zone));
    let when = if start["date"].is_string() {
        When::AllDay(AllDay {
            start_date: required(start, "date")?.into(),
            end_date: required(end, "date")?.into(),
            timezone: tz,
        })
    } else {
        When::Timed(Timed {
            start: required(start, "dateTime")?.into(),
            end: required(end, "dateTime")?.into(),
            timezone: tz,
        })
    };
    let mut body = event_input(
        item["summary"].as_str().unwrap_or("(Không có tiêu đề)"),
        when,
    );
    body.description = optional(item, "description");
    body.location = optional(item, "location");
    body.busy = item["transparency"] != "transparent";
    if let Some(reminders) = item["reminders"]["overrides"].as_array() {
        body.reminders = reminders
            .iter()
            .filter_map(|reminder| {
                Some(Reminder {
                    channel: match reminder["method"].as_str()? {
                        "email" => ReminderChannel::Email,
                        "popup" => ReminderChannel::InApp,
                        _ => return None,
                    },
                    minutes_before: reminder["minutes"].as_i64()?,
                })
            })
            .collect();
    }
    let mut snapshot = Snapshot::new(body);
    if let Some(rules) = item["recurrence"].as_array() {
        // Reuse the ICS recurrence parser for EXDATE, including timezone-qualified dates.
        if let Some(rule) = rules
            .iter()
            .filter_map(Value::as_str)
            .find_map(|rule| rule.strip_prefix("RRULE:"))
        {
            snapshot.body.repeat = Some(Repeat::SolarRule(SolarRule { rrule: rule.into() }));
        }
        let base = snapshot.to_ics("provider")?;
        let exdates = rules
            .iter()
            .filter_map(Value::as_str)
            .filter(|line| line.starts_with("EXDATE"));
        let extras = exdates.collect::<Vec<_>>().join("\r\n");
        if !extras.is_empty() {
            let merged = base.replacen("END:VEVENT", &format!("{extras}\r\nEND:VEVENT"), 1);
            if let Some((_, parsed)) = parse_ics(&merged, "", calendar_zone.unwrap_or("UTC"))?.pop()
            {
                snapshot.exceptions = parsed.exceptions;
            }
        }
    }
    meeting::read(Provider::Google, item, &mut snapshot);
    Ok(snapshot)
}

pub(super) fn operation_id(operation: &str) -> String {
    format!("vc{}", operation.replace('-', ""))
}

pub(super) fn encode(snapshot: &Snapshot, create: Option<&str>) -> Result<Value, StoreError> {
    if matches!(snapshot.body.repeat, Some(Repeat::LunarRule(_)))
        || snapshot.exceptions.values().any(Option::is_some)
    {
        return Err(StoreError::InvalidSource);
    }
    let body = &snapshot.body;
    let (start, end) = match &body.when {
        When::Timed(time) => (
            json!({"dateTime":time.start,"timeZone":time.timezone}),
            json!({"dateTime":time.end,"timeZone":time.timezone}),
        ),
        When::AllDay(time) => (
            json!({"date":time.start_date,"timeZone":time.timezone}),
            json!({"date":time.end_date,"timeZone":time.timezone}),
        ),
    };
    let ics = snapshot.to_ics("local")?;
    // Unfold long RRULE and EXDATE lines before passing them to the JSON API.
    let unfolded = ics.replace("\r\n ", "");
    let recurrence = unfolded
        .lines()
        .filter(|line| line.starts_with("RRULE:") || line.starts_with("EXDATE"))
        .collect::<Vec<_>>();
    let reminders = body.reminders.iter().map(|reminder| json!({
        "method": if reminder.channel == ReminderChannel::Email { "email" } else { "popup" },
        "minutes": reminder.minutes_before,
    })).collect::<Vec<_>>();
    let mut payload = json!({
        "summary":body.title,"description":body.description.as_deref().unwrap_or_default(),
        "location":body.location.as_deref().unwrap_or_default(),"start":start,"end":end,
        "transparency":if body.busy {"opaque"} else {"transparent"},
        "recurrence":recurrence, "reminders":{"useDefault":false,"overrides":reminders},
    });
    if let Some(operation) = create {
        payload["id"] = json!(operation_id(operation));
    }
    Ok(payload)
}

use super::*;
use crate::{FollowMode, Person, UtcRange};
use chrono::{DateTime, NaiveDateTime, TimeDelta, Utc};
use reqwest::Method;

impl Session {
    pub(crate) async fn directory(
        &self,
        http: &reqwest::Client,
        query: &str,
    ) -> Result<Vec<Person>, StoreError> {
        let google = self.provider == Provider::Google;
        let mut url = if google {
            #[cfg(test)]
            let base = if self.base.scheme() == "http" {
                self.url(&["people:searchDirectoryPeople"])?
            } else {
                people_url()?
            };
            #[cfg(not(test))]
            let base = people_url()?;
            base
        } else {
            self.url(&["users"])?
        };
        if google {
            url.query_pairs_mut().extend_pairs([
                ("query", query),
                ("readMask", "names,emailAddresses"),
                ("sources", "DIRECTORY_SOURCE_TYPE_DOMAIN_PROFILE"),
                ("pageSize", "50"),
            ]);
        } else {
            let query = query.replace('\'', "''");
            let filter = format!(
                "startswith(displayName,'{query}') or startswith(mail,'{query}') or startswith(userPrincipalName,'{query}')"
            );
            url.query_pairs_mut().extend_pairs([
                ("$filter", filter.as_str()),
                ("$select", "id,displayName,mail,userPrincipalName"),
                ("$top", "50"),
            ]);
        }
        let body = authorized(self.request(http, Method::GET, url)).await?;
        let results = if google && body.get("people").is_none() {
            &[]
        } else {
            items(&body, if google { "people" } else { "value" })?
        };
        let mut people: Vec<_> = results
            .iter()
            .filter_map(|p| {
                if google {
                    let addresses = p["emailAddresses"].as_array()?;
                    let primary = addresses
                        .iter()
                        .find(|a| a["metadata"]["primary"] == true)
                        .or_else(|| addresses.first())?;
                    let email = primary["value"].as_str()?.to_owned();
                    Some(Person {
                        opaque_id: email.to_ascii_lowercase(),
                        name: optional(&p["names"][0], "displayName")
                            .unwrap_or_else(|| email.clone()),
                        email,
                    })
                } else {
                    let email = optional(p, "mail").or_else(|| optional(p, "userPrincipalName"))?;
                    Some(Person {
                        opaque_id: p["id"].as_str()?.into(),
                        name: optional(p, "displayName").unwrap_or_else(|| email.clone()),
                        email,
                    })
                }
            })
            .collect();
        if google
            && email_candidate(query)
            && !people.iter().any(|p| p.email.eq_ignore_ascii_case(query))
        {
            people.push(Person {
                opaque_id: query.to_ascii_lowercase(),
                name: query.into(),
                email: query.into(),
            });
        }
        Ok(people)
    }

    pub(crate) async fn google_calendar_role(
        &self,
        http: &reqwest::Client,
        email: &str,
        insert: bool,
    ) -> Result<Option<FollowMode>, StoreError> {
        let calendar = self.url(&["users", "me", "calendarList", email])?;
        let lookup = || self.request(http, Method::GET, calendar.clone());
        let mut body = authorized(lookup()).await;
        if insert && matches!(body, Err(StoreError::ReadOnly)) {
            let request = self
                .request(
                    http,
                    Method::POST,
                    self.url(&["users", "me", "calendarList"])?,
                )
                .json(&json!({"id": email, "hidden": true}));
            let response = send(request).await?;
            body = if response.status() == StatusCode::CONFLICT {
                authorized(lookup()).await
            } else {
                authorized_response(response).await
            };
        }
        match body {
            Ok(body) => Ok(match body["accessRole"].as_str() {
                Some("reader" | "writer" | "owner") => Some(FollowMode::Details),
                Some("freeBusyReader") => Some(FollowMode::BusyOnly),
                _ => None,
            }),
            Err(StoreError::ReadOnly) => Ok(None),
            Err(error) => Err(error),
        }
    }

    pub(crate) async fn colleague_details(
        &self,
        http: &reqwest::Client,
        person: &Person,
        id: CalendarId,
        range: UtcRange,
    ) -> Result<Vec<Occurrence>, StoreError> {
        let google = self.provider == Provider::Google;
        let mut url = if google {
            self.url(&["calendars", &person.opaque_id, "events"])?
        } else {
            self.url(&["users", &person.opaque_id, "calendar", "calendarView"])?
        };
        let (start, end) = (range.start.to_rfc3339(), range.end.to_rfc3339());
        {
            let mut pairs = url.query_pairs_mut();
            if google {
                pairs.extend_pairs([
                    ("timeMin", start.as_str()),
                    ("timeMax", end.as_str()),
                    ("singleEvents", "true"),
                ]);
            } else {
                pairs.extend_pairs([
                    ("startDateTime", start.as_str()),
                    ("endDateTime", end.as_str()),
                ]);
            }
        }
        let base = url.clone();
        let mut records = Vec::new();
        let mut visited = std::collections::HashSet::new();
        let calendar = id.to_string();
        loop {
            if !visited.insert(url.clone()) || visited.len() > 1000 {
                return Err(StoreError::InvalidSource);
            }
            let body = authorized(self.request(http, Method::GET, url)).await?;
            for item in if google && body.get("items").is_none() {
                &[]
            } else {
                items(&body, if google { "items" } else { "value" })?
            } {
                if item["status"] == "cancelled" || item["isCancelled"] == true {
                    continue;
                }
                let snapshot = if google {
                    google::decode(item, body["timeZone"].as_str())?
                } else {
                    graph::decode(item)?
                };
                let mut occurrence = snapshot.occurrence(
                    required(item, "id")?,
                    required(item, "id")?.into(),
                    &snapshot.body,
                );
                occurrence.calendar_id = calendar.clone();
                occurrence.reminders.clear();
                records.push(occurrence);
            }
            url = if google {
                let Some(next) = body["nextPageToken"].as_str() else {
                    break;
                };
                let mut url = base.clone();
                url.query_pairs_mut().append_pair("pageToken", next);
                url
            } else {
                let Some(next) = body["@odata.nextLink"].as_str() else {
                    break;
                };
                self.next_link(next)?
            };
        }
        Ok(records)
    }

    pub(crate) async fn colleague_busy(
        &self,
        http: &reqwest::Client,
        email: &str,
        range: UtcRange,
    ) -> Result<Vec<UtcRange>, StoreError> {
        if self.provider == Provider::Google {
            let body = authorized(self.request(http, Method::POST, self.url(&["freeBusy"])?)
                .json(&json!({"timeMin": range.start.to_rfc3339(), "timeMax": range.end.to_rfc3339(), "items": [{"id": email}]}))).await?;
            let calendar = &body["calendars"][email];
            if let Some(errors) = calendar["errors"].as_array().filter(|v| !v.is_empty()) {
                return Err(
                    if errors
                        .iter()
                        .all(|e| matches!(e["reason"].as_str(), Some("notFound" | "forbidden")))
                    {
                        StoreError::ReadOnly
                    } else {
                        StoreError::InvalidSource
                    },
                );
            }
            return items(calendar, "busy")?
                .iter()
                .map(|i| interval(i, false))
                .collect();
        }
        let mut start = range.start;
        let mut busy = Vec::new();
        while start < range.end {
            let end = start
                .checked_add_signed(TimeDelta::days(60))
                .map_or(range.end, |limit| limit.min(range.end));
            let date = |t: DateTime<Utc>| json!({"dateTime": t.naive_utc().to_string().replace(' ', "T"), "timeZone":"UTC"});
            let body = authorized(
                self.request(
                    http,
                    Method::POST,
                    self.url(&["me", "calendar", "getSchedule"])?,
                )
                .json(&json!({"schedules":[email], "startTime":date(start), "endTime":date(end)})),
            )
            .await?;
            let schedule = items(&body, "value")?
                .iter()
                .find(|s| {
                    s["scheduleId"]
                        .as_str()
                        .is_some_and(|id| id.eq_ignore_ascii_case(email))
                })
                .ok_or(StoreError::InvalidSource)?;
            if !schedule["error"].is_null() {
                return Err(match schedule["error"]["responseCode"].as_str() {
                    Some("ErrorAccessDenied" | "ErrorMailRecipientNotFound") => {
                        StoreError::ReadOnly
                    }
                    _ => StoreError::InvalidSource,
                });
            }
            for item in items(schedule, "scheduleItems")?
                .iter()
                .filter(|i| i["status"] != "free")
            {
                busy.push(interval(item, true)?);
            }
            start = end;
        }
        Ok(busy)
    }
}

fn people_url() -> Result<Url, StoreError> {
    https_url("https://people.googleapis.com/v1/people:searchDirectoryPeople")
}

pub(crate) fn email_candidate(text: &str) -> bool {
    text.split_once('@').is_some_and(|(user, domain)| {
        !user.is_empty()
            && domain.contains('.')
            && !domain.contains('@')
            && !text.contains(char::is_whitespace)
    })
}

fn interval(value: &Value, graph: bool) -> Result<UtcRange, StoreError> {
    let parse = |key| {
        if graph {
            let time = &value[key];
            if time["timeZone"] != "UTC" {
                return Err(StoreError::InvalidSource);
            }
            NaiveDateTime::parse_from_str(required(time, "dateTime")?, "%Y-%m-%dT%H:%M:%S%.f")
                .map(|t| t.and_utc())
                .map_err(|_| StoreError::InvalidSource)
        } else {
            required(value, key)?
                .parse()
                .map_err(|_| StoreError::InvalidSource)
        }
    };
    let result = UtcRange {
        start: parse("start")?,
        end: parse("end")?,
    };
    if result.end <= result.start {
        return Err(StoreError::InvalidSource);
    }
    Ok(result)
}

async fn authorized(request: reqwest::RequestBuilder) -> Result<Value, StoreError> {
    authorized_response(send(request).await?).await
}

async fn authorized_response(response: Response) -> Result<Value, StoreError> {
    match response.status() {
        StatusCode::FORBIDDEN | StatusCode::UNAUTHORIZED | StatusCode::NOT_FOUND => {
            if response
                .headers()
                .get(reqwest::header::WWW_AUTHENTICATE)
                .and_then(|v| v.to_str().ok())
                .is_some_and(|v| v.contains("insufficient_scope"))
            {
                return Err(StoreError::ReauthRequired);
            }
            if response.status() == StatusCode::UNAUTHORIZED {
                return Err(StoreError::ReauthRequired);
            }
            let body: Value = json_response_body(response).await.unwrap_or_default();
            if body["error"]["details"].as_array().is_some_and(|d| {
                d.iter()
                    .any(|d| d["reason"] == "ACCESS_TOKEN_SCOPE_INSUFFICIENT")
            }) || body["error"]["errors"]
                .as_array()
                .is_some_and(|e| e.iter().any(|e| e["reason"] == "insufficientPermissions"))
            {
                return Err(StoreError::ReauthRequired);
            }
            Err(StoreError::ReadOnly)
        }
        status if status.is_success() => json_response_body(response).await,
        _ => Err(StoreError::InvalidSource),
    }
}

#[cfg(test)]
mod tests;

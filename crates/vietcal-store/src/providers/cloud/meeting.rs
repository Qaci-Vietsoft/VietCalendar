use super::*;
use crate::events::Meeting;
use vietcal_client::{Answer, Attendee, Guest, Reply, Response as MeetingReply};

fn answer(status: &Value) -> Answer {
    match status.as_str() {
        Some("accepted") => Answer::Yes,
        Some("declined") => Answer::No,
        Some("tentative" | "tentativelyAccepted") => Answer::Maybe,
        _ => Answer::Pending,
    }
}

fn address(provider: Provider, attendee: &Value) -> Option<&str> {
    match provider {
        Provider::Google => attendee["email"].as_str(),
        _ => attendee["emailAddress"]["address"].as_str(),
    }
}

/// Whether the provider says the user organizes this event. Anything else counts as no.
pub(super) fn is_organizer(provider: Provider, item: &Value) -> bool {
    match provider {
        Provider::Google => item["organizer"]["self"] == true,
        _ => item["isOrganizer"] == true,
    }
}

pub(super) fn read(provider: Provider, item: &Value, snapshot: &mut Snapshot) {
    let google = provider == Provider::Google;
    let organizer_is_user = is_organizer(provider, item);
    let mut attendees = Vec::new();
    let mut own_email = None;
    let mut own_answer = None;
    for guest in item["attendees"].as_array().into_iter().flatten() {
        let Some(email) = address(provider, guest) else {
            continue;
        };
        if google && guest["organizer"] == true {
            continue;
        }
        let status = if google {
            &guest["responseStatus"]
        } else {
            &guest["status"]["response"]
        };
        let name = if google {
            optional(guest, "displayName")
        } else {
            optional(&guest["emailAddress"], "name")
        };
        let answer = answer(status);
        if google && guest["self"] == true && !organizer_is_user {
            own_email = Some(email.to_owned());
            own_answer = Some(answer);
        }
        snapshot.body.guests.push(Guest {
            email: email.to_owned(),
            name,
        });
        attendees.push(Attendee {
            email: email.to_owned(),
            answer,
            note: optional(guest, "comment").unwrap_or_default(),
            proposal: None,
        });
    }
    // Outlook says "none" for an event the user was not invited to.
    if !google
        && !organizer_is_user
        && matches!(
            item["responseStatus"]["response"].as_str(),
            Some("notResponded" | "accepted" | "declined" | "tentativelyAccepted")
        )
    {
        own_answer = Some(answer(&item["responseStatus"]["response"]));
    }
    // Someone else's meeting may hide its guests.
    let hidden = item["attendeesOmitted"] == true
        || !organizer_is_user
            && (item["attendees"].as_array().is_some_and(|a| !a.is_empty())
                || item["guestsCanSeeOtherGuests"] == false
                || item["hideAttendees"] == true);
    if !attendees.is_empty() || own_answer.is_some() || hidden {
        let organizer = if google {
            optional(&item["organizer"], "displayName")
                .or_else(|| optional(&item["organizer"], "email"))
        } else {
            let organizer = &item["organizer"]["emailAddress"];
            optional(organizer, "name").or_else(|| optional(organizer, "address"))
        };
        snapshot.meeting = Some(Meeting {
            attendees,
            organizer: organizer.unwrap_or_default(),
            own_email,
            answer: own_answer,
            editable: organizer_is_user,
        });
    }
}

fn encode_guest(provider: Provider, guest: &Guest) -> Value {
    if provider == Provider::Google {
        let mut value = json!({"email":guest.email});
        if let Some(name) = &guest.name {
            value["displayName"] = json!(name);
        }
        value
    } else {
        let name = guest.name.as_deref().unwrap_or(&guest.email);
        json!({"emailAddress":{"address":guest.email,"name":name},"type":"required"})
    }
}

pub(super) fn new_attendees(provider: Provider, guests: &[Guest]) -> Value {
    Value::Array(
        guests
            .iter()
            .map(|guest| encode_guest(provider, guest))
            .collect(),
    )
}

pub(super) struct GuestChanges<'a> {
    added: Vec<&'a Guest>,
    removed: Vec<&'a Guest>,
}

impl<'a> GuestChanges<'a> {
    pub(super) fn between(before: &'a [Guest], after: &'a [Guest]) -> Self {
        let missing = |a: &'a [Guest], b: &[Guest]| {
            a.iter()
                .filter(|guest| {
                    !b.iter()
                        .any(|other| other.email.eq_ignore_ascii_case(&guest.email))
                })
                .collect::<Vec<_>>()
        };
        Self {
            added: missing(after, before),
            removed: missing(before, after),
        }
    }

    pub(super) fn is_empty(&self) -> bool {
        self.added.is_empty() && self.removed.is_empty()
    }

    pub(super) fn merge(
        &self,
        provider: Provider,
        item: &Value,
    ) -> Result<Option<Value>, StoreError> {
        if self.is_empty() {
            return Ok(None);
        }
        if item["attendeesOmitted"] == true {
            return Err(StoreError::StaleRevision);
        }
        let existing = if item["attendees"].is_null() {
            &[][..]
        } else {
            items(item, "attendees")?
        };
        let mut retained = Vec::new();
        for entry in existing {
            let email = address(provider, entry).ok_or(StoreError::StaleRevision)?;
            if !self
                .removed
                .iter()
                .any(|guest| guest.email.eq_ignore_ascii_case(email))
            {
                retained.push(if provider == Provider::Google {
                    // Keep optional/resource roles and replies, excluding read-only provider fields.
                    let mut guest = json!({});
                    for key in [
                        "email",
                        "displayName",
                        "optional",
                        "resource",
                        "responseStatus",
                        "comment",
                        "additionalGuests",
                    ] {
                        if let Some(value) = entry.get(key) {
                            guest[key] = value.clone();
                        }
                    }
                    guest
                } else {
                    json!({"emailAddress":entry["emailAddress"],"type":entry["type"]})
                });
            }
        }
        let kept = retained.len();
        for guest in &self.added {
            if !retained.iter().any(|entry| {
                address(provider, entry)
                    .is_some_and(|email| email.eq_ignore_ascii_case(&guest.email))
            }) {
                retained.push(encode_guest(provider, guest));
            }
        }
        Ok((kept != existing.len() || retained.len() != kept).then_some(Value::Array(retained)))
    }
}

impl Session {
    pub(crate) async fn reply_instance(
        &self,
        http: &reqwest::Client,
        locator: &str,
        id: &str,
        original: chrono::DateTime<chrono::Utc>,
    ) -> Result<String, StoreError> {
        let mut url = self.event_url(locator, Some(id))?;
        url.path_segments_mut()
            .map_err(|_| StoreError::InvalidSource)?
            .push("instances");
        let google = self.provider == Provider::Google;
        if google {
            url.query_pairs_mut()
                .append_pair("originalStart", &original.to_rfc3339());
        } else {
            let day = chrono::Duration::days(1);
            url.query_pairs_mut()
                .append_pair("startDateTime", &(original - day).to_rfc3339())
                .append_pair("endDateTime", &(original + day).to_rfc3339());
        }
        loop {
            let page: Value = json_response(self.get(http, url.clone()).await?).await?;
            for instance in items(&page, if google { "items" } else { "value" })? {
                if google
                    || instance["originalStart"]
                        .as_str()
                        .and_then(|value| chrono::DateTime::parse_from_rfc3339(value).ok())
                        .is_some_and(|value| value == original)
                {
                    return Ok(required(instance, "id")?.to_owned());
                }
            }
            if google {
                let Some(token) = page["nextPageToken"].as_str() else {
                    break;
                };
                url.set_query(None);
                url.query_pairs_mut()
                    .append_pair("originalStart", &original.to_rfc3339())
                    .append_pair("pageToken", token);
            } else {
                let Some(link) = page["@odata.nextLink"].as_str() else {
                    break;
                };
                url = self.next_link(link)?;
            }
        }
        Err(StoreError::InvalidSource)
    }

    pub(crate) async fn reply(
        &self,
        http: &reqwest::Client,
        locator: &str,
        id: &str,
        reply: MeetingReply,
    ) -> Result<(), StoreError> {
        use reqwest::Method;
        let url = self.event_url(locator, Some(id))?;
        let item: Value = json_response(self.get(http, url.clone()).await?).await?;
        let (expected, google_status, graph_action) = match reply.answer {
            Reply::Yes => (Answer::Yes, "accepted", "accept"),
            Reply::No => (Answer::No, "declined", "decline"),
            Reply::Maybe => (Answer::Maybe, "tentative", "tentativelyAccept"),
        };
        let request = if self.provider == Provider::Google {
            let attendee = item["attendees"]
                .as_array()
                .into_iter()
                .flatten()
                .find(|guest| guest["self"] == true && guest["organizer"] != true)
                .ok_or(StoreError::ReadOnly)?;
            if answer(&attendee["responseStatus"]) == expected
                && attendee["comment"].as_str().unwrap_or_default() == reply.note
            {
                return Ok(());
            }
            let mut url = url;
            url.query_pairs_mut().append_pair("sendUpdates", "all");
            let version = self.version(&item).ok_or(StoreError::StaleRevision)?;
            self.request(http, Method::PATCH, url)
                .header(reqwest::header::IF_MATCH, version)
                .json(&json!({"attendeesOmitted":true,"attendees":[{
                    "email":required(attendee, "email")?,
                    "responseStatus":google_status,"comment":reply.note
                }]}))
        } else {
            if item["isOrganizer"] != false || item["organizer"].is_null() {
                return Err(StoreError::ReadOnly);
            }
            if answer(&item["responseStatus"]["response"]) == expected {
                return Ok(());
            }
            let url = self.url(&["me", "events", id, graph_action])?;
            self.request(http, Method::POST, url)
                .json(&json!({"sendResponse":true,"comment":reply.note}))
        };
        let response = send(request).await?;
        match response.status() {
            status if status.is_success() => Ok(()),
            StatusCode::PRECONDITION_FAILED => Err(StoreError::StaleRevision),
            StatusCode::FORBIDDEN => Err(StoreError::ReadOnly),
            _ => Err(StoreError::InvalidSource),
        }
    }
}

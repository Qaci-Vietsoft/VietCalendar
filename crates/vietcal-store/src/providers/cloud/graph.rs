use super::*;
use chrono::{Datelike, NaiveDate, NaiveDateTime, TimeZone, Utc};
use std::collections::HashMap;

pub(super) fn calendar_id(locator: &str) -> &str {
    locator.strip_prefix("default:").unwrap_or(locator)
}

impl Session {
    pub(super) async fn graph_discover(
        &self,
        http: &reqwest::Client,
    ) -> Result<Vec<RemoteCalendar>, StoreError> {
        let mut url = self.url(&["me", "calendars"])?;
        let mut calendars = Vec::new();
        loop {
            let page: Value = json_response(self.get(http, url).await?).await?;
            for item in items(&page, "value")? {
                let id = required(item, "id")?;
                calendars.push(RemoteCalendar {
                    locator: if item["isDefaultCalendar"] == true {
                        format!("default:{id}")
                    } else {
                        id.to_owned()
                    },
                    label: item["name"].as_str().unwrap_or("Microsoft").into(),
                    color: optional(item, "hexColor"),
                    writable: item["canEdit"] == true,
                });
            }
            let Some(next) = page["@odata.nextLink"].as_str() else {
                return Ok(calendars);
            };
            url = self.next_link(next)?;
        }
    }

    pub(super) async fn graph_pull(
        &self,
        http: &reqwest::Client,
        locator: &str,
        cursor: Option<&str>,
        range: Option<&Range>,
    ) -> Result<Subscription, StoreError> {
        let mut next_cursor = None;
        if locator.starts_with("default:") {
            let month = Utc::now()
                .date_naive()
                .with_day(1)
                .expect("valid first day");
            let fallback = Range {
                start: format!("{month}T00:00:00Z"),
                end: format!("{}T00:00:00Z", month + chrono::Days::new(62)),
            };
            let range = range.unwrap_or(&fallback);
            let saved = cursor
                .and_then(|value| serde_json::from_str::<(String, String, String)>(value).ok())
                .filter(|(start, end, _)| start == &range.start && end == &range.end);
            let encode_cursor = |link| serde_json::to_string(&(&range.start, &range.end, link));
            if let Some((_, _, link)) = saved
                && let Some((events, link)) = self.graph_delta(http, self.next_link(&link)?).await?
            {
                next_cursor = Some(encode_cursor(link)?);
                // calendarView expands series. Reconcile masters and ambiguous
                // removals via /events, which also retains events outside this window.
                if events.iter().all(|item| {
                    item["type"] == "singleInstance"
                        && item["@removed"].is_null()
                        && item["isCancelled"] != true
                }) {
                    let changes = events
                        .iter()
                        .map(|item| self.graph_change(item))
                        .collect::<Result<Vec<_>, _>>()?;
                    return Ok(Subscription {
                        changes,
                        cursor: next_cursor,
                        full: false,
                    });
                }
            }
            if next_cursor.is_none() {
                let mut url = self.url(&["me", "calendarView", "delta"])?;
                url.query_pairs_mut()
                    .append_pair("startDateTime", &range.start)
                    .append_pair("endDateTime", &range.end);
                // A mailbox can reject delta while its regular calendar still works.
                if let Some((_, link)) = self.graph_delta(http, url).await? {
                    next_cursor = Some(encode_cursor(link)?);
                }
            }
        }
        // v1.0 only offers calendarView delta for the primary calendar. Its delta
        // represents expanded instances within a window; fetch masters to also
        // cover recurring definitions and dates outside that window.
        let mut url = self.event_url(locator, None)?;
        let mut changes = Vec::new();
        loop {
            let page: Value = json_response(self.get(http, url).await?).await?;
            for item in items(&page, "value")? {
                if item["isCancelled"] == true {
                    continue;
                }
                changes.push(self.graph_change(item)?);
            }
            let Some(next) = page["@odata.nextLink"].as_str() else {
                return Ok(Subscription {
                    changes,
                    // Empty where there is no delta: the calendar was read, so writes can
                    // rely on the stored versions.
                    cursor: Some(next_cursor.unwrap_or_default()),
                    full: true,
                });
            };
            url = self.next_link(next)?;
        }
    }

    fn graph_change(&self, item: &Value) -> Result<RemoteChange, StoreError> {
        Ok(RemoteChange {
            remote_id: required(item, "id")?.into(),
            snapshot: Some(decode(item)?),
            version: self.version(item),
        })
    }

    async fn graph_delta(
        &self,
        http: &reqwest::Client,
        mut url: Url,
    ) -> Result<Option<(Vec<Value>, String)>, StoreError> {
        let mut events = Vec::new();
        loop {
            let response = self.get(http, url).await?;
            if matches!(
                response.status(),
                StatusCode::GONE
                    | StatusCode::BAD_REQUEST
                    | StatusCode::NOT_FOUND
                    | StatusCode::METHOD_NOT_ALLOWED
            ) {
                return Ok(None);
            }
            let mut page: Value = json_response(response).await?;
            events.append(
                page["value"]
                    .as_array_mut()
                    .ok_or(StoreError::InvalidSource)?,
            );
            if let Some(next) = page["@odata.nextLink"].as_str() {
                url = self.next_link(next)?;
            } else {
                let link = required(&page, "@odata.deltaLink")?;
                self.next_link(link)?;
                return Ok(Some((events, link.into())));
            }
        }
    }
}

fn graph_time(text: &str, zone: &str) -> Result<chrono::DateTime<Utc>, StoreError> {
    if let Ok(value) = chrono::DateTime::parse_from_rfc3339(text) {
        return Ok(value.with_timezone(&Utc));
    }
    let value = NaiveDateTime::parse_from_str(text, "%Y-%m-%dT%H:%M:%S%.f")
        .map_err(|_| StoreError::InvalidSource)?;
    let zone = vietcal_core::time::zone(zone)?;
    zone.from_local_datetime(&value)
        .earliest()
        .map(|value| value.with_timezone(&Utc))
        .ok_or(StoreError::InvalidSource)
}

pub(in crate::providers) fn decode(item: &Value) -> Result<Snapshot, StoreError> {
    let start = &item["start"];
    let end = &item["end"];
    let response_zone = timezone(start["timeZone"].as_str());
    let original_zone = timezone(
        item["originalStartTimeZone"]
            .as_str()
            .or(Some(&response_zone)),
    );
    let when = if item["isAllDay"] == true {
        let date = |part: &Value| -> Result<String, StoreError> {
            let value = required(part, "dateTime")?;
            let zone = timezone(part["timeZone"].as_str());
            let original = vietcal_core::time::zone(&original_zone)?;
            let value = graph_time(value, &zone)?.with_timezone(&original);
            Ok(value.date_naive().to_string())
        };
        When::AllDay(AllDay {
            start_date: date(start)?,
            end_date: date(end)?,
            timezone: original_zone,
        })
    } else {
        let time = |part: &Value| -> Result<String, StoreError> {
            Ok(graph_time(
                required(part, "dateTime")?,
                &timezone(part["timeZone"].as_str()),
            )?
            .to_rfc3339())
        };
        When::Timed(Timed {
            start: time(start)?,
            end: time(end)?,
            timezone: original_zone,
        })
    };
    let mut body = event_input(
        item["subject"].as_str().unwrap_or("(Không có tiêu đề)"),
        when,
    );
    body.description = optional(&item["body"], "content");
    body.location = optional(&item["location"], "displayName");
    body.busy = item["showAs"] != "free";
    if item["isReminderOn"] == true
        && let Some(minutes) = item["reminderMinutesBeforeStart"].as_i64()
    {
        body.reminders.push(Reminder {
            channel: ReminderChannel::InApp,
            minutes_before: minutes,
        });
    }
    if item["recurrence"].is_object() {
        body.repeat = Some(Repeat::SolarRule(SolarRule {
            rrule: decode_recurrence(&item["recurrence"])?,
        }));
    }
    let mut snapshot = Snapshot::new(body);
    meeting::read(Provider::Microsoft, item, &mut snapshot);
    Ok(snapshot)
}

const DAYS: [(&str, &str); 7] = [
    ("MO", "monday"),
    ("TU", "tuesday"),
    ("WE", "wednesday"),
    ("TH", "thursday"),
    ("FR", "friday"),
    ("SA", "saturday"),
    ("SU", "sunday"),
];
const INDEX: [(&str, &str); 5] = [
    ("1", "first"),
    ("2", "second"),
    ("3", "third"),
    ("4", "fourth"),
    ("-1", "last"),
];

fn decode_recurrence(recurrence: &Value) -> Result<String, StoreError> {
    let pattern = &recurrence["pattern"];
    let range = &recurrence["range"];
    let kind = required(pattern, "type")?;
    let frequency = match kind {
        "daily" => "DAILY",
        "weekly" => "WEEKLY",
        "absoluteMonthly" | "relativeMonthly" => "MONTHLY",
        "absoluteYearly" | "relativeYearly" => "YEARLY",
        _ => return Err(StoreError::InvalidSource),
    };
    let mut parts = vec![
        format!("FREQ={frequency}"),
        format!("INTERVAL={}", pattern["interval"].as_i64().unwrap_or(1)),
    ];
    if matches!(kind, "weekly" | "relativeMonthly" | "relativeYearly") {
        let days = items(pattern, "daysOfWeek")?
            .iter()
            .map(|day| {
                DAYS.iter()
                    .find(|(_, name)| day == *name)
                    .map(|(short, _)| *short)
                    .ok_or(StoreError::InvalidSource)
            })
            .collect::<Result<Vec<_>, _>>()?;
        parts.push(format!("BYDAY={}", days.join(",")));
    }
    if matches!(kind, "relativeMonthly" | "relativeYearly") {
        let (number, _) = INDEX
            .iter()
            .find(|(_, name)| pattern["index"] == *name)
            .ok_or(StoreError::InvalidSource)?;
        parts.push(format!("BYSETPOS={number}"));
    }
    if matches!(kind, "absoluteMonthly" | "absoluteYearly") {
        parts.push(format!(
            "BYMONTHDAY={}",
            pattern["dayOfMonth"]
                .as_i64()
                .ok_or(StoreError::InvalidSource)?
        ));
    }
    if frequency == "YEARLY" {
        parts.push(format!(
            "BYMONTH={}",
            pattern["month"].as_i64().ok_or(StoreError::InvalidSource)?
        ));
    }
    if kind == "weekly"
        && let Some((day, _)) = DAYS
            .iter()
            .find(|(_, name)| pattern["firstDayOfWeek"] == *name)
    {
        parts.push(format!("WKST={day}"));
    }
    match required(range, "type")? {
        "numbered" => parts.push(format!(
            "COUNT={}",
            range["numberOfOccurrences"]
                .as_i64()
                .ok_or(StoreError::InvalidSource)?
        )),
        "endDate" => parts.push(format!(
            "UNTIL={}",
            required(range, "endDate")?.replace('-', "")
        )),
        "noEnd" => {}
        _ => return Err(StoreError::InvalidSource),
    }
    Ok(parts.join(";"))
}

fn encode_recurrence(snapshot: &Snapshot, date: &str) -> Result<Value, StoreError> {
    if snapshot.body.repeat.is_none() {
        return Ok(Value::Null);
    }
    if matches!(snapshot.body.repeat, Some(Repeat::LunarRule(_))) || !snapshot.exceptions.is_empty()
    {
        return Err(StoreError::InvalidSource);
    }
    let ics = snapshot.to_ics("local")?.replace("\r\n ", "");
    let rule = ics
        .lines()
        .find_map(|line| line.strip_prefix("RRULE:"))
        .ok_or(StoreError::InvalidSource)?;
    let mut fields: HashMap<_, _> = rule
        .split(';')
        .filter_map(|part| part.split_once('='))
        .collect();
    let frequency = fields.remove("FREQ").ok_or(StoreError::InvalidSource)?;
    let start = vietcal_core::time::date(date)?;
    let mut pattern = json!({"interval": fields.remove("INTERVAL").unwrap_or("1").parse::<u32>().map_err(|_| StoreError::InvalidSource)?});
    let by_day = fields.remove("BYDAY");
    let by_position = fields.remove("BYSETPOS");
    let weekday = DAYS[start.weekday().num_days_from_monday() as usize].0;
    let kind = match (frequency, by_day.is_some()) {
        ("DAILY", false) => "daily",
        ("WEEKLY", _) => "weekly",
        ("MONTHLY", false) => "absoluteMonthly",
        ("YEARLY", false) => "absoluteYearly",
        ("MONTHLY", true) => "relativeMonthly",
        ("YEARLY", true) => "relativeYearly",
        _ => return Err(StoreError::InvalidSource),
    };
    pattern["type"] = json!(kind);
    if let Some(days) = by_day.or((kind == "weekly").then_some(weekday)) {
        let days = days
            .split(',')
            .map(|day| {
                DAYS.iter()
                    .find(|(short, _)| day == *short)
                    .map(|(_, name)| *name)
                    .ok_or(StoreError::InvalidSource)
            })
            .collect::<Result<Vec<_>, _>>()?;
        pattern["daysOfWeek"] = json!(days);
    }
    if kind == "weekly" {
        let start = fields.remove("WKST").unwrap_or("MO");
        pattern["firstDayOfWeek"] = json!(
            DAYS.iter()
                .find(|(short, _)| start == *short)
                .ok_or(StoreError::InvalidSource)?
                .1
        );
    }
    if kind.starts_with("relative") {
        let index = by_position.ok_or(StoreError::InvalidSource)?;
        pattern["index"] = json!(
            INDEX
                .iter()
                .find(|(number, _)| index == *number)
                .ok_or(StoreError::InvalidSource)?
                .1
        );
    } else if by_position.is_some() {
        return Err(StoreError::InvalidSource);
    }
    if kind.starts_with("absolute") {
        let day = fields
            .remove("BYMONTHDAY")
            .map(str::parse)
            .transpose()
            .map_err(|_| StoreError::InvalidSource)?
            .unwrap_or(start.day());
        pattern["dayOfMonth"] = json!(day);
    }
    if frequency == "YEARLY" {
        let month = fields
            .remove("BYMONTH")
            .map(str::parse)
            .transpose()
            .map_err(|_| StoreError::InvalidSource)?
            .unwrap_or(start.month());
        pattern["month"] = json!(month);
    }
    let range = if let Some(count) = fields.remove("COUNT") {
        json!({"type":"numbered","startDate":date,"numberOfOccurrences":count.parse::<u32>().map_err(|_| StoreError::InvalidSource)?})
    } else if let Some(until) = fields.remove("UNTIL") {
        let end =
            NaiveDate::parse_from_str(until.get(..8).ok_or(StoreError::InvalidSource)?, "%Y%m%d")
                .map_err(|_| StoreError::InvalidSource)?;
        json!({"type":"endDate","startDate":date,"endDate":end.to_string()})
    } else {
        json!({"type":"noEnd","startDate":date})
    };
    if !fields.is_empty() {
        return Err(StoreError::InvalidSource);
    }
    Ok(json!({"pattern":pattern,"range":range}))
}

pub(in crate::providers) fn encode(
    snapshot: &Snapshot,
    create: Option<&str>,
) -> Result<Value, StoreError> {
    let body = &snapshot.body;
    let mut reminders = body
        .reminders
        .iter()
        .filter(|r| r.channel == ReminderChannel::InApp);
    let reminder = reminders.next();
    if !snapshot.exceptions.is_empty() || reminders.next().is_some() {
        return Err(StoreError::InvalidSource);
    }
    let (start, end, all_day) = match &body.when {
        When::Timed(time) => {
            let zone = vietcal_core::time::zone(&time.timezone)?;
            let part = |instant: &str| -> Result<Value, StoreError> {
                let local = graph_time(instant, "UTC")?
                    .with_timezone(&zone)
                    .format("%Y-%m-%dT%H:%M:%S")
                    .to_string();
                Ok(json!({"dateTime":local,"timeZone":time.timezone}))
            };
            (part(&time.start)?, part(&time.end)?, false)
        }
        When::AllDay(time) => (
            json!({"dateTime":format!("{}T00:00:00",time.start_date),"timeZone":time.timezone}),
            json!({"dateTime":format!("{}T00:00:00",time.end_date),"timeZone":time.timezone}),
            true,
        ),
    };
    let date = required(&start, "dateTime")?
        .get(..10)
        .ok_or(StoreError::InvalidSource)?;
    let repeat = encode_recurrence(snapshot, date)?;
    let mut payload = json!({
        "subject":body.title, "body":{"contentType":"text","content":body.description.as_deref().unwrap_or_default()},
        "location":{"displayName":body.location.as_deref().unwrap_or_default()},
        "start":start,"end":end,"isAllDay":all_day,"showAs":if body.busy {"busy"} else {"free"},
        "recurrence":repeat,"isReminderOn":reminder.is_some(),
    });
    if let Some(reminder) = reminder {
        payload["reminderMinutesBeforeStart"] = json!(reminder.minutes_before);
    }
    if let Some(operation) = create {
        payload["transactionId"] = json!(operation);
    }
    Ok(payload)
}

use super::*;
use crate::tests::{Profile, event, range};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::TcpListener,
    task::JoinHandle,
};

pub(crate) async fn mock(replies: Vec<(&'static str, String)>) -> (Url, JoinHandle<Vec<String>>) {
    let listener = TcpListener::bind(("127.0.0.1", 0)).await.unwrap();
    let url = Url::parse(&format!("http://{}/", listener.local_addr().unwrap())).unwrap();
    let url_for_task = url.clone();
    let task = tokio::spawn(async move {
        tokio::time::timeout(Duration::from_secs(8), async {
            let mut recorded = vec![];
            for (status, body) in replies {
                let body = body.replace("{mock_base}", url_for_task.as_str());
                let (mut stream, _) = listener.accept().await.unwrap();
                let mut buf = vec![];
                let mut chunk = [0; 4096];
                loop {
                    let len = stream.read(&mut chunk).await.unwrap();
                    assert_ne!(len, 0);
                    buf.extend_from_slice(&chunk[..len]);
                    if let Some(end) = buf.windows(4).position(|bytes| bytes == b"\r\n\r\n") {
                        let headers = std::str::from_utf8(&buf[..end]).unwrap();
                        let len = headers.lines().find_map(|line| {
                            let (name, value) = line.split_once(':')?;
                            name.eq_ignore_ascii_case("content-length").then(|| value.trim().parse::<usize>().unwrap())
                        }).unwrap_or(0);
                        if buf.len() >= end + 4 + len { break }
                    }
                }
                recorded.push(String::from_utf8(buf).unwrap());
                let response = format!("HTTP/1.1 {status}\r\nContent-Type: application/json\r\nConnection: close\r\nContent-Length: {}\r\n\r\n{body}",body.len());
                stream.write_all(response.as_bytes()).await.unwrap();
            }
            recorded
        }).await.expect("HTTP mock timed out")
    });
    (url, task)
}

fn google_item(tag: &str, title: &str) -> Value {
    json!({
        "id":"existing","etag":tag,"summary":title,
        "start":{"dateTime":"2026-12-13T02:00:00Z","timeZone":"Asia/Ho_Chi_Minh"},
        "end":{"dateTime":"2026-12-13T03:00:00Z","timeZone":"Asia/Ho_Chi_Minh"}
    })
}

async fn linked(store: &Store) -> (AccountId, CalendarId, String) {
    let account = AccountId(Uuid::new_v4());
    let mut snapshot = Subscription {
        full: true,
        cursor: None,
        changes: vec![RemoteChange {
            remote_id: "existing".into(),
            version: Some("\"old\"".into()),
            snapshot: Some(Snapshot::new(event("Original"))),
        }],
    };
    {
        let db = store.db().unwrap();
        db.execute(
            "INSERT INTO account(id,provider,label,identity) VALUES (?1,'google','Test','test')",
            [account.to_string()],
        )
        .unwrap();
        sync::install_calendars(
            &db,
            account,
            vec![RemoteCalendar {
                locator: "test@example.com".into(),
                label: "Work".into(),
                writable: true,
                color: None,
            }],
        )
        .unwrap();
    }
    let calendar = store.calendars(account).await.unwrap()[0].id;
    sync::apply_pull(&store.db().unwrap(), calendar, &mut snapshot).unwrap();
    let id = store.occurrences(calendar, range()).await.unwrap()[0]
        .0
        .event_id
        .clone();
    (account, calendar, id)
}

async fn edit_and_delete_pulled_event(
    provider: Provider,
    discovery: Value,
    pull: Value,
    updated: Value,
    event_path: &str,
    title_field: &str,
    if_match: [&str; 2],
) {
    let profile = Profile::new();
    let store = Store::open(profile.0.clone()).await.unwrap();
    let account = AccountId(Uuid::new_v4());
    let (base, requests) = mock(vec![
        ("200 OK", discovery.to_string()),
        ("200 OK", pull.to_string()),
        ("200 OK", updated.to_string()),
        ("204 No Content", String::new()),
    ])
    .await;
    let session = Session {
        base,
        token: "fake".into(),
        provider,
    };
    let calendars = session.discover(&store.0.http).await.unwrap();
    assert!(calendars[0].writable);
    let locator = calendars[0].locator.clone();
    {
        let db = store.db().unwrap();
        db.execute(
            "INSERT INTO account(id,provider,label,identity) VALUES (?1,?2,'Test','test')",
            params![account.to_string(), provider.key()],
        )
        .unwrap();
        sync::install_calendars(&db, account, calendars).unwrap();
    }
    let calendar = store
        .calendars(account)
        .await
        .unwrap()
        .into_iter()
        .find(|calendar| calendar.writable)
        .unwrap()
        .id;
    let adapter = Adapter::Cloud(session);
    let mut pulled = adapter
        .pull(&store.0.http, &locator, None, None)
        .await
        .unwrap();
    sync::apply_pull(&store.db().unwrap(), calendar, &mut pulled).unwrap();
    let id = &store.occurrences(calendar, range()).await.unwrap()[0]
        .0
        .event_id;

    // The desktop uses the live revision, including events with no edit history.
    assert!(store.history(calendar, id).await.unwrap().is_empty());
    let (current, revision, _) = store.event(calendar, id).await.unwrap();
    assert_eq!(current.title, "Original");
    store
        .mutate(
            calendar,
            crate::EventMutation::Update {
                event_id: id.clone(),
                expected_revision: revision.number,
                input: event("Edited"),
                scope: Scope::All,
                instance_key: None,
            },
        )
        .await
        .unwrap();
    assert_eq!(
        store.event(calendar, id).await.unwrap().2,
        EventSync::Pending
    );
    store.push_outbox(account, &adapter).await.unwrap();
    let (current, revision, state) = store.event(calendar, id).await.unwrap();
    assert_eq!(current.title, "Edited");
    assert_eq!(state, EventSync::Synced);

    store
        .mutate(
            calendar,
            crate::EventMutation::Delete {
                event_id: id.clone(),
                expected_revision: revision.number,
                scope: Scope::All,
                instance_key: None,
            },
        )
        .await
        .unwrap();
    assert!(
        store
            .occurrences(calendar, range())
            .await
            .unwrap()
            .is_empty()
    );
    assert_eq!(store.accounts().await.unwrap()[1].unsynced, 1);
    store.push_outbox(account, &adapter).await.unwrap();
    assert!(store.event(calendar, id).await.is_err());
    assert_eq!(store.accounts().await.unwrap()[1].unsynced, 0);

    let requests = requests.await.unwrap();
    assert!(requests[2].starts_with(&format!("PATCH {event_path} ")));
    assert!(requests[2].contains(&format!("if-match: {}", if_match[0])));
    assert!(requests[2].contains(&format!(r#""{title_field}":"Edited""#)));
    assert!(requests[3].starts_with(&format!("DELETE {event_path} ")));
    assert!(requests[3].contains(&format!("if-match: {}", if_match[1])));
}

#[tokio::test]
async fn google_edits_and_deletes_pulled_event_with_etags() {
    edit_and_delete_pulled_event(
        Provider::Google,
        json!({"items":[{"id":"work","accessRole":"writer"}]}),
        json!({"items":[google_item(r#""old""#, "Original")],"nextSyncToken":"next"}),
        google_item(r#""updated""#, "Edited"),
        "/calendars/work/events/existing",
        "summary",
        [r#""old""#, r#""updated""#],
    )
    .await;
}

#[tokio::test]
async fn microsoft_edits_and_deletes_pulled_event_with_etags() {
    let original = json!({
        "id":"existing", "@odata.etag":r#"W/"old""#, "subject":"Original",
        "start":{"dateTime":"2026-12-13T02:00:00","timeZone":"UTC"},
        "end":{"dateTime":"2026-12-13T03:00:00","timeZone":"UTC"}
    });
    edit_and_delete_pulled_event(
        Provider::Microsoft,
        json!({"value":[{"id":"work","canEdit":true},{"id":"shared","canEdit":false}]}),
        json!({"value":[original]}),
        json!({"id":"existing","changeKey":"updated","subject":"Edited"}),
        "/me/calendars/work/events/existing",
        "subject",
        [r#"W/"old""#, r#"W/"updated""#],
    )
    .await;
}

#[tokio::test]
async fn google_insufficient_scope_keeps_edit_pending_for_reauth() {
    let profile = Profile::new();
    let store = Store::open(profile.0.clone()).await.unwrap();
    let (account, calendar, id) = linked(&store).await;
    store
        .update_event(calendar, &id, event("Pending edit"), Scope::All, None)
        .await
        .unwrap();
    let (base, requests) = mock(vec![
        (
            "403 Forbidden",
            json!({"error":{"errors":[{"reason":"insufficientPermissions"}]}}).to_string(),
        ),
        (
            "200 OK",
            google_item(r#""updated""#, "Pending edit").to_string(),
        ),
    ])
    .await;
    let adapter = Adapter::Cloud(Session {
        base,
        token: "fake".into(),
        provider: Provider::Google,
    });
    assert_eq!(
        store.push_outbox(account, &adapter).await,
        Err(StoreError::ReauthRequired)
    );
    let (current, _, state) = store.event(calendar, &id).await.unwrap();
    assert_eq!(current.title, "Pending edit");
    assert_eq!(state, EventSync::Pending);
    store.push_outbox(account, &adapter).await.unwrap();
    assert_eq!(
        store.event(calendar, &id).await.unwrap().2,
        EventSync::Synced
    );
    assert_eq!(requests.await.unwrap().len(), 2);
}

#[tokio::test]
async fn conflict_failure_survives_reopen_and_pull_then_retries() {
    let profile = Profile::new();
    let store = Store::open(profile.0.clone()).await.unwrap();
    let (account, calendar, id) = linked(&store).await;
    store
        .update_event(calendar, &id, event("My edit"), Scope::All, None)
        .await
        .unwrap();
    assert_eq!(
        store.event(calendar, &id).await.unwrap().2,
        EventSync::Pending
    );
    assert_eq!(
        store.remove_account(account, false).await,
        Err(StoreError::PendingChanges)
    );
    drop(store);
    let store = Store::open(profile.0.clone()).await.unwrap();

    let (base, requests) = mock(vec![
        ("412 Precondition Failed", String::new()),
        (
            "200 OK",
            google_item("\"fresh\"", "Provider edit").to_string(),
        ),
        ("412 Precondition Failed", String::new()),
        (
            "200 OK",
            json!({"items":[],"nextSyncToken":"next"}).to_string(),
        ),
    ])
    .await;
    let session = Session {
        base,
        token: "fake".into(),
        provider: Provider::Google,
    };
    let adapter = Adapter::Cloud(session);
    assert_eq!(
        store.push_outbox(account, &adapter).await,
        Err(StoreError::StaleRevision)
    );
    let mut snapshot = adapter
        .pull(&store.0.http, "test@example.com", None, None)
        .await
        .unwrap();
    sync::apply_pull(&store.db().unwrap(), calendar, &mut snapshot).unwrap();
    let result = store.event(calendar, &id).await.unwrap();
    assert_eq!(result.0.title, "My edit");
    assert_eq!(result.2, EventSync::Failed);
    assert_eq!(store.accounts().await.unwrap()[1].unsynced, 1);
    let requests = requests.await.unwrap();
    assert!(requests[0].contains("if-match: \"old\""));
    assert!(requests[1].starts_with("GET "));
    assert!(requests[2].contains("if-match: \"fresh\""));
    assert!(requests[2].contains("My edit"));

    let (base, requests) = mock(vec![
        ("412 Precondition Failed", String::new()),
        ("404 Not Found", String::new()),
        (
            "201 Created",
            google_item("\"sent\"", "My edit").to_string(),
        ),
    ])
    .await;
    let session = Session {
        base,
        token: "fake".into(),
        provider: Provider::Google,
    };
    store.reset_failed(account).unwrap();
    store
        .push_outbox(account, &Adapter::Cloud(session))
        .await
        .unwrap();
    assert_eq!(
        store.event(calendar, &id).await.unwrap().2,
        EventSync::Synced
    );
    let requests = requests.await.unwrap();
    assert!(requests[2].starts_with("POST "));
    assert!(requests[2].contains("\"id\":\"vc"));
    assert!(requests[2].contains("My edit"));
}

#[tokio::test]
async fn google_discovery_and_expired_sync_token() {
    let (base, requests) = mock(vec![
        ("200 OK", json!({"items":[{"id":"owner","summary":"Owned","accessRole":"owner"}],"nextPageToken":"page2"}).to_string()),
        ("200 OK", json!({"items":[{"id":"holiday","summary":"Holidays","accessRole":"reader"}]}).to_string()),
        ("410 Gone", String::new()),
        ("200 OK", json!({"items":[google_item("\"one\"", "A")],"nextSyncToken":"now"}).to_string()),
    ]).await;
    let session = Session {
        base,
        token: "fake".into(),
        provider: Provider::Google,
    };
    let http = reqwest::Client::new();
    let calendars = session.discover(&http).await.unwrap();
    assert!(calendars[0].writable);
    assert!(!calendars[1].writable);
    let pulled = session
        .pull(&http, "owner", Some("expired"), None)
        .await
        .unwrap();
    assert!(pulled.full);
    assert_eq!(pulled.cursor.as_deref(), Some("now"));
    assert_eq!(pulled.changes.len(), 1);
    let requests = requests.await.unwrap();
    assert!(requests[1].contains("pageToken=page2"));
    assert!(requests[2].contains("syncToken=expired"));
    assert!(!requests[3].contains("syncToken="));
}

#[tokio::test]
async fn graph_transaction_id_on_create() {
    let (base, requests) = mock(vec![
        ("200 OK", json!({"value":[{"id":"primary","name":"Calendar","canEdit":true,"isDefaultCalendar":true}]}).to_string()),
        ("201 Created", json!({"id":"created","changeKey":"version"}).to_string()),
    ]).await;
    let operation = Uuid::new_v4().to_string();
    let http = reqwest::Client::new();
    let session = Session {
        base,
        token: "fake".into(),
        provider: Provider::Microsoft,
    };
    let calendars = session.discover(&http).await.unwrap();
    assert_eq!(calendars[0].locator, "default:primary");
    let reply = session
        .write(
            &http,
            &Edit {
                operation: operation.clone(),
                event_id: "local".into(),
                locator: calendars[0].locator.clone(),
                version: None,
                remote_id: None,
                previous: None,
                snapshot: Some(Snapshot::new(event("Graph event"))),
            },
        )
        .await
        .unwrap();
    assert!(
        matches!(reply,WriteResult::Applied(Some(ref value)) if value.version.as_deref() == Some("W/\"version\""))
    );
    let requests = requests.await.unwrap();
    assert!(requests[1].starts_with("POST /me/calendars/primary/events "));
    assert!(requests[1].contains(&format!("\"transactionId\":\"{operation}\"")));
}

#[tokio::test]
async fn graph_primary_calendar_loads_events_when_bootstrap_delta_is_rejected() {
    let item = graph_item();
    let (base, requests) = mock(vec![
        ("200 OK", json!({"value":[{"id":"primary","name":"Calendar","canEdit":true,"isDefaultCalendar":true}]}).to_string()),
        ("400 Bad Request", json!({"error":{"code":"ErrorInvalidRequest"}}).to_string()),
        ("200 OK", json!({"value":[item]}).to_string()),
    ]).await;
    let session = Session {
        base,
        token: "fake".into(),
        provider: Provider::Microsoft,
    };
    let http = reqwest::Client::new();
    let calendars = session.discover(&http).await.unwrap();
    let pulled = session
        .pull(&http, &calendars[0].locator, None, Some(&range()))
        .await
        .unwrap();
    assert!(pulled.full);
    assert!(pulled.cursor.is_none());
    assert_eq!(pulled.changes[0].remote_id, "existing");
    let requests = requests.await.unwrap();
    assert!(requests[0].starts_with("GET /me/calendars "));
    assert!(requests[1].starts_with("GET /me/calendarView/delta?"));
    assert!(requests[1].contains("startDateTime=") && requests[1].contains("endDateTime="));
    assert!(requests[1].contains(r#"outlook.timezone="UTC""#));
    assert!(requests[2].starts_with("GET /me/calendars/primary/events "));
}

fn graph_item() -> Value {
    json!({
        "id":"existing", "type":"singleInstance", "changeKey":"current", "subject":"Outlook event",
        "start":{"dateTime":"2026-12-13T02:00:00","timeZone":"UTC"},
        "end":{"dateTime":"2026-12-13T03:00:00","timeZone":"UTC"}
    })
}

#[tokio::test]
async fn graph_delta_pages_apply_changes_and_recover_from_expiry() {
    let (base, requests) = mock(vec![
        ("200 OK", json!({"value":[], "@odata.deltaLink":"{mock_base}me/calendarView/delta?$deltatoken=first"}).to_string()),
        ("200 OK", json!({"value":[]}).to_string()),
        ("200 OK", json!({"value":[], "@odata.nextLink":"{mock_base}me/calendarView/delta?$skiptoken=page"}).to_string()),
        ("200 OK", json!({"value":[graph_item()], "@odata.deltaLink":"{mock_base}me/calendarView/delta?$deltatoken=second"}).to_string()),
        ("410 Gone", "{}".into()),
        ("200 OK", json!({"value":[], "@odata.deltaLink":"{mock_base}me/calendarView/delta?$deltatoken=third"}).to_string()),
        ("200 OK", json!({"value":[graph_item()]}).to_string()),
    ]).await;
    let session = Session {
        base,
        token: "fake".into(),
        provider: Provider::Microsoft,
    };
    let http = reqwest::Client::new();
    let range = range();
    let first = session
        .pull(&http, "default:primary", None, Some(&range))
        .await
        .unwrap();
    assert!(first.full);
    let second = session
        .pull(
            &http,
            "default:primary",
            first.cursor.as_deref(),
            Some(&range),
        )
        .await
        .unwrap();
    assert!(!second.full);
    assert_eq!(second.changes[0].remote_id, "existing");
    let third = session
        .pull(
            &http,
            "default:primary",
            second.cursor.as_deref(),
            Some(&range),
        )
        .await
        .unwrap();
    assert!(third.full);
    assert_eq!(third.changes[0].remote_id, "existing");
    assert!(third.cursor.unwrap().contains("$deltatoken=third"));
    let requests = requests.await.unwrap();
    assert!(requests[2].contains("$deltatoken=first"));
    assert!(requests[3].contains("$skiptoken=page"));
    assert!(requests[4].contains("$deltatoken=second"));
    assert!(requests[5].contains("startDateTime="));
}

#[tokio::test]
async fn ics_feed_http_pull_is_read_only() {
    let (base, requests) = mock(vec![("200 OK",
        "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VEVENT\r\nUID:feed\r\nSUMMARY:Subscribed event\r\nDTSTART;VALUE=DATE:20261214\r\nDTEND;VALUE=DATE:20261215\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n".into(),
    )]).await;
    let feed = Adapter::Feed(base);
    let http = reqwest::Client::new();
    let response = feed.pull(&http, "feed", None, None).await.unwrap();
    assert_eq!(
        response.changes[0].snapshot.as_ref().unwrap().body.title,
        "Subscribed event"
    );
    let result = feed
        .write(
            &http,
            &Edit {
                operation: "operation".into(),
                event_id: "event".into(),
                locator: "feed".into(),
                remote_id: None,
                version: None,
                previous: None,
                snapshot: Some(Snapshot::new(event("Edit"))),
            },
        )
        .await;
    assert!(matches!(result, Err(StoreError::ReadOnly)));
    assert_eq!(requests.await.unwrap().len(), 1);
}

#[tokio::test]
async fn google_reconciles_create_using_stable_operation_id() {
    let operation = "00112233-4455-6677-8899-aabbccddeeff";
    let generated = google::operation_id(operation);
    let mut item = google_item("\"sent\"", "Added");
    item["id"] = json!(generated);
    let (base, requests) = mock(vec![
        ("409 Conflict", String::new()),
        ("200 OK", item.to_string()),
    ])
    .await;
    let session = Session {
        base,
        token: "fake".into(),
        provider: Provider::Google,
    };
    let result = session
        .write(
            &reqwest::Client::new(),
            &Edit {
                operation: operation.into(),
                event_id: "local".into(),
                locator: "work".into(),
                remote_id: None,
                version: None,
                previous: None,
                snapshot: Some(Snapshot::new(event("Added"))),
            },
        )
        .await
        .unwrap();
    assert!(matches!(result,WriteResult::Applied(Some(ref value)) if value.remote_id == generated));
    let requests = requests.await.unwrap();
    assert!(requests[0].contains(&format!("\"id\":\"{generated}\"")));
    assert!(requests[1].starts_with(&format!("GET /calendars/work/events/{generated} ")));
}

fn guest(email: &str) -> vietcal_client::Guest {
    vietcal_client::Guest {
        email: email.into(),
        name: None,
    }
}

fn provider_attendee(provider: Provider, email: &str) -> Value {
    match provider {
        Provider::Google => json!({
            "email":email,"displayName":"Guest","optional":true,"responseStatus":"accepted"
        }),
        _ => json!({
            "emailAddress":{"address":email,"name":"Guest"},"type":"optional",
            "status":{"response":"accepted"}
        }),
    }
}

fn meeting_item(provider: Provider, version: &str, title: &str, guests: &[&str]) -> Value {
    let mut item = if provider == Provider::Google {
        let mut event = google_item(&format!("\"{version}\""), title);
        event["reminders"] =
            json!({"useDefault":false,"overrides":[{"method":"email","minutes":30}]});
        event
    } else {
        let mut event = graph_item();
        event["subject"] = json!(title);
        event["changeKey"] = json!(version);
        event["isOrganizer"] = json!(true);
        event
    };
    item["attendees"] = json!(
        guests
            .iter()
            .map(|email| provider_attendee(provider, email))
            .collect::<Vec<_>>()
    );
    item
}

fn event_page(provider: Provider, item: Value) -> Value {
    if provider == Provider::Google {
        json!({"items":[item],"nextSyncToken":"cursor"})
    } else {
        json!({"value":[item]})
    }
}

fn request_body(request: &str) -> Value {
    serde_json::from_str(request.split_once("\r\n\r\n").unwrap().1).unwrap()
}

async fn select_provider(store: &Store, account: AccountId, provider: Provider) {
    store
        .db()
        .unwrap()
        .execute(
            "UPDATE account SET provider=?1 WHERE id=?2",
            params![provider.key(), account.to_string()],
        )
        .unwrap();
}

#[tokio::test]
async fn existing_provider_meetings_keep_guests_and_answers_on_edit_and_retry() {
    use vietcal_client::Answer;
    for provider in [Provider::Google, Provider::Microsoft] {
        let profile = Profile::new();
        let store = Store::open(profile.0.clone()).await.unwrap();
        let (account, calendar, id) = linked(&store).await;
        select_provider(&store, account, provider).await;
        let existing = ["kept@example.test", "removed@example.test"];
        let after = ["kept@example.test", "added@example.test"];
        let initial = meeting_item(provider, "old", "Original", &existing);
        let edited = meeting_item(provider, "edited", "Edited", &existing);
        let replaced = meeting_item(provider, "guest-change", "Edited", &after);
        let (base, requests) = mock(vec![
            ("200 OK", event_page(provider, initial.clone()).to_string()),
            ("200 OK", initial.to_string()),
            ("200 OK", edited.to_string()),
            ("200 OK", edited.to_string()),
            ("500 Internal Server Error", String::new()),
            ("200 OK", replaced.to_string()),
            ("200 OK", replaced.to_string()),
            ("204 No Content", String::new()),
        ])
        .await;
        let adapter = Adapter::Cloud(Session {
            base,
            token: "fake".into(),
            provider,
        });
        let mut pulled = adapter
            .pull(&store.0.http, "test@example.com", None, None)
            .await
            .unwrap();
        sync::apply_pull(&store.db().unwrap(), calendar, &mut pulled).unwrap();
        let details = store.meeting_details(calendar, &id, None).unwrap().unwrap();
        assert_eq!(details.attendees[0].answer, Answer::Yes);

        let original = store.event(calendar, &id).await.unwrap().0;
        let mut input: EventInput =
            serde_json::from_value(serde_json::to_value(original).unwrap()).unwrap();
        if provider == Provider::Google {
            assert_eq!(
                input.reminders,
                vec![Reminder {
                    channel: ReminderChannel::Email,
                    minutes_before: 30
                }]
            );
        }
        input.title = "Edited".into();
        store
            .update_event(calendar, &id, input.clone(), Scope::All, None)
            .await
            .unwrap();
        store.push_outbox(account, &adapter).await.unwrap();

        input.guests.remove(1);
        input.guests.push(guest(after[1]));
        store
            .update_event(calendar, &id, input, Scope::All, None)
            .await
            .unwrap();
        assert_eq!(
            store.push_outbox(account, &adapter).await,
            Err(StoreError::Offline)
        );
        assert_eq!(
            store.event(calendar, &id).await.unwrap().2,
            EventSync::Pending
        );
        store.push_outbox(account, &adapter).await.unwrap();
        store
            .delete_event(calendar, &id, Scope::All, None)
            .await
            .unwrap();
        store.push_outbox(account, &adapter).await.unwrap();

        let requests = requests.await.unwrap();
        assert_eq!(
            request_body(&requests[2]),
            if provider == Provider::Google {
                json!({"summary":"Edited"})
            } else {
                json!({"subject":"Edited"})
            }
        );
        assert!(!requests[2].contains("sendUpdates"));
        let body = request_body(&requests[4]);
        let guests = body["attendees"].as_array().unwrap();
        assert_eq!(guests.len(), 2);
        assert!(!requests[4].contains("removed@example.test"));
        assert!(requests[4].contains("added@example.test"));
        assert!(requests[4].contains("optional"));
        if provider == Provider::Google {
            assert_eq!(guests[0]["responseStatus"], "accepted");
            assert!(requests[4].contains("?sendUpdates=all"));
            assert!(requests[7].contains("?sendUpdates=all"));
        }
        assert!(requests[5].starts_with("GET "));
        assert!(requests[7].starts_with("DELETE "));
    }
}

#[tokio::test]
async fn meeting_create_retries_keep_one_provider_operation_identity() {
    for provider in [Provider::Google, Provider::Microsoft] {
        let profile = Profile::new();
        let store = Store::open(profile.0.clone()).await.unwrap();
        let (account, calendar, _) = linked(&store).await;
        select_provider(&store, account, provider).await;
        let mut input = event("Meeting");
        input.guests.push(guest("guest@example.test"));
        if provider == Provider::Google {
            input.reminders.push(Reminder {
                channel: ReminderChannel::Email,
                minutes_before: 30,
            });
        }
        let id = store.create_event(calendar, input).await.unwrap().event.id;
        let operation: String = store
            .db()
            .unwrap()
            .query_row("SELECT operation FROM outbox", [], |row| row.get(0))
            .unwrap();
        let mut written = meeting_item(provider, "new", "Meeting", &["guest@example.test"]);
        written["id"] = if provider == Provider::Google {
            json!(google::operation_id(&operation))
        } else {
            json!("new-remote")
        };
        let written = written.to_string();
        let mut replies = vec![("503 Service Unavailable", String::new())];
        if provider == Provider::Google {
            replies.extend([("409 Conflict", String::new()), ("200 OK", written)]);
        } else {
            replies.push(("201 Created", written));
        }
        let (base, requests) = mock(replies).await;
        let adapter = Adapter::Cloud(Session {
            base,
            token: "fake".into(),
            provider,
        });
        assert_eq!(
            store.push_outbox(account, &adapter).await,
            Err(StoreError::Offline)
        );
        assert_eq!(
            store.event(calendar, &id).await.unwrap().2,
            EventSync::Pending
        );
        drop(store);
        let store = Store::open(profile.0.clone()).await.unwrap();
        store.push_outbox(account, &adapter).await.unwrap();
        assert_eq!(
            store.event(calendar, &id).await.unwrap().2,
            EventSync::Synced
        );
        let requests = requests.await.unwrap();
        let body = request_body(&requests[0]);
        assert_eq!(request_body(&requests[1]), body);
        assert!(requests[0].contains("guest@example.test"));
        if provider == Provider::Google {
            assert!(requests[0].contains("?sendUpdates=all"));
            assert!(requests[2].contains(body["id"].as_str().unwrap()));
            assert_eq!(body["reminders"]["overrides"][1]["method"], "email");
        } else {
            assert!(body["transactionId"].is_string());
        }
    }
}

#[tokio::test]
async fn provider_reply_targets_only_current_attendee_and_recurring_instance() {
    use vietcal_client::{Answer, Reply, Response as MeetingReply};
    for provider in [Provider::Google, Provider::Microsoft] {
        let mut item = meeting_item(
            provider,
            "old",
            "Invitation",
            &["self@example.test", "other@example.test"],
        );
        if provider == Provider::Google {
            item["attendees"][0]["self"] = json!(true);
            item["attendees"][0]["responseStatus"] = json!("needsAction");
        } else {
            item["isOrganizer"] = json!(false);
            item["organizer"] = json!({"emailAddress":{"address":"host@example.test"}});
            item["responseStatus"] = json!({"response":"notResponded"});
        }
        let time = chrono::DateTime::parse_from_rfc3339("2026-12-13T02:00:00Z")
            .unwrap()
            .to_utc();
        let instances = if provider == Provider::Google {
            json!({"items":[{"id":"instance"}]})
        } else {
            json!({"value":[{"id":"instance","originalStart":time.to_rfc3339()}]})
        };
        let mut replies = vec![("200 OK", instances.to_string())];
        for _ in 0..3 {
            replies.extend([
                ("200 OK", item.to_string()),
                ("202 Accepted", String::new()),
            ]);
        }
        let (base, requests) = mock(replies).await;
        let session = Session {
            base,
            token: "fake".into(),
            provider,
        };
        let decoded = session.decode(&item).unwrap().meeting.unwrap();
        assert_eq!(decoded.answer, Some(Answer::Pending));
        assert!(!decoded.editable);
        let profile = Profile::new();
        let store = Store::open(profile.0.clone()).await.unwrap();
        let (account, calendar, event_id) = linked(&store).await;
        select_provider(&store, account, provider).await;
        let mut subscription = Subscription {
            changes: vec![RemoteChange {
                remote_id: "existing".into(),
                snapshot: Some(session.decode(&item).unwrap()),
                version: session.version(&item),
            }],
            cursor: None,
            full: true,
        };
        sync::apply_pull(&store.db().unwrap(), calendar, &mut subscription).unwrap();
        assert_eq!(
            store
                .update_event(calendar, &event_id, event("Invalid edit"), Scope::All, None)
                .await
                .err(),
            Some(StoreError::ReadOnly),
        );
        assert_eq!(
            store
                .delete_event(calendar, &event_id, Scope::All, None)
                .await,
            Err(StoreError::ReadOnly),
        );
        let http = reqwest::Client::new();
        let id = session
            .reply_instance(&http, "test@example.com", "series", time)
            .await
            .unwrap();
        for answer in [Reply::Yes, Reply::No, Reply::Maybe] {
            session
                .reply(
                    &http,
                    "test@example.com",
                    &id,
                    MeetingReply {
                        answer,
                        note: "Reply".into(),
                    },
                )
                .await
                .unwrap();
        }
        let requests = requests.await.unwrap();
        assert!(requests[0].contains("/series/instances?"));
        for (index, (google, graph)) in [
            ("accepted", "accept"),
            ("declined", "decline"),
            ("tentative", "tentativelyAccept"),
        ]
        .into_iter()
        .enumerate()
        {
            let request = &requests[2 + index * 2];
            let body = request_body(request);
            if provider == Provider::Google {
                assert!(request.contains("/instance?sendUpdates=all"));
                assert_eq!(body["attendeesOmitted"], true);
                assert_eq!(body["attendees"].as_array().unwrap().len(), 1);
                assert_eq!(body["attendees"][0]["email"], "self@example.test");
                assert_eq!(body["attendees"][0]["responseStatus"], google);
            } else {
                assert!(request.starts_with(&format!("POST /me/events/instance/{graph} ")));
                assert_eq!(body, json!({"sendResponse":true,"comment":"Reply"}));
            }
        }
    }
}

fn recurring_item(provider: Provider, version: &str) -> Value {
    let mut item = meeting_item(provider, version, "Series", &["guest@example.test"]);
    item["recurrence"] = if provider == Provider::Google {
        json!(["RRULE:FREQ=DAILY;COUNT=4"])
    } else {
        json!({
            "pattern":{"type":"daily","interval":1},
            "range":{"type":"numbered","startDate":"2026-12-13","numberOfOccurrences":4}
        })
    };
    item
}

#[tokio::test]
async fn recurring_meetings_keep_guests_when_splitting_and_reject_unsupported_changes() {
    for provider in [Provider::Google, Provider::Microsoft] {
        let profile = Profile::new();
        let store = Store::open(profile.0.clone()).await.unwrap();
        let (account, calendar, id) = linked(&store).await;
        select_provider(&store, account, provider).await;
        let provider_series = recurring_item(provider, "old");
        let title_field = if provider == Provider::Google {
            "summary"
        } else {
            "subject"
        };
        let mut whole_series = recurring_item(provider, "all");
        whole_series[title_field] = json!("Renamed series");
        let mut split_result = meeting_item(provider, "created", "Tail", &["guest@example.test"]);
        split_result["id"] = json!("tail");
        let (base, requests) = mock(vec![
            (
                "200 OK",
                event_page(provider, provider_series.clone()).to_string(),
            ),
            ("200 OK", provider_series.to_string()),
            ("200 OK", whole_series.to_string()),
            ("200 OK", whole_series.to_string()),
            ("200 OK", recurring_item(provider, "shortened").to_string()),
            ("201 Created", split_result.to_string()),
        ])
        .await;
        let adapter = Adapter::Cloud(Session {
            base,
            token: "fake".into(),
            provider,
        });
        let mut pulled = adapter
            .pull(&store.0.http, "test@example.com", None, None)
            .await
            .unwrap();
        sync::apply_pull(&store.db().unwrap(), calendar, &mut pulled).unwrap();
        let instances = store.occurrences(calendar, range()).await.unwrap();
        let key = &instances[1].0.instance_key;
        let shown = store
            .event_for_form(calendar, &id, Some(key))
            .await
            .unwrap();
        let mut input: EventInput =
            serde_json::from_value(serde_json::to_value(shown).unwrap()).unwrap();
        input.title = "Tail".into();
        assert_eq!(
            store
                .update_event(calendar, &id, input.clone(), Scope::This, Some(key))
                .await
                .err(),
            Some(StoreError::ProviderRecurrenceUnsupported),
        );
        if provider == Provider::Microsoft {
            assert_eq!(
                store
                    .delete_event(calendar, &id, Scope::This, Some(key))
                    .await,
                Err(StoreError::ProviderRecurrenceUnsupported),
            );
        }
        assert_eq!(store.accounts().await.unwrap()[1].unsynced, 0);

        let mut all = input.clone();
        all.title = "Renamed series".into();
        store
            .update_event(calendar, &id, all, Scope::All, Some(key))
            .await
            .unwrap();
        store.push_outbox(account, &adapter).await.unwrap();

        store
            .update_event(calendar, &id, input, Scope::Following, Some(key))
            .await
            .unwrap();
        store.push_outbox(account, &adapter).await.unwrap();
        let requests = requests.await.unwrap();
        assert!(requests[2].starts_with("PATCH "));
        assert_eq!(
            request_body(&requests[2]),
            json!({(title_field):"Renamed series"})
        );
        assert!(requests[4].starts_with("PATCH "));
        let shortened = request_body(&requests[4]);
        assert!(shortened.get("attendees").is_none());
        assert!(shortened["recurrence"].is_array() || shortened["recurrence"].is_object());
        assert!(requests[5].starts_with("POST "));
        assert_eq!(
            request_body(&requests[5])["attendees"]
                .as_array()
                .unwrap()
                .len(),
            1
        );
        assert!(requests[5].contains("guest@example.test"));
        if provider == Provider::Google {
            assert!(requests[4].contains("?sendUpdates=all"));
            assert!(requests[5].contains("?sendUpdates=all"));
        }
    }
}

#[tokio::test]
async fn google_cancels_one_occurrence_without_replacing_guests() {
    let profile = Profile::new();
    let store = Store::open(profile.0.clone()).await.unwrap();
    let (account, calendar, id) = linked(&store).await;
    let initial = recurring_item(Provider::Google, "old");
    let (base, requests) = mock(vec![
        (
            "200 OK",
            event_page(Provider::Google, initial.clone()).to_string(),
        ),
        ("200 OK", initial.to_string()),
        (
            "200 OK",
            recurring_item(Provider::Google, "edited").to_string(),
        ),
    ])
    .await;
    let adapter = Adapter::Cloud(Session {
        base,
        token: "fake".into(),
        provider: Provider::Google,
    });
    let mut pulled = adapter
        .pull(&store.0.http, "test@example.com", None, None)
        .await
        .unwrap();
    sync::apply_pull(&store.db().unwrap(), calendar, &mut pulled).unwrap();
    let items = store.occurrences(calendar, range()).await.unwrap();
    store
        .delete_event(calendar, &id, Scope::This, Some(&items[1].0.instance_key))
        .await
        .unwrap();
    store.push_outbox(account, &adapter).await.unwrap();
    let requests = requests.await.unwrap();
    assert!(requests[2].starts_with("PATCH "));
    assert!(requests[2].contains("?sendUpdates=all"));
    assert!(requests[2].contains("EXDATE"));
    assert!(request_body(&requests[2]).get("attendees").is_none());
}

#[tokio::test]
async fn opening_v013_rows_replays_cloud_reads_and_preserves_pending_edits() {
    let profile = Profile::new();
    let store = Store::open(profile.0.clone()).await.unwrap();
    let (account, calendar, id) = linked(&store).await;
    store
        .create_event(DEVICE_CALENDAR, event("Local"))
        .await
        .unwrap();
    {
        // v0.1.3 stored exactly this shape in both the event and outbox, with no meeting metadata.
        let db = store.db().unwrap();
        db.execute("DELETE FROM setting WHERE key='provider_attendees_v1'", [])
            .unwrap();
        db.execute(
            "UPDATE calendar SET cursor='v013' WHERE id=?1",
            [calendar.to_string()],
        )
        .unwrap();
        let snapshot = serde_json::to_string(&Snapshot::new(event("Pending v0.1.3 edit"))).unwrap();
        db.execute(
            "INSERT INTO outbox(operation,calendar,event,snapshot,deleted) VALUES ('v013-edit',?1,?2,?3,0)",
            params![calendar.to_string(), id, snapshot],
        ).unwrap();
    }
    drop(store);
    let store = Store::open(profile.0.clone()).await.unwrap();
    let cursor: Option<String> = store
        .db()
        .unwrap()
        .query_row(
            "SELECT cursor FROM calendar WHERE id=?1",
            [calendar.to_string()],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(cursor, None);
    assert_eq!(store.accounts().await.unwrap()[1].unsynced, 1);
    assert_eq!(
        store.occurrences(DEVICE_CALENDAR, range()).await.unwrap()[0]
            .0
            .title,
        "Local"
    );

    let current = meeting_item(Provider::Google, "old", "Original", &["guest@example.test"]);
    let updated = meeting_item(
        Provider::Google,
        "edited",
        "Pending v0.1.3 edit",
        &["guest@example.test"],
    );
    let (base, requests) = mock(vec![
        ("200 OK", current.to_string()),
        ("200 OK", updated.to_string()),
    ])
    .await;
    let adapter = Adapter::Cloud(Session {
        base,
        token: "fake".into(),
        provider: Provider::Google,
    });
    store.push_outbox(account, &adapter).await.unwrap();
    let requests = requests.await.unwrap();
    assert!(!requests[1].contains("sendUpdates"));
    assert!(request_body(&requests[1]).get("attendees").is_none());
    assert_eq!(request_body(&requests[1])["summary"], "Pending v0.1.3 edit");
}

#[tokio::test]
async fn outlook_keeps_a_legacy_email_reminder_across_provider_refreshes() {
    let profile = Profile::new();
    let store = Store::open(profile.0.clone()).await.unwrap();
    let (account, calendar, id) = linked(&store).await;
    select_provider(&store, account, Provider::Microsoft).await;
    let item = meeting_item(Provider::Microsoft, "old", "Original", &[]);
    let email = Reminder {
        channel: ReminderChannel::Email,
        minutes_before: 30,
    };
    {
        let mut legacy = Snapshot::new(event("Original"));
        legacy.body.reminders.push(email.clone());
        store
            .db()
            .unwrap()
            .execute(
                "UPDATE event SET snapshot=?1 WHERE calendar=?2 AND id=?3",
                params![
                    serde_json::to_string(&legacy).unwrap(),
                    calendar.to_string(),
                    id
                ],
            )
            .unwrap();
    }
    let (base, requests) = mock(vec![
        (
            "200 OK",
            event_page(Provider::Microsoft, item.clone()).to_string(),
        ),
        ("200 OK", event_page(Provider::Microsoft, item).to_string()),
    ])
    .await;
    let adapter = Adapter::Cloud(Session {
        base,
        token: "fake".into(),
        provider: Provider::Microsoft,
    });
    for _ in 0..2 {
        let mut pulled = adapter
            .pull(&store.0.http, "test@example.com", None, None)
            .await
            .unwrap();
        sync::apply_pull(&store.db().unwrap(), calendar, &mut pulled).unwrap();
        assert_eq!(
            store.event(calendar, &id).await.unwrap().0.reminders,
            vec![email.clone()]
        );
    }
    requests.await.unwrap();
}

#[tokio::test]
async fn google_notifies_on_changed_app_created_meetings_without_overwriting_attendees() {
    let remote_id = google::operation_id("00000000-0000-4000-8000-000000000001");
    let mut current = meeting_item(Provider::Google, "old", "Original", &["guest@example.test"]);
    current["id"] = json!(remote_id);
    let mut updated = current.clone();
    updated["summary"] = json!("Changed");
    updated["etag"] = json!("\"new\"");
    let (base, requests) = mock(vec![
        ("200 OK", current.to_string()),
        ("200 OK", updated.to_string()),
    ])
    .await;
    let session = Session {
        base,
        token: "fake".into(),
        provider: Provider::Google,
    };
    let before = session.decode(&current).unwrap();
    let mut after = before.clone();
    after.body.title = "Changed".into();
    let edit = Edit {
        operation: "edit".into(),
        event_id: "meeting".into(),
        locator: "calendar".into(),
        remote_id: Some(remote_id),
        version: session.version(&current),
        previous: Some(before),
        snapshot: Some(after),
    };
    assert!(matches!(
        session.write(&reqwest::Client::new(), &edit).await.unwrap(),
        WriteResult::Applied(Some(_))
    ));
    let requests = requests.await.unwrap();
    assert!(requests[1].contains("?sendUpdates=all"));
    assert_eq!(request_body(&requests[1]), json!({"summary":"Changed"}));
}

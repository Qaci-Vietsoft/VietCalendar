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
        "id":"existing","etag":tag,"summary":title,"organizer":{"self":true},
        "start":{"dateTime":"2026-12-13T02:00:00Z","timeZone":"Asia/Ho_Chi_Minh"},
        "end":{"dateTime":"2026-12-13T03:00:00Z","timeZone":"Asia/Ho_Chi_Minh"}
    })
}

async fn linked(store: &Store) -> (AccountId, CalendarId, String) {
    let account = AccountId(Uuid::new_v4());
    let mut snapshot = Subscription {
        full: true,
        cursor: Some("synced".into()),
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
                restoring: false,
                undoing: false,
                sent: Default::default(),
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
    assert!(pulled.cursor.as_deref() == Some(""));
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
        "id":"existing", "type":"singleInstance", "changeKey":"current", "subject":"Outlook event", "isOrganizer":true,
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
                restoring: false,
                undoing: false,
                sent: Default::default(),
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
                restoring: false,
                undoing: false,
                sent: Default::default(),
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
        // The organizer renamed the meeting, so Google tells its guests.
        assert_eq!(
            requests[2].contains("?sendUpdates=all"),
            provider == Provider::Google
        );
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
            item["organizer"] = json!({"email":"host@example.test"});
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
    assert!(requests[1].contains("?sendUpdates=all"));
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
async fn google_notifies_on_changed_meetings_without_overwriting_attendees() {
    let remote_id = "created-elsewhere".to_string();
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
        restoring: false,
        undoing: false,
        sent: Default::default(),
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

const BOTH: [Provider; 2] = [Provider::Google, Provider::Microsoft];
type Replies = Vec<(&'static str, String)>;

struct Linked {
    _profile: Profile,
    store: Store,
    account: AccountId,
    calendar: CalendarId,
    id: String,
    provider: Provider,
}

impl Linked {
    /// A linked account that already pulled `item`.
    async fn with(provider: Provider, item: &Value) -> Self {
        let profile = Profile::new();
        let store = Store::open(profile.0.clone()).await.unwrap();
        let (account, calendar, id) = linked(&store).await;
        select_provider(&store, account, provider).await;
        let linked = Self {
            _profile: profile,
            store,
            account,
            calendar,
            id,
            provider,
        };
        linked.pull(item);
        linked
    }

    fn session(&self, base: Url) -> Session {
        Session {
            base,
            token: "fake".into(),
            provider: self.provider,
        }
    }

    fn pull(&self, item: &Value) {
        let session = self.session(Url::parse("http://localhost/").unwrap());
        let mut pulled = Subscription {
            changes: vec![RemoteChange {
                remote_id: "existing".into(),
                snapshot: Some(session.decode(item).unwrap()),
                version: session.version(item),
            }],
            cursor: Some("synced".into()),
            full: true,
        };
        sync::apply_pull(&self.store.db().unwrap(), self.calendar, &mut pulled).unwrap();
    }

    /// Push against these replies and return the result and the requests, all of them used.
    async fn push(&self, replies: Replies) -> (Result<(), StoreError>, Vec<String>) {
        let (base, requests) = mock(replies).await;
        let adapter = Adapter::Cloud(self.session(base));
        let result = self.store.push_outbox(self.account, &adapter).await;
        (result, requests.await.unwrap())
    }

    async fn input(&self) -> EventInput {
        let event = self.store.event(self.calendar, &self.id).await.unwrap().0;
        serde_json::from_value(serde_json::to_value(event).unwrap()).unwrap()
    }

    async fn update(&self, input: EventInput) {
        self.store
            .update_event(self.calendar, &self.id, input, Scope::All, None)
            .await
            .unwrap();
    }

    async fn delete(&self) -> Option<crate::UndoPoint> {
        self.delete_scoped(Scope::All, None).await
    }

    async fn delete_scoped(&self, scope: Scope, key: Option<String>) -> Option<crate::UndoPoint> {
        let revision = self.store.event(self.calendar, &self.id).await.unwrap().1;
        self.store
            .mutate_undoable(
                self.calendar,
                crate::EventMutation::Delete {
                    event_id: self.id.clone(),
                    expected_revision: revision.number,
                    scope,
                    instance_key: key,
                },
            )
            .await
            .unwrap()
            .1
    }

    async fn unsynced(&self) -> u32 {
        self.store.accounts().await.unwrap()[1].unsynced
    }
}

fn ok(item: &Value) -> (&'static str, String) {
    ("200 OK", item.to_string())
}

fn gone() -> (&'static str, String) {
    ("404 Not Found", String::new())
}

fn method(request: &str) -> &str {
    request.split(' ').next().unwrap()
}

fn sent(requests: &[String]) -> Vec<&str> {
    requests
        .iter()
        .map(|request| method(request))
        .filter(|method| *method != "GET")
        .collect()
}

/// An invitation the user received.
fn invitation(provider: Provider) -> Value {
    let mut item = meeting_item(provider, "old", "Original", &["self@example.test"]);
    if provider == Provider::Google {
        item["attendees"][0]["self"] = json!(true);
        item["organizer"] = json!({"email":"host@example.test"});
    } else {
        item["isOrganizer"] = json!(false);
        item["organizer"] = json!({"emailAddress":{"address":"host@example.test"}});
        item["responseStatus"] = json!({"response":"accepted"});
    }
    item
}

#[tokio::test]
async fn a_guest_answer_does_not_strand_the_organizers_edit_or_cancellation() {
    for provider in BOTH {
        for delete in [false, true] {
            let old = meeting_item(provider, "old", "Original", &["a@example.test"]);
            let mut answered = meeting_item(provider, "answered", "Original", &["a@example.test"]);
            let status = if provider == Provider::Google {
                &mut answered["attendees"][0]["responseStatus"]
            } else {
                &mut answered["attendees"][0]["status"]["response"]
            };
            *status = json!("declined");
            // Someone also changed the place meanwhile. That stays.
            answered["location"] = if provider == Provider::Google {
                json!("Room 2")
            } else {
                json!({"displayName":"Room 2"})
            };
            let app = Linked::with(provider, &old).await;
            if delete {
                app.delete().await;
            } else {
                let mut input = app.input().await;
                input.title = "Renamed".into();
                app.update(input).await;
            }
            // One more answer arrives between the read and the write.
            let answered_again = meeting_item(provider, "again", "Original", &["a@example.test"]);
            let (result, requests) = app
                .push(vec![
                    ok(&answered),
                    ("412 Precondition Failed", String::new()),
                    ok(&answered_again),
                    ok(&answered_again),
                    ok(&meeting_item(
                        provider,
                        "sent",
                        "Renamed",
                        &["a@example.test"],
                    )),
                ])
                .await;
            assert_eq!(result, Ok(()), "{provider:?} delete={delete}");
            assert_eq!(app.unsynced().await, 0);
            assert!(requests[1].contains("answered"));
            let last = requests.last().unwrap();
            assert!(last.contains("again"));
            assert_eq!(
                last.contains("?sendUpdates=all"),
                provider == Provider::Google
            );
            if delete {
                assert_eq!(method(last), "DELETE");
            } else {
                let field = if provider == Provider::Google {
                    "summary"
                } else {
                    "subject"
                };
                assert_eq!(request_body(last), json!({field:"Renamed"}));
            }
        }
    }
}

#[tokio::test]
async fn a_lost_response_is_recognised_when_the_provider_writes_the_time_differently() {
    for provider in BOTH {
        let app = Linked::with(
            provider,
            &meeting_item(provider, "old", "Original", &["a@example.test"]),
        )
        .await;
        let mut input = app.input().await;
        input.when = When::Timed(Timed {
            start: "2026-12-13T11:00:00+07:00".into(),
            end: "2026-12-13T12:00:00+07:00".into(),
            timezone: "Asia/Ho_Chi_Minh".into(),
        });
        app.update(input).await;
        let mut moved = meeting_item(provider, "moved", "Original", &["a@example.test"]);
        moved["start"]["dateTime"] = json!("2026-12-13T04:00:00Z");
        moved["end"]["dateTime"] = json!("2026-12-13T05:00:00Z");
        let old = meeting_item(provider, "old", "Original", &["a@example.test"]);
        let (result, _) = app
            .push(vec![ok(&old), ("503 Service Unavailable", String::new())])
            .await;
        assert_eq!(result, Err(StoreError::Offline));
        let (result, requests) = app.push(vec![ok(&moved)]).await;
        assert_eq!((result, requests.len()), (Ok(()), 1), "{provider:?}");
        assert_eq!(app.unsynced().await, 0);
    }
}

#[tokio::test]
async fn a_refused_change_lets_others_through_and_can_be_retried_or_discarded() {
    for provider in BOTH {
        for deleted_remotely in [true, false] {
            let old = meeting_item(provider, "old", "Original", &["a@example.test"]);
            let app = Linked::with(provider, &old).await;
            let mut input = app.input().await;
            input.title = "Renamed".into();
            app.update(input).await;
            app.store
                .create_event(app.calendar, event("Unrelated"))
                .await
                .unwrap();
            let mut created = google_item("\"new\"", "Unrelated");
            if provider == Provider::Microsoft {
                created = graph_item();
            }
            created["id"] = json!("unrelated");
            let first = if deleted_remotely {
                vec![gone()]
            } else {
                vec![ok(&old), ("400 Bad Request", String::new())]
            };
            let (result, requests) = app
                .push(first.into_iter().chain([ok(&created)]).collect())
                .await;
            assert!(result.is_err());
            assert_eq!(method(requests.last().unwrap()), "POST");
            assert_eq!(app.unsynced().await, 1);
            assert!(!app.store.has_pending(app.account), "no busy loop");
            assert_eq!(app.push(vec![]).await.0, Ok(()));
            let rejected = app.store.rejected_change().unwrap().unwrap();
            assert_eq!(
                (rejected.title.as_str(), rejected.event_id.as_str()),
                ("Renamed", app.id.as_str())
            );
            if deleted_remotely {
                app.store
                    .discard_change(app.calendar, &app.id)
                    .await
                    .unwrap();
                assert_eq!(app.input().await.title, "Original");
                let cursor: Option<String> = app
                    .store
                    .db()
                    .unwrap()
                    .query_row(
                        "SELECT cursor FROM calendar WHERE id=?1",
                        [app.calendar.to_string()],
                        |row| row.get(0),
                    )
                    .unwrap();
                assert_eq!(cursor, None);
            } else {
                app.store.reset_failed(app.account).unwrap();
                let renamed = meeting_item(provider, "sent", "Renamed", &["a@example.test"]);
                assert_eq!(app.push(vec![ok(&old), ok(&renamed)]).await.0, Ok(()));
            }
            assert_eq!(app.store.rejected_change().unwrap(), None);
            assert_eq!(app.unsynced().await, 0);
        }
    }
}

#[tokio::test]
async fn a_split_series_waits_for_the_cut_of_the_old_one() {
    for provider in BOTH {
        let app = Linked::with(provider, &recurring_item(provider, "old")).await;
        let key = app.store.occurrences(app.calendar, range()).await.unwrap()[1]
            .0
            .instance_key
            .clone();
        let mut input = app.input().await;
        input.when = app
            .store
            .event_at(app.calendar, &app.id, Some(&key))
            .await
            .unwrap()
            .when;
        input.title = "Tail".into();
        app.store
            .update_event(app.calendar, &app.id, input, Scope::Following, Some(&key))
            .await
            .unwrap();
        let (result, requests) = app.push(vec![gone()]).await;
        assert_eq!(result, Err(StoreError::StaleRevision));
        assert!(sent(&requests).is_empty());
        app.store
            .discard_change(app.calendar, &app.id)
            .await
            .unwrap();
        assert_eq!(app.unsynced().await, 0);
        let titles: Vec<_> = app
            .store
            .occurrences(app.calendar, range())
            .await
            .unwrap()
            .into_iter()
            .map(|(item, _)| item.title)
            .collect();
        assert!(!titles.is_empty() && titles.iter().all(|title| title == "Series"));
    }
}

#[tokio::test]
async fn edits_queued_by_v013_send_only_what_the_user_changed() {
    for provider in BOTH {
        let app = Linked::with(
            provider,
            &meeting_item(provider, "old", "Original", &["a@example.test"]),
        )
        .await;
        let mut input = app.input().await;
        input.guests.clear();
        input.title = "Edited in v0.1.3".into();
        app.update(input).await;
        {
            // The shape v0.1.3 left: no guests, no meeting, no previous state in the queue.
            let db = app.store.db().unwrap();
            for table in ["event", "revision", "outbox"] {
                db.execute_batch(&format!(
                    "UPDATE {table} SET snapshot=json_remove(json_set(snapshot,'$.body.guests',json('[]')),'$.meeting','$.previous')"
                ))
                .unwrap();
            }
            db.execute("DELETE FROM setting WHERE key='provider_attendees_v1'", [])
                .unwrap();
        }
        let root = app._profile.0.clone();
        let app = Linked {
            store: Store::open(root).await.unwrap(),
            ..app
        };
        let mut remote = meeting_item(provider, "newer", "Original", &["a@example.test"]);
        let (title, place) = if provider == Provider::Google {
            remote["location"] = json!("Room 2");
            ("summary", "location")
        } else {
            remote["location"] = json!({"displayName":"Room 2"});
            ("subject", "location")
        };
        let (result, requests) = app.push(vec![ok(&remote), ok(&remote)]).await;
        assert_eq!(result, Ok(()));
        let body = request_body(&requests[1]);
        assert_eq!(body, json!({title:"Edited in v0.1.3"}));
        assert!(body.get(place).is_none());
    }
}

#[tokio::test]
async fn only_shared_changes_by_the_organizer_ask_google_to_tell_guests() {
    let old = meeting_item(Provider::Google, "old", "Original", &["a@example.test"]);
    for (notifies, change) in [
        (
            true,
            (|e| e.location = Some("Room 3".into())) as fn(&mut EventInput),
        ),
        (true, |e| e.guests.push(guest("b@example.test"))),
        (true, |e| {
            e.repeat = Some(Repeat::SolarRule(SolarRule {
                rrule: "FREQ=DAILY;COUNT=3".into(),
            }))
        }),
        (false, |e| e.reminders.clear()),
        (false, |e| e.busy = !e.busy),
    ] {
        let app = Linked::with(Provider::Google, &old).await;
        let mut input = app.input().await;
        change(&mut input);
        app.update(input).await;
        let (result, requests) = app.push(vec![ok(&old), ok(&old)]).await;
        assert_eq!(result, Ok(()));
        assert_eq!(requests[1].contains("sendUpdates=all"), notifies);
    }
}

#[tokio::test]
async fn following_from_the_first_occurrence_updates_the_series_in_place() {
    for provider in BOTH {
        let item = recurring_item(provider, "old");
        let app = Linked::with(provider, &item).await;
        let key = app.store.occurrences(app.calendar, range()).await.unwrap()[0]
            .0
            .instance_key
            .clone();
        let mut input = app.input().await;
        input.title = "Renamed".into();
        app.store
            .update_event(app.calendar, &app.id, input, Scope::Following, Some(&key))
            .await
            .unwrap();
        let (result, requests) = app.push(vec![ok(&item), ok(&item)]).await;
        assert_eq!((result, sent(&requests)), (Ok(()), vec!["PATCH"]));
        assert_eq!(request_body(&requests[1]).as_object().unwrap().len(), 1);
    }
}

#[tokio::test]
async fn undoing_an_unsent_delete_sends_nothing() {
    for provider in BOTH {
        let item = meeting_item(provider, "old", "Original", &["a@example.test"]);
        let app = Linked::with(provider, &item).await;
        let undo = app.delete().await.unwrap();
        // The first try did not get through.
        let offline = vec![("503 Service Unavailable", String::new())];
        assert_eq!(app.push(offline).await.0, Err(StoreError::Offline));
        app.store.undo(&undo).await.unwrap();
        assert_eq!(app.push(vec![]).await, (Ok(()), vec![]));
        assert_eq!(app.unsynced().await, 0);
        assert_eq!(app.input().await.title, "Original");

        // The delete got through but its response was lost: the meeting is created again.
        let undo = app.delete().await.unwrap();
        let lost = vec![ok(&item), ("503 Service Unavailable", String::new())];
        assert_eq!(app.push(lost).await.0, Err(StoreError::Offline));
        app.store.undo(&undo).await.unwrap();
        let (result, requests) = app.push(vec![gone(), gone(), ok(&item)]).await;
        assert_eq!((result, sent(&requests)), (Ok(()), vec!["POST"]));
    }
    // One cancelled occurrence of a series (Outlook refuses that when saving).
    let item = recurring_item(Provider::Google, "old");
    let app = Linked::with(Provider::Google, &item).await;
    let key = app.store.occurrences(app.calendar, range()).await.unwrap()[1]
        .0
        .instance_key
        .clone();
    let undo = app.delete_scoped(Scope::This, Some(key)).await.unwrap();
    app.store.undo(&undo).await.unwrap();
    assert_eq!(app.push(vec![]).await, (Ok(()), vec![]));
}

#[tokio::test]
async fn a_guest_on_one_occurrence_is_refused_before_anything_is_queued() {
    for provider in BOTH {
        let mut item = recurring_item(provider, "old");
        item["attendees"] = json!([]);
        let app = Linked::with(provider, &item).await;
        let key = app.store.occurrences(app.calendar, range()).await.unwrap()[1]
            .0
            .instance_key
            .clone();
        let mut input = app.input().await;
        input.when = app
            .store
            .event_at(app.calendar, &app.id, Some(&key))
            .await
            .unwrap()
            .when;
        input.guests.push(guest("a@example.test"));
        assert_eq!(
            app.store
                .update_event(app.calendar, &app.id, input, Scope::This, Some(&key))
                .await
                .err(),
            Some(StoreError::ProviderRecurrenceUnsupported)
        );
        assert_eq!(app.unsynced().await, 0);
    }
}

#[tokio::test]
async fn google_renames_a_series_after_a_guest_answered_for_one_occurrence() {
    let item = recurring_item(Provider::Google, "old");
    let mut answered = meeting_item(Provider::Google, "one", "Series", &["guest@example.test"]);
    answered["id"] = json!("existing_1");
    answered["recurringEventId"] = json!("existing");
    answered["originalStartTime"] = json!({"dateTime":"2026-12-14T02:00:00Z"});
    answered["start"]["dateTime"] = json!("2026-12-14T02:00:00Z");
    answered["end"]["dateTime"] = json!("2026-12-14T03:00:00Z");
    let app = Linked::with(Provider::Google, &item).await;
    let (base, requests) = mock(vec![(
        "200 OK",
        json!({"items":[item, answered],"nextSyncToken":"next"}).to_string(),
    )])
    .await;
    let mut pulled = Adapter::Cloud(app.session(base))
        .pull(&app.store.0.http, "test@example.com", None, None)
        .await
        .unwrap();
    requests.await.unwrap();
    sync::apply_pull(&app.store.db().unwrap(), app.calendar, &mut pulled).unwrap();
    let mut input = app.input().await;
    input.title = "Renamed".into();
    app.update(input).await;
    let (result, requests) = app.push(vec![ok(&item), ok(&item)]).await;
    assert_eq!(result, Ok(()));
    assert_eq!(request_body(&requests[1]), json!({"summary":"Renamed"}));
}

#[tokio::test]
async fn a_guest_changes_only_their_own_copy() {
    for provider in BOTH {
        let item = invitation(provider);
        let app = Linked::with(provider, &item).await;
        let mut input = app.input().await;
        input.title = "Mine now".into();
        assert_eq!(
            app.store
                .update_event(app.calendar, &app.id, input, Scope::All, None)
                .await
                .err(),
            Some(StoreError::ReadOnly)
        );
        let mut input = app.input().await;
        input.reminders = vec![Reminder {
            channel: ReminderChannel::InApp,
            minutes_before: 15,
        }];
        app.update(input).await;
        let (result, requests) = app.push(vec![ok(&item), ok(&item)]).await;
        assert_eq!(result, Ok(()));
        assert!(!requests[1].contains("sendUpdates"));
        let body = request_body(&requests[1]);
        assert!(
            body.as_object()
                .unwrap()
                .keys()
                .all(|key| OWN_FIELDS.contains(&key.as_str()))
        );

        // Removing it cancels nothing for others, and it is never created again as our own.
        assert!(app.delete().await.is_none());
        let deleted = ("204 No Content", String::new());
        let (result, requests) = app.push(vec![ok(&item), deleted]).await;
        assert_eq!((result, sent(&requests)), (Ok(()), vec!["DELETE"]));
        assert!(!requests[1].contains("sendUpdates"));

        let series = {
            let mut series = invitation(provider);
            series["recurrence"] = recurring_item(provider, "old")["recurrence"].clone();
            series
        };
        let app = Linked::with(provider, &series).await;
        let key = app.store.occurrences(app.calendar, range()).await.unwrap()[1]
            .0
            .instance_key
            .clone();
        assert_eq!(
            app.store
                .delete_event(app.calendar, &app.id, Scope::This, Some(&key))
                .await,
            Err(StoreError::ProviderRecurrenceUnsupported)
        );
    }
}

#[tokio::test]
async fn a_contact_picked_as_guest_is_invited_once() {
    for provider in BOTH {
        let app = Linked::with(provider, &meeting_item(provider, "old", "Original", &[])).await;
        let contact = serde_json::from_value(json!({"name":"Phạm Đạt","email":"Dat@Example.test"}));
        app.store.save_contact(None, &contact.unwrap()).unwrap();
        let contact = app.store.contacts().unwrap().remove(0);
        let mut input = event("Meeting");
        input.guests.push(vietcal_client::Guest {
            email: contact.email,
            name: Some(contact.name),
        });
        app.store.create_event(app.calendar, input).await.unwrap();
        let mut written = meeting_item(provider, "new", "Meeting", &["dat@example.test"]);
        written["id"] = json!("invited");
        let (result, requests) = app.push(vec![ok(&written)]).await;
        assert_eq!((result, sent(&requests)), (Ok(()), vec!["POST"]));
        let attendees = &request_body(&requests[0])["attendees"];
        assert_eq!(attendees.as_array().unwrap().len(), 1);
        assert!(attendees.to_string().contains("dat@example.test"));
        assert!(attendees.to_string().contains("Phạm Đạt"));
        // The next sync has nothing left to send.
        assert_eq!(app.push(vec![]).await, (Ok(()), vec![]));
        assert_eq!(app.unsynced().await, 0);
    }
}

#[tokio::test]
async fn a_v013_database_keeps_its_linked_account_and_sends_its_queued_edits() {
    let profile = Profile::new();
    std::fs::create_dir_all(&profile.0).unwrap();
    {
        let db = rusqlite::Connection::open(profile.0.join("local-accounts.db")).unwrap();
        db.execute_batch(include_str!("../../v0_1_3.sql")).unwrap();
        db.execute_batch(include_str!("../../v0_1_3_linked.sql"))
            .unwrap();
    }
    let store = Store::open(profile.0.clone()).await.unwrap();
    // Opening again must not run the upgrade twice.
    drop(store);
    let store = Store::open(profile.0.clone()).await.unwrap();
    let google = store.accounts().await.unwrap().remove(1);
    assert_eq!((google.provider, google.unsynced), (Provider::Google, 2));
    let calendar = store.calendars(google.id).await.unwrap()[0].id;
    assert_eq!(store.last_used_writable(), Some(calendar));
    let (pulled, _, _) = store.event(calendar, "pulled").await.unwrap();
    assert_eq!(pulled.title, "Giao ban tuần");
    assert_eq!(pulled.location.as_deref(), Some("Phòng 2"));
    let contact = serde_json::from_value(json!({"name":"Lan","email":"lan@example.test"}));
    store.save_contact(None, &contact.unwrap()).unwrap();

    // The provider's copy has a guest v0.1.3 never read; it stays.
    let remote = |tag: &str, title: &str| {
        let mut item = meeting_item(Provider::Google, tag, title, &["guest@example.test"]);
        item["start"]["dateTime"] = json!("2026-12-14T07:00:00Z");
        item["end"]["dateTime"] = json!("2026-12-14T08:00:00Z");
        item
    };
    let (first, second) = (remote("a", "Giao ban"), remote("b", "Giao ban tuần"));
    let mut created = google_item("\"c\"", "Gặp khách");
    created["id"] = json!(google::operation_id("v013-create"));
    let (base, requests) = mock(vec![
        ok(&first),
        ok(&second),
        ok(&second),
        ok(&second),
        ok(&created),
    ])
    .await;
    let adapter = Adapter::Cloud(Session {
        base,
        token: "fake".into(),
        provider: Provider::Google,
    });
    assert_eq!(store.push_outbox(google.id, &adapter).await, Ok(()));
    let requests = requests.await.unwrap();
    assert_eq!(sent(&requests), ["PATCH", "PATCH", "POST"]);
    assert_eq!(
        request_body(&requests[1]),
        json!({"summary":"Giao ban tuần"})
    );
    assert_eq!(request_body(&requests[3]), json!({"location":"Phòng 2"}));
    assert_eq!(request_body(&requests[4])["summary"], "Gặp khách");
    assert_eq!(store.accounts().await.unwrap()[1].unsynced, 0);
}

/// The same item on a calendar whose user neither organizes nor is invited to it.
fn someone_elses(provider: Provider, mut item: Value) -> Value {
    if provider == Provider::Google {
        item["organizer"] = json!({"email":"host@example.test"});
    } else {
        item["isOrganizer"] = json!(false);
        item["organizer"] = json!({"emailAddress":{"address":"host@example.test"}});
        item["responseStatus"] = json!({"response":"none"});
    }
    item
}

fn title_field(provider: Provider) -> &'static str {
    if provider == Provider::Google {
        "summary"
    } else {
        "subject"
    }
}

fn in_app(minutes_before: i64) -> Reminder {
    Reminder {
        channel: ReminderChannel::InApp,
        minutes_before,
    }
}

impl Linked {
    /// The key and form content of the occurrence at `index`.
    async fn occurrence(&self, index: usize) -> (String, EventInput) {
        let key = self
            .store
            .occurrences(self.calendar, range())
            .await
            .unwrap()[index]
            .0
            .instance_key
            .clone();
        let shown = self
            .store
            .event_for_form(self.calendar, &self.id, Some(&key))
            .await
            .unwrap();
        let input = serde_json::from_value(serde_json::to_value(shown).unwrap()).unwrap();
        (key, input)
    }

    async fn change(
        &self,
        input: EventInput,
        scope: Scope,
        key: Option<String>,
    ) -> Result<Option<crate::UndoPoint>, StoreError> {
        let revision = self.store.event(self.calendar, &self.id).await?.1;
        self.store
            .mutate_undoable(
                self.calendar,
                crate::EventMutation::Update {
                    event_id: self.id.clone(),
                    expected_revision: revision.number,
                    input,
                    scope,
                    instance_key: key,
                },
            )
            .await
            .map(|(_, undo)| undo)
    }

    /// Pull this page of a Google calendar.
    async fn pull_google(&self, items: Vec<Value>) {
        let page = json!({"items":items,"nextSyncToken":"next"});
        let (base, requests) = mock(vec![ok(&page)]).await;
        let mut pulled = Adapter::Cloud(self.session(base))
            .pull(&self.store.0.http, "test@example.com", None, None)
            .await
            .unwrap();
        requests.await.unwrap();
        sync::apply_pull(&self.store.db().unwrap(), self.calendar, &mut pulled).unwrap();
    }
}

#[tokio::test]
async fn only_the_organizer_changes_a_series_with_guests() {
    let mut can_modify = invitation(Provider::Google);
    can_modify["recurrence"] = recurring_item(Provider::Google, "old")["recurrence"].clone();
    can_modify["guestsCanModify"] = json!(true);
    for (provider, item, invited) in [
        (Provider::Google, can_modify, true),
        (
            Provider::Google,
            someone_elses(Provider::Google, recurring_item(Provider::Google, "old")),
            false,
        ),
        (
            Provider::Microsoft,
            someone_elses(
                Provider::Microsoft,
                recurring_item(Provider::Microsoft, "old"),
            ),
            false,
        ),
    ] {
        let app = Linked::with(provider, &item).await;
        let (key, shown) = app.occurrence(1).await;
        for scope in [Scope::This, Scope::Following, Scope::All] {
            let mut renamed = shown.clone();
            renamed.title = "Mine now".into();
            let mut reminded = shown.clone();
            reminded.reminders = vec![in_app(7)];
            assert!(
                app.change(renamed, scope, Some(key.clone())).await.is_err(),
                "{provider:?} {scope:?}"
            );
            if scope != Scope::All {
                assert!(
                    app.change(reminded, scope, Some(key.clone()))
                        .await
                        .is_err()
                );
            }
            if scope != Scope::All || !invited {
                assert!(
                    app.store
                        .delete_event(app.calendar, &app.id, scope, Some(&key))
                        .await
                        .is_err()
                );
            }
        }
        assert_eq!(app.unsynced().await, 0);
        if invited {
            assert!(app.delete().await.is_none());
            let deleted = ("204 No Content", String::new());
            let (result, requests) = app.push(vec![ok(&item), deleted]).await;
            assert_eq!((result, sent(&requests)), (Ok(()), vec!["DELETE"]));
            assert!(!requests[1].contains("sendUpdates"));
        }
    }
}

#[tokio::test]
async fn an_event_without_guests_on_a_shared_calendar_stays_editable() {
    for provider in BOTH {
        let mut item = someone_elses(provider, meeting_item(provider, "old", "Original", &[]));
        item.as_object_mut().unwrap().remove("attendees");
        let app = Linked::with(provider, &item).await;
        let mut input = app.input().await;
        input.title = "Renamed".into();
        app.update(input).await;
        let (result, requests) = app.push(vec![ok(&item)]).await;
        assert_eq!((result, sent(&requests)), (Ok(()), vec!["PATCH"]));
        assert!(!requests[0].contains("sendUpdates"));

        // It became someone else's meeting before the next edit or delete was sent.
        let meeting = someone_elses(
            provider,
            meeting_item(provider, "new", "Original", &["a@example.test"]),
        );
        for delete in [false, true] {
            let app = Linked::with(provider, &item).await;
            if delete {
                app.delete().await;
            } else {
                let mut input = app.input().await;
                input.title = "Renamed".into();
                app.update(input).await;
            }
            let stale = ("412 Precondition Failed", String::new());
            let (result, requests) = app.push(vec![stale, ok(&meeting), ok(&meeting)]).await;
            assert_eq!(result, Err(StoreError::ReadOnly));
            assert_eq!(sent(&requests).len(), 1, "only the refused write");
        }

        // Inviting people to it would send mail in the organizer's name.
        let app = Linked::with(provider, &item).await;
        let mut input = app.input().await;
        input.guests.push(guest("a@example.test"));
        app.update(input).await;
        let (result, requests) = app.push(vec![ok(&item)]).await;
        assert_eq!(
            (result, sent(&requests)),
            (Err(StoreError::ReadOnly), vec![])
        );
    }
}

#[tokio::test]
async fn undoing_an_edit_that_never_left_sends_and_overwrites_nothing() {
    for provider in BOTH {
        let item = meeting_item(provider, "old", "Original", &["a@example.test"]);
        let web = meeting_item(provider, "web", "Web title", &[]);
        let app = Linked::with(provider, &item).await;
        let mut typo = app.input().await;
        typo.title = "Typo".into();
        typo.guests.clear();
        let undo = app.change(typo.clone(), Scope::All, None).await.unwrap();
        app.store.undo(&undo.unwrap()).await.unwrap();
        assert_eq!(app.unsynced().await, 0);
        assert_eq!(app.input().await.title, "Original");
        assert_eq!(app.push(vec![]).await, (Ok(()), vec![]));
        // What changed on the web while the edit was queued is read again.
        let cursor: Option<String> = app
            .store
            .db()
            .unwrap()
            .query_row(
                "SELECT cursor FROM calendar WHERE id=?1",
                [app.calendar.to_string()],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(cursor, None);

        // An edit whose response was lost may have arrived, but the web changed it since.
        let app = Linked::with(provider, &item).await;
        typo.guests = app.input().await.guests;
        let undo = app.change(typo, Scope::All, None).await.unwrap();
        let lost = vec![ok(&item), ("503 Service Unavailable", String::new())];
        assert_eq!(app.push(lost).await.0, Err(StoreError::Offline));
        app.store.undo(&undo.unwrap()).await.unwrap();
        let (result, requests) = app.push(vec![ok(&web)]).await;
        assert_eq!((result, sent(&requests)), (Ok(()), vec![]));
    }
}

#[tokio::test]
async fn undoing_an_edit_whose_response_was_lost_takes_it_back() {
    for provider in BOTH {
        let item = meeting_item(provider, "old", "Original", &["a@example.test"]);
        let app = Linked::with(provider, &item).await;
        let mut typo = app.input().await;
        typo.title = "Typo".into();
        let undo = app.change(typo, Scope::All, None).await.unwrap();
        let lost = vec![ok(&item), ("503 Service Unavailable", String::new())];
        assert_eq!(app.push(lost).await.0, Err(StoreError::Offline));
        app.store.undo(&undo.unwrap()).await.unwrap();
        let arrived = meeting_item(provider, "typo", "Typo", &["a@example.test"]);
        let (result, requests) = app.push(vec![ok(&arrived), ok(&item)]).await;
        assert_eq!((result, sent(&requests)), (Ok(()), vec!["PATCH"]));
        assert_eq!(
            request_body(&requests[1]),
            json!({(title_field(provider)):"Original"})
        );
    }
}

#[tokio::test]
async fn a_new_meeting_deleted_before_it_was_sent_sends_nothing() {
    for provider in BOTH {
        let app = Linked::with(provider, &meeting_item(provider, "old", "Original", &[])).await;
        let mut input = event("Meeting");
        input.guests.push(guest("a@example.test"));
        let id = app
            .store
            .create_event(app.calendar, input)
            .await
            .unwrap()
            .event
            .id;
        app.store
            .delete_event(app.calendar, &id, Scope::All, None)
            .await
            .unwrap();
        assert_eq!(app.push(vec![]).await, (Ok(()), vec![]));
        assert_eq!(app.unsynced().await, 0);
    }
}

#[tokio::test]
async fn undoing_a_split_whose_new_series_was_not_sent_invites_nobody() {
    for provider in BOTH {
        let item = recurring_item(provider, "old");
        let app = Linked::with(provider, &item).await;
        let (key, mut input) = app.occurrence(1).await;
        input.title = "Tail".into();
        let undo = app
            .change(input, Scope::Following, Some(key))
            .await
            .unwrap();
        // The old series is cut, then reading for the next change fails. Nothing was created.
        let tail: String = app
            .store
            .db()
            .unwrap()
            .query_row(
                "SELECT operation FROM outbox ORDER BY sequence DESC LIMIT 1",
                [],
                |row| row.get(0),
            )
            .unwrap();
        app.store
            .db()
            .unwrap()
            .execute("DELETE FROM outbox WHERE operation!=?1", [&tail])
            .unwrap();
        app.store.undo(&undo.unwrap()).await.unwrap();
        let mut cut = item.clone();
        cut["recurrence"] = if provider == Provider::Google {
            json!(["RRULE:FREQ=DAILY;UNTIL=20261214T015959Z"])
        } else {
            json!({"pattern":{"type":"daily","interval":1},
                "range":{"type":"endDate","startDate":"2026-12-13","endDate":"2026-12-13"}})
        };
        let (result, requests) = app.push(vec![ok(&cut), ok(&item)]).await;
        assert_eq!((result, sent(&requests)), (Ok(()), vec!["PATCH"]));
    }
}

/// A date of the Google series from [`recurring_item`] that only holds a guest's answer.
fn answered_date() -> Value {
    let mut date = meeting_item(Provider::Google, "one", "Series", &["guest@example.test"]);
    date["id"] = json!("existing_1");
    date["recurringEventId"] = json!("existing");
    date["originalStartTime"] = json!({"dateTime":"2026-12-14T02:00:00Z"});
    date["start"]["dateTime"] = json!("2026-12-14T02:00:00Z");
    date["end"]["dateTime"] = json!("2026-12-14T03:00:00Z");
    date["attendees"][0]["responseStatus"] = json!("declined");
    date
}

#[tokio::test]
async fn google_moves_and_renames_a_series_after_a_guest_answered_for_one_date() {
    let item = recurring_item(Provider::Google, "old");
    let app = Linked::with(Provider::Google, &item).await;
    app.pull_google(vec![item.clone(), answered_date()]).await;
    let (key, _) = app.occurrence(1).await;
    let details = app
        .store
        .meeting_details(app.calendar, &app.id, Some(&key))
        .unwrap()
        .unwrap();
    assert_eq!(details.attendees[0].answer, vietcal_client::Answer::No);

    let mut input = app.input().await;
    input.title = "Moved".into();
    input.when = When::Timed(Timed {
        start: "2026-12-13T04:00:00Z".into(),
        end: "2026-12-13T05:30:00Z".into(),
        timezone: "Asia/Ho_Chi_Minh".into(),
    });
    app.change(input, Scope::All, None).await.unwrap();
    let dates = app.store.occurrences(app.calendar, range()).await.unwrap();
    assert!(dates.iter().all(|(date, _)| date.title == "Moved"));
    let (result, requests) = app.push(vec![ok(&item), ok(&item)]).await;
    assert_eq!((result, sent(&requests)), (Ok(()), vec!["PATCH"]));
    let mut fields: Vec<_> = request_body(&requests[1])
        .as_object()
        .unwrap()
        .keys()
        .cloned()
        .collect();
    fields.sort();
    assert_eq!(fields, ["end", "start", "summary"]);
}

#[tokio::test]
async fn an_event_is_read_before_the_first_write_after_the_upgrade() {
    for provider in BOTH {
        let item = invitation(provider);
        let app = Linked::with(provider, &item).await;
        {
            // What v0.1.3 knew: neither guests nor that this is an invitation.
            let db = app.store.db().unwrap();
            db.execute_batch(
                "UPDATE event SET snapshot=json_remove(json_set(snapshot,'$.body.guests',json('[]')),'$.meeting');
                 UPDATE calendar SET cursor=NULL;",
            )
            .unwrap();
        }
        let mut input = app.input().await;
        input.title = "Renamed".into();
        app.update(input).await;
        let (result, requests) = app.push(vec![ok(&item)]).await;
        assert_eq!(
            (result, sent(&requests)),
            (Err(StoreError::ReadOnly), vec![])
        );
    }
}

#[tokio::test]
async fn personal_changes_and_outer_spaces_split_nothing_and_tell_nobody() {
    for provider in BOTH {
        let mut item = recurring_item(provider, "old");
        item[title_field(provider)] = json!(" Series ");
        item["location"] = if provider == Provider::Google {
            json!("Room 1 ")
        } else {
            json!({"displayName":"Room 1 "})
        };
        let app = Linked::with(provider, &item).await;
        let (key, mut shown) = app.occurrence(1).await;
        shown.title = "Series".into();
        shown.location = Some("Room 1".into());
        for change in [
            (|_| ()) as fn(&mut EventInput),
            |e| e.reminders = vec![in_app(7)],
            |e| e.kind = EventKind::Focus,
            |e| e.meeting_url = Some("https://meet.example.test/a".into()),
        ] {
            let mut input = shown.clone();
            change(&mut input);
            assert_eq!(
                app.change(input, Scope::Following, Some(key.clone()))
                    .await
                    .err(),
                Some(StoreError::ProviderRecurrenceUnsupported)
            );
        }
        assert_eq!(app.unsynced().await, 0);
        // On the whole series only the reminder is sent, and nobody is told.
        shown.reminders = vec![in_app(7)];
        shown.kind = EventKind::Focus;
        app.change(shown, Scope::All, Some(key)).await.unwrap();
        let (result, requests) = app.push(vec![ok(&item), ok(&item)]).await;
        assert_eq!((result, sent(&requests)), (Ok(()), vec!["PATCH"]));
        assert!(!requests[1].contains("sendUpdates"));
        assert!(
            request_body(&requests[1])
                .as_object()
                .unwrap()
                .keys()
                .all(|key| OWN_FIELDS.contains(&key.as_str()))
        );
    }
}

#[tokio::test]
async fn following_from_the_first_date_left_updates_the_series_in_place() {
    let mut item = recurring_item(Provider::Google, "old");
    item["recurrence"] = json!(["RRULE:FREQ=DAILY;COUNT=4", "EXDATE:20261213T020000Z"]);
    let app = Linked::with(Provider::Google, &item).await;
    let (key, mut input) = app.occurrence(0).await;
    assert!(key.starts_with("2026-12-14"));
    input.title = "Renamed".into();
    app.change(input, Scope::Following, Some(key))
        .await
        .unwrap();
    let (result, requests) = app.push(vec![ok(&item), ok(&item)]).await;
    assert_eq!((result, sent(&requests)), (Ok(()), vec!["PATCH"]));
    assert_eq!(request_body(&requests[1]), json!({"summary":"Renamed"}));
}

#[tokio::test]
async fn discarding_a_refused_cut_drops_every_series_split_off_after_it() {
    for provider in BOTH {
        let item = recurring_item(provider, "old");
        let app = Linked::with(provider, &item).await;
        let (key, mut input) = app.occurrence(1).await;
        input.title = "Tail".into();
        app.change(input, Scope::Following, Some(key))
            .await
            .unwrap();
        let (last, _) = app
            .store
            .occurrences(app.calendar, range())
            .await
            .unwrap()
            .pop()
            .unwrap();
        assert_ne!(last.event_id, app.id);
        let shown = app
            .store
            .event_for_form(app.calendar, &last.event_id, Some(&last.instance_key))
            .await
            .unwrap();
        let mut input: EventInput =
            serde_json::from_value(serde_json::to_value(shown).unwrap()).unwrap();
        input.title = "Tail of the tail".into();
        app.store
            .update_event(
                app.calendar,
                &last.event_id,
                input,
                Scope::Following,
                Some(&last.instance_key),
            )
            .await
            .unwrap();
        let (result, _) = app.push(vec![gone()]).await;
        assert_eq!(result, Err(StoreError::StaleRevision));
        app.store
            .discard_change(app.calendar, &app.id)
            .await
            .unwrap();
        assert_eq!(app.push(vec![]).await, (Ok(()), vec![]));
        assert_eq!(app.unsynced().await, 0);
    }
}

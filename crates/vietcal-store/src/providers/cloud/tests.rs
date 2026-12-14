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

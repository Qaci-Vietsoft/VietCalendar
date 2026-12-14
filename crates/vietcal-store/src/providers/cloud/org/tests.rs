use super::*;
use crate::providers::cloud::tests::mock;

fn range() -> UtcRange {
    UtcRange {
        start: "2027-01-01T00:00:00Z".parse().unwrap(),
        end: "2027-01-02T00:00:00Z".parse().unwrap(),
    }
}

#[tokio::test]
async fn google_reconciles_conflict_and_reads_directory_and_free_busy() {
    let (base, requests) = mock(vec![
        ("200 OK", json!({"people":[{"names":[{"displayName":"Minh"}],"emailAddresses":[{"value":"alias@example.test"},{"value":"minh@example.test","metadata":{"primary":true}}]}]}).to_string()),
        ("200 OK", "{}".into()),
        ("404 Not Found", "{}".into()),
        ("409 Conflict", "{}".into()),
        ("200 OK", r#"{"accessRole":"reader"}"#.into()),
        ("200 OK", json!({"items":[{"id":"meeting","summary":"Họp","start":{"dateTime":"2027-01-01T02:00:00Z"},"end":{"dateTime":"2027-01-01T03:00:00Z"}}]}).to_string()),
        ("200 OK", r#"{"calendars":{"minh@example.test":{"busy":[]}}}"#.into()),
        ("200 OK", r#"{"calendars":{"minh@example.test":{"busy":[],"errors":[{"reason":"notFound"}]}}}"#.into()),
        ("403 Forbidden", r#"{"error":{"details":[{"reason":"ACCESS_TOKEN_SCOPE_INSUFFICIENT"}]}}"#.into()),
    ]).await;
    let session = Session {
        provider: Provider::Google,
        base,
        token: "mock".into(),
    };
    let http = reqwest::Client::new();
    let people = session.directory(&http, "Minh").await.unwrap();
    assert_eq!(people[0].email, "minh@example.test");
    assert_eq!(
        session
            .directory(&http, "candidate@example.test")
            .await
            .unwrap()[0]
            .opaque_id,
        "candidate@example.test"
    );
    assert_eq!(
        session
            .google_calendar_role(&http, &people[0].email, true)
            .await
            .unwrap(),
        Some(FollowMode::Details)
    );
    let events = session
        .colleague_details(&http, &people[0], CalendarId(Uuid::new_v4()), range())
        .await
        .unwrap();
    assert_eq!(events[0].title, "Họp");
    assert!(
        session
            .colleague_busy(&http, &people[0].email, range())
            .await
            .unwrap()
            .is_empty()
    );
    assert_eq!(
        session
            .colleague_busy(&http, &people[0].email, range())
            .await,
        Err(StoreError::ReadOnly)
    );
    assert_eq!(
        session.directory(&http, "Minh").await,
        Err(StoreError::ReauthRequired)
    );
    let requests = requests.await.unwrap();
    assert!(requests[0].contains("sources=DIRECTORY_SOURCE_TYPE_DOMAIN_PROFILE"));
    assert!(requests[3].starts_with("POST /users/me/calendarList "));
    assert!(requests[3].contains(r#""hidden":true"#));
    assert!(requests[5].contains("singleEvents=true"));
    assert!(requests[6].starts_with("POST /freeBusy "));
}

#[tokio::test]
async fn graph_uses_object_id_for_pages_and_smtp_for_chunked_availability() {
    let (base, requests) = mock(vec![
        ("200 OK", r#"{"value":[{"id":"graph-id","displayName":"O'Brien","userPrincipalName":"minh@example.test"}]}"#.into()),
        ("200 OK", r#"{"value":[],"@odata.nextLink":"{mock_base}next"}"#.into()),
        ("200 OK", json!({"value":[{"id":"opaque","subject":"Private appointment","sensitivity":"private",
            "start":{"dateTime":"2027-01-01T00:00:00","timeZone":"UTC"},"end":{"dateTime":"2027-01-01T01:00:00","timeZone":"UTC"}}]}).to_string()),
        ("200 OK", json!({"value":[{"scheduleId":"MINH@example.test","scheduleItems":[
            {"status":"tentative","subject":"Hidden","location":"Hidden",
             "start":{"dateTime":"2027-01-01T00:00:00.0000000","timeZone":"UTC"},
             "end":{"dateTime":"2027-01-01T01:00:00.0000000","timeZone":"UTC"}},
            {"status":"free"}]}]}).to_string()),
        ("200 OK", r#"{"value":[{"scheduleId":"minh@example.test","scheduleItems":[]}]}"#.into()),
        ("200 OK", r#"{"value":[{"scheduleId":"minh@example.test","error":{"responseCode":"ErrorMailRecipientNotFound"}}]}"#.into()),
    ]).await;
    let session = Session {
        provider: Provider::Microsoft,
        base,
        token: "mock".into(),
    };
    let http = reqwest::Client::new();
    let people = session.directory(&http, "O'Brien").await.unwrap();
    assert_eq!(people[0].opaque_id, "graph-id");
    let events = session
        .colleague_details(&http, &people[0], CalendarId(Uuid::new_v4()), range())
        .await
        .unwrap();
    assert_eq!(events[0].title, "Private appointment");
    let mut long = range();
    long.end = long.start + TimeDelta::days(63);
    let busy = session
        .colleague_busy(&http, &people[0].email, long)
        .await
        .unwrap();
    assert_eq!(
        busy,
        vec![UtcRange {
            start: long.start,
            end: long.start + TimeDelta::hours(1)
        }]
    );
    assert_eq!(
        session
            .colleague_busy(&http, &people[0].email, range())
            .await,
        Err(StoreError::ReadOnly)
    );
    let requests = requests.await.unwrap();
    assert!(requests[0].contains("O%27%27Brien"));
    assert!(requests[1].starts_with("GET /users/graph-id/calendar/calendarView?"));
    assert!(requests[2].starts_with("GET /next "));
    assert!(requests[3].starts_with("POST /me/calendar/getSchedule "));
    assert!(requests[3].contains(r#""schedules":["minh@example.test"]"#));
    assert!(requests[3].contains("2027-03-02T00:00:00"));
    assert!(requests[4].contains("2027-03-05T00:00:00"));
}

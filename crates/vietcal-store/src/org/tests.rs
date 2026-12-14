use super::*;
use crate::{providers::cloud::tests::mock, tests::Profile};
use serde_json::json;

fn person(id: &str) -> Person {
    Person {
        opaque_id: id.into(),
        name: id.into(),
        email: format!("{id}@example.test"),
    }
}

fn window() -> UtcRange {
    UtcRange {
        start: "2027-01-01T00:00:00Z".parse().unwrap(),
        end: "2027-01-02T00:00:00Z".parse().unwrap(),
    }
}

fn account(
    store: &Store,
    provider: Provider,
    identity: &str,
    work: bool,
    granted: bool,
) -> AccountId {
    let id = AccountId(Uuid::new_v4());
    store
        .db()
        .unwrap()
        .execute(
            "INSERT INTO account(id,provider,label,identity) VALUES (?1,?2,?3,?3)",
            params![id.to_string(), provider.key(), identity],
        )
        .unwrap();
    store.record_org_capability(id, work, granted).unwrap();
    id
}

#[tokio::test]
async fn mixed_statuses_and_partial_server_availability_are_source_qualified() {
    let profile = Profile::new();
    let store = Store::open(profile.0.clone()).await.unwrap();
    let gmail = account(&store, Provider::Google, "personal", false, false);
    let work = account(&store, Provider::Google, "work", true, false);
    let outlook = account(&store, Provider::Microsoft, "personal", false, false);
    let (base, requests) = mock(vec![(
        "200 OK",
        json!([{"id":"minh","name":"Minh Trần","email":"minh@example.test","orgRole":"member"}])
            .to_string(),
    )])
    .await;
    let source = OrgSource::VietCalendar {
        server: base.to_string(),
        user_id: "viewer".into(),
    };
    store.set_org_session(Some((
        source.clone(),
        Client::new(base.as_str())
            .unwrap()
            .with_session("viewer-token"),
    )));
    let empty = store.search_people("  ").await;
    assert_eq!(
        empty.iter().map(|g| g.status).collect::<Vec<_>>(),
        [
            GroupStatus::Ready,
            GroupStatus::PersonalUnsupported,
            GroupStatus::ConsentRequired,
            GroupStatus::PersonalUnsupported,
        ]
    );
    assert_eq!(empty[1].source, OrgSource::Google(gmail));
    assert_eq!(empty[2].source, OrgSource::Google(work));
    assert_eq!(empty[3].source, OrgSource::Microsoft(outlook));
    let groups = store.search_people("  Minh  ").await;
    assert_eq!(groups[0].people[0].name, "Minh Trần");
    let requests = requests.await.unwrap();
    assert!(requests[0].contains("/directory/people?search=Minh "));
    assert!(requests[0].contains("authorization: Bearer viewer-token"));

    let (base, requests) = mock(vec![
        ("200 OK", json!([{"subjectId":"minh","intervals":[{"start":"2026-12-31T23:00:00Z","end":"2027-01-01T01:00:00Z"}]}]).to_string()),
    ]).await;
    store.set_org_session(Some((
        source.clone(),
        Client::new(base.as_str())
            .unwrap()
            .with_session("viewer-token"),
    )));
    let availability = store
        .free_busy(
            window(),
            &[
                Subject::Person {
                    source: source.clone(),
                    person: person("minh"),
                },
                Subject::Person {
                    source: OrgSource::Google(gmail),
                    person: person("someone"),
                },
                Subject::Follow(CalendarId(Uuid::new_v4())),
            ],
        )
        .await;
    let Availability::Known(intervals) = &availability[0] else {
        panic!("expected known intervals")
    };
    assert_eq!(intervals[0].start, window().start);
    assert_eq!(
        availability[1..],
        [Availability::Denied, Availability::Denied]
    );
    assert!(requests.await.unwrap()[0].contains("/api/v1/availability"));
}

#[tokio::test]
async fn server_add_is_idempotent_and_revocation_discards_titles() {
    let profile = Profile::new();
    let store = Store::open(profile.0.clone()).await.unwrap();
    let calendars = json!([{"id":"minh-calendar","ownerId":"minh","name":"Minh","color":"#123456","orgDefault":"details","effectiveRole":"details"}]).to_string();
    let occurrence = json!([{
        "eventId":"first", "instanceKey":"first", "calendarId":"minh-calendar", "title":"Weekly plan", "kind":"event","busy":true,
        "when":{"start":"2027-01-01T02:00:00Z","end":"2027-01-01T03:00:00Z","timezone":"UTC"}
    }]).to_string();
    let (base, requests) = mock(vec![
        ("200 OK", calendars.clone()),
        ("200 OK", occurrence.clone()),
        ("200 OK", calendars),
        ("200 OK", occurrence),
        ("200 OK", "[]".into()),
        ("200 OK", r#"[{"subjectId":"minh","intervals":[]}]"#.into()),
        ("200 OK", "[]".into()),
        ("403 Forbidden", "{}".into()),
    ])
    .await;
    let source = OrgSource::VietCalendar {
        server: base.to_string(),
        user_id: "viewer".into(),
    };
    store.set_org_session(Some((
        source.clone(),
        Client::new(base.as_str())
            .unwrap()
            .with_session("viewer-token"),
    )));
    let follow = store
        .add_person_calendar(&source, &person("minh"))
        .await
        .unwrap();
    assert_eq!(follow.mode, FollowMode::Details);
    store.set_person_calendar_visible(follow.id, false).unwrap();
    let again = store
        .add_person_calendar(&source, &person("minh"))
        .await
        .unwrap();
    assert_eq!(again.id, follow.id);
    assert!(!again.visible);
    assert!(
        matches!(store.person_calendar_occurrences(follow.id, window()).await.unwrap(), FollowOverlay::BusyOnly(intervals) if intervals.is_empty())
    );
    assert!(matches!(
        store
            .person_calendar_occurrences(follow.id, window())
            .await
            .unwrap(),
        FollowOverlay::Denied
    ));
    assert_eq!(
        store.person_calendars().unwrap()[0].mode,
        FollowMode::BusyOnly
    );
    store.set_org_session(None);
    assert!(store.person_calendars().unwrap().is_empty());
    assert_eq!(requests.await.unwrap().len(), 8);
}

#[tokio::test]
async fn linked_account_removal_cascades_follows() {
    let profile = Profile::new();
    let store = Store::open(profile.0.clone()).await.unwrap();
    let id = account(&store, Provider::Microsoft, "work", true, true);
    let source = OrgSource::Microsoft(id);
    store
        .save_follow(
            &source,
            &person("minh"),
            CalendarId(Uuid::new_v4()),
            FollowMode::BusyOnly,
            true,
        )
        .unwrap();
    assert_eq!(store.person_calendars().unwrap().len(), 1);
    store.remove_account(id, true).await.unwrap();
    assert!(store.person_calendars().unwrap().is_empty());
    assert_eq!(store.org_capability(id).unwrap(), None);
}

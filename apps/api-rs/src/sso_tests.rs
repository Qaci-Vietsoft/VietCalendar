use crate::{
    db,
    feco::Feco,
    http::{ApiState, router},
};
use axum::{
    Form, Json, Router,
    http::{HeaderMap, StatusCode},
    routing::{get, post},
};
use jsonwebtoken::{Algorithm, EncodingKey, Header, encode};
use serde_json::{Value, json};
use std::{collections::HashMap, sync::Arc};
use tokio::net::TcpListener;
use vietcal_client::{Client, Error, Register};

const TEST_KEY: &str = "302e020100300506032b65700422042087f3831a5c923a92e669b2b21b30276fe95e5840e68faf45984cf8123f162c33";
const TEST_PUBLIC_KEY: &str = "UqMvgUDHbNGhAnWmw_sqEwwrFXsJcM7Pn9kkQLewq7k";

fn jwt(issuer: &str, audience: &str, expires: i64) -> String {
    let mut header = Header::new(Algorithm::EdDSA);
    header.kid = Some("test-key".into());
    encode(
        &header,
        &json!({"iss":issuer,"aud":audience,"sub":"internal-id","exp":expires}),
        &EncodingKey::from_ed_der(&hex::decode(TEST_KEY).unwrap()),
    )
    .unwrap()
}

fn status(err: Error) -> StatusCode {
    match err {
        Error::Http { status, .. } => status,
        err => panic!("{err:?}"),
    }
}

async fn listen() -> (TcpListener, String) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    (listener, url)
}

// OpenSpec Scenario (auth-sessions): Đăng nhập F-Eco lần đầu trên desktop
#[tokio::test]
async fn desktop_exchange_and_account_linking() {
    let Ok(database) = std::env::var("VIETCAL_TEST_DATABASE_URL") else {
        return;
    };
    let pool = sqlx::PgPool::connect(&database).await.unwrap();
    db::migrate(&pool, false).await.unwrap();
    let (issuer_listener, issuer) = listen().await;
    let expires = chrono::Utc::now().timestamp() + 120;
    let token = jwt(&issuer, "vietcalendar", expires);
    let valid_token = token.clone();
    let returning_token = jwt(&issuer, "vietcalendar-new", expires);
    let distinct_audience_token = jwt(&issuer, "vietcalendar-new", expires + 1);
    let discovery = json!({"issuer":issuer,"jwks_uri":format!("{issuer}/keys")});
    let marker = &db::token()[..24];
    let other_email = format!("other-{marker}@example.com");
    let first_email = format!("first-{marker}@example.com");
    let local = Register {
        email: format!("local-{marker}@example.com"),
        password: "test-local-password".into(),
        name: "Local user".into(),
    };
    let invalid_tokens = [
        jwt(&issuer, "other", expires),
        jwt("https://untrusted.example", "vietcalendar", expires),
        jwt(&issuer, "vietcalendar", expires - 180),
        "opaque-wrong-client".into(),
    ];
    let mut profiles = [
        (valid_token, json!({"sub":format!("first-{marker}"),"name":"F-Eco user","email":first_email,"email_verified":true})),
        ("opaque-known".into(), json!({"sub":format!("first-{marker}")})),
        ("opaque-legacy".into(), json!({"sub":format!("legacy-{marker}")})),
        (returning_token.clone(), json!({"sub":format!("returning-{marker}"),"email":first_email.to_uppercase(),"email_verified":true})),
        (distinct_audience_token.clone(), json!({"sub":format!("first-{marker}"),"email":other_email,"email_verified":true})),
        ("opaque-other".into(), json!({"sub":format!("other-{marker}"),"name":"Other user","email":other_email,"email_verified":true})),
        ("opaque-local".into(), json!({"sub":format!("local-{marker}"),"email":local.email,"email_verified":true})),
        ("opaque-local-new".into(), json!({"sub":format!("local-new-{marker}"),"email":local.email,"email_verified":true})),
        ("opaque-unverified".into(), json!({"sub":format!("unverified-{marker}"),"email":first_email,"email_verified":false})),
    ].into_iter().collect::<HashMap<String, Value>>();
    // The profile endpoint would accept these tokens if exchange skipped verification.
    for invalid in &invalid_tokens {
        profiles.insert(invalid.clone(), profiles[&token].clone());
    }
    let mock = Router::new()
        .route("/.well-known/openid-configuration", get(move || async move { Json(discovery) }))
        .route("/keys", get(|| async {
            Json(json!({"keys":[{"kty":"OKP","crv":"Ed25519","alg":"EdDSA","kid":"test-key","x":TEST_PUBLIC_KEY}]}))
        }))
        .route("/introspect", post(|Form(form): Form<HashMap<String, String>>| async move {
            let value = form["token"].as_str();
            let client = if value == "opaque-wrong-client" { "other" } else { "vietcalendar" };
            Json(json!({"active":value.starts_with("opaque-"),"token_use":"access_token","client_id":client,"aud":[]}))
        }))
        .route("/v1/me", get(move |headers: HeaderMap| async move {
            let profile = headers.get("authorization").and_then(|v| v.to_str().ok())
                .and_then(|v| v.strip_prefix("Bearer ")).and_then(|v| profiles.get(v))
                .ok_or(StatusCode::UNAUTHORIZED)?;
            Ok::<_, StatusCode>(Json(profile.clone()))
        }));
    let issuer_task = tokio::spawn(async { axum::serve(issuer_listener, mock).await.unwrap() });

    let feco = Feco::new(
        issuer.clone(),
        &issuer,
        "vietcalendar".into(),
        Some("vietcalendar".into()),
        Some(&format!("{issuer}/introspect")),
    )
    .unwrap();
    let state = ApiState {
        pool: pool.clone(),
        feco: Some(Arc::new(feco)),
        local_auth: true,
        secure: false,
    };
    let (listener, url) = listen().await;
    let app = router(state.clone()).unwrap();
    let api_task = tokio::spawn(async { axum::serve(listener, app).await.unwrap() });
    let client = Client::new(&url).unwrap();
    for invalid in invalid_tokens {
        assert_eq!(
            status(client.exchange_feco(&invalid, false).await.err().unwrap()),
            StatusCode::UNAUTHORIZED
        );
    }
    let (one, two) = tokio::join!(
        client.exchange_feco(&token, false),
        client.exchange_feco(&token, false)
    );
    let one = one.unwrap();
    assert_eq!(one.user, two.unwrap().user);
    let signed_in = client.clone().with_session(one.access_token);
    assert_eq!(signed_in.me().await.unwrap(), one.user);
    let calendars = signed_in.calendars().await.unwrap();
    assert_eq!(calendars.len(), 1);
    assert_eq!(calendars[0].owner_id, one.user.id);
    let range = vietcal_client::Range {
        start: "2026-11-01T00:00:00Z".into(),
        end: "2026-12-01T00:00:00Z".into(),
    };
    assert!(
        signed_in
            .occurrences(&range, &[calendars[0].id.clone()], Some("họp"))
            .await
            .unwrap()
            .is_empty()
    );
    assert!(
        signed_in
            .export_ics(&calendars[0].id)
            .await
            .unwrap()
            .starts_with("BEGIN:VCALENDAR")
    );
    let directory = signed_in.people(None).await.unwrap();
    assert_eq!(directory, vec![one.user.clone()]);

    sqlx::query("INSERT INTO feco_identity(issuer,audience,subject,user_id) VALUES($1,'',$2,$3)")
        .bind(&issuer)
        .bind(format!("legacy-{marker}"))
        .bind(&one.user.id)
        .execute(&pool)
        .await
        .unwrap();
    let feco_new = Feco::new(
        issuer.clone(),
        &issuer,
        "vietcalendar-new".into(),
        None,
        None,
    )
    .unwrap();
    let (new_listener, new_url) = listen().await;
    let new_app = router(ApiState {
        feco: Some(Arc::new(feco_new)),
        ..state.clone()
    })
    .unwrap();
    let new_task = tokio::spawn(async { axum::serve(new_listener, new_app).await.unwrap() });
    let new_client = Client::new(&new_url).unwrap();
    for (api, profile) in [
        (&client, "opaque-legacy"),
        (&new_client, &returning_token),
        (&client, "opaque-known"),
    ] {
        let session = api.exchange_feco(profile, false).await.unwrap();
        assert_eq!(session.user, one.user);
        let returning = client.clone().with_session(session.access_token);
        assert_eq!(returning.me().await.unwrap(), one.user);
        assert_eq!(returning.calendars().await.unwrap()[0].id, calendars[0].id);
    }
    let audiences: Vec<String> = sqlx::query_scalar(
        "SELECT audience FROM feco_identity WHERE issuer=$1 AND user_id=$2 ORDER BY audience",
    )
    .bind(&issuer)
    .bind(&one.user.id)
    .fetch_all(&pool)
    .await
    .unwrap();
    assert_eq!(
        audiences,
        ["vietcalendar", "vietcalendar", "vietcalendar-new"]
    );

    let other = client.exchange_feco("opaque-other", false).await.unwrap();
    assert_ne!(other.user.id, one.user.id);
    assert_eq!(
        new_client
            .exchange_feco(&distinct_audience_token, false)
            .await
            .unwrap()
            .user,
        other.user
    );
    assert_eq!(
        client
            .clone()
            .with_session(other.access_token)
            .people(None)
            .await
            .unwrap(),
        vec![other.user]
    );
    assert_eq!(
        status(
            client
                .exchange_feco("opaque-unverified", false)
                .await
                .err()
                .unwrap()
        ),
        StatusCode::FORBIDDEN
    );

    let local_session = client.register(&local).await.unwrap();
    let local_client = client.clone().with_session(local_session.access_token);
    let conflict = local_client
        .exchange_feco(&token, true)
        .await
        .err()
        .unwrap();
    let Error::Http {
        status: conflict_status,
        detail: Some(detail),
    } = conflict
    else {
        panic!("Expected a structured conflict, got {conflict:?}");
    };
    assert_eq!(conflict_status, StatusCode::CONFLICT);
    assert_eq!(detail.code, "HTTP_409");
    assert!(detail.message.contains("đã được liên kết"));
    let linked = local_client
        .exchange_feco("opaque-local", true)
        .await
        .unwrap();
    assert_eq!(linked.user, local_session.user);
    let automatic = client
        .exchange_feco("opaque-local-new", false)
        .await
        .unwrap();
    assert_eq!(automatic.user, local_session.user);
    assert_eq!(
        client
            .exchange_feco("opaque-local", false)
            .await
            .unwrap()
            .user,
        linked.user
    );
    signed_in.logout().await.unwrap();
    assert_eq!(
        status(signed_in.me().await.unwrap_err()),
        StatusCode::UNAUTHORIZED
    );

    let (listener, url) = listen().await;
    let disabled = router(ApiState {
        // OpenSpec Scenario (auth-sessions): Tắt xác thực cục bộ trong chế độ F-Eco
        local_auth: false,
        ..state
    })
    .unwrap();
    let disabled_task = tokio::spawn(async { axum::serve(listener, disabled).await.unwrap() });
    assert_eq!(
        status(
            Client::new(&url)
                .unwrap()
                .register(&local)
                .await
                .err()
                .unwrap()
        ),
        StatusCode::FORBIDDEN
    );
    disabled_task.abort();
    new_task.abort();
    api_task.abort();
    issuer_task.abort();
}

#[tokio::test]
async fn canchi_short_month_and_birthdays_overlay() {
    let Ok(database) = std::env::var("VIETCAL_TEST_DATABASE_URL") else {
        return;
    };
    let pool = sqlx::PgPool::connect(&database).await.unwrap();
    db::migrate(&pool, false).await.unwrap();
    let state = ApiState {
        pool,
        feco: None,
        local_auth: true,
        secure: false,
    };
    let (listener, url) = listen().await;
    let api = router(state).unwrap();
    let api_task = tokio::spawn(async { axum::serve(listener, api).await.unwrap() });

    let marker = &db::token()[..16];
    let client = Client::new(&url).unwrap();
    let session = client
        .register(&Register {
            name: "Birthday Tester".into(),
            email: format!("bday-{marker}@example.com"),
            password: "test-password".into(),
        })
        .await
        .unwrap();
    let authed = client.clone().with_session(session.access_token);
    let other_session = client
        .register(&Register {
            name: "Other Tester".into(),
            email: format!("other-bday-{marker}@example.com"),
            password: "test-password".into(),
        })
        .await
        .unwrap();
    let other = client.with_session(other_session.access_token);

    // 1. /almanac returns Can Chi for 2026 Tet (2026-02-17)
    let almanac = authed.almanac("2026-02-17", "2026-02-18").await.unwrap();
    assert_eq!(almanac.len(), 1);
    assert_eq!(almanac[0].can_chi_year, "Bính Ngọ");
    assert_eq!(almanac[0].can_chi_month, "Canh Dần");
    assert_eq!(almanac[0].can_chi_day, "Nhâm Tuất");

    // 2. Lunar recurrence with shortMonth: clamp_last_day resolves lunar 30/2 to 29/2 (2026-04-16)
    let cals = authed.calendars().await.unwrap();
    let primary_id = cals
        .iter()
        .find(|c| c.owner_id == session.user.id)
        .unwrap()
        .id
        .clone();
    let lunar_event = authed
        .create_event(&vietcal_client::EventInput {
            calendar_id: primary_id.clone(),
            title: "Giỗ 30 tháng 2 âm".into(),
            when: vietcal_client::When::AllDay(vietcal_client::AllDay {
                start_date: "2026-01-01".into(),
                end_date: "2026-01-02".into(),
                timezone: "Asia/Ho_Chi_Minh".into(),
            }),
            kind: vietcal_client::EventKind::Event,
            busy: false,
            guests: vec![],
            resource_ids: vec![],
            reminders: vec![],
            repeat: Some(vietcal_client::Repeat::LunarRule(
                vietcal_client::LunarRule {
                    frequency: vietcal_client::LunarFrequency::Yearly,
                    day: 30,
                    month: Some(2),
                    until: None,
                    leap_month: vietcal_client::LeapMonth::Regular,
                    short_month: Some(vietcal_client::ShortMonth::ClampLastDay),
                },
            )),
            description: None,
            location: None,
            meeting_url: None,
        })
        .await
        .unwrap();
    let occs = authed
        .occurrences(
            &vietcal_client::Range {
                start: "2026-04-01T00:00:00Z".into(),
                end: "2026-05-01T00:00:00Z".into(),
            },
            std::slice::from_ref(&primary_id),
            None,
        )
        .await
        .unwrap();
    assert!(
        occs.iter()
            .any(|o| o.event_id == lunar_event.id && o.instance_key == "2026-04-16"),
        "Expected clamped lunar day 29 on 2026-04-16, got {occs:?}"
    );

    // 3. Contact solar + lunar birthdays projected on virtual "birthdays" overlay
    // 15/08 lunar in 2026 is 2026-09-25.
    let lunar_contact = authed
        .create_contact(&vietcal_client::ContactInput {
            name: "Lan".into(),
            email: format!("lan-{marker}@example.com"),
            birthday_month: Some(8),
            birthday_day: Some(15),
            birthday_year: Some(1996),
            birthday_calendar: Some(vietcal_client::BirthdayCalendar::Lunar),
            birthday_leap_month: Some(false),
        })
        .await
        .unwrap();
    assert_eq!(lunar_contact.birthday_month, Some(8));
    assert_eq!(lunar_contact.birthday_day, Some(15));
    assert_eq!(
        lunar_contact.birthday_calendar,
        Some(vietcal_client::BirthdayCalendar::Lunar)
    );

    // Lunar day 30 in short month 2 (2026 has 29 days -> clamps to 2026-04-16)
    let short_lunar_contact = authed
        .create_contact(&vietcal_client::ContactInput {
            name: "Tùng".into(),
            email: format!("tung-{marker}@example.com"),
            birthday_month: Some(2),
            birthday_day: Some(30),
            birthday_year: None,
            birthday_calendar: Some(vietcal_client::BirthdayCalendar::Lunar),
            birthday_leap_month: Some(false),
        })
        .await
        .unwrap();

    // Solar birthday on 2026-09-10
    let solar_contact = authed
        .create_contact(&vietcal_client::ContactInput {
            name: "Huy".into(),
            email: format!("huy-{marker}@example.com"),
            birthday_month: Some(9),
            birthday_day: Some(10),
            birthday_year: Some(1990),
            birthday_calendar: Some(vietcal_client::BirthdayCalendar::Solar),
            birthday_leap_month: Some(false),
        })
        .await
        .unwrap();

    let bday_occs = authed
        .occurrences(
            &vietcal_client::Range {
                start: "2026-01-01T00:00:00Z".into(),
                end: "2026-12-31T00:00:00Z".into(),
            },
            &["birthdays".into()],
            None,
        )
        .await
        .unwrap();
    assert!(
        bday_occs.iter().any(|o| {
            o.event_id == format!("birthday:{}", lunar_contact.id)
                && o.instance_key == "2026-09-25"
                && o.title.contains("Lan")
                && o.title.contains("15/8 âm lịch")
        }),
        "Expected lunar 15/8 birthday on 2026-09-25, got {bday_occs:?}"
    );
    assert!(
        bday_occs.iter().any(|o| {
            o.event_id == format!("birthday:{}", short_lunar_contact.id)
                && o.instance_key == "2026-04-16"
                && o.title.contains("Tùng")
        }),
        "Expected clamped lunar 30/2 birthday on 2026-04-16, got {bday_occs:?}"
    );
    assert!(
        bday_occs.iter().any(|o| {
            o.event_id == format!("birthday:{}", solar_contact.id)
                && o.instance_key == "2026-09-10"
                && o.title.contains("Huy")
                && o.title.contains("36 tuổi")
        }),
        "Expected solar 10/9 birthday on 2026-09-10, got {bday_occs:?}"
    );

    // Other account must not see the first account's birthdays
    let other_bdays = other
        .occurrences(
            &vietcal_client::Range {
                start: "2026-01-01T00:00:00Z".into(),
                end: "2026-12-31T00:00:00Z".into(),
            },
            &["birthdays".into()],
            None,
        )
        .await
        .unwrap();
    assert!(other_bdays.is_empty());

    api_task.abort();
}

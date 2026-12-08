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
        ("opaque-other".into(), json!({"sub":format!("other-{marker}"),"name":"Other user","email":other_email,"email_verified":true})),
        ("opaque-local".into(), json!({"sub":format!("local-{marker}"),"email":local.email,"email_verified":true})),
        ("opaque-unverified".into(), json!({"sub":format!("unverified-{marker}"),"email":local.email,"email_verified":false})),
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
    let app = router(state.clone(), None).unwrap();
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

    let other = client.exchange_feco("opaque-other", false).await.unwrap();
    assert_ne!(other.user.id, one.user.id);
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
    assert_eq!(
        status(
            client
                .exchange_feco("opaque-local", false)
                .await
                .err()
                .unwrap()
        ),
        StatusCode::CONFLICT
    );
    let local_client = client.clone().with_session(local_session.access_token);
    let linked = local_client
        .exchange_feco("opaque-local", true)
        .await
        .unwrap();
    assert_eq!(linked.user, local_session.user);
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
    let disabled = router(
        ApiState {
            local_auth: false,
            ..state
        },
        None,
    )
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
    api_task.abort();
    issuer_task.abort();
}

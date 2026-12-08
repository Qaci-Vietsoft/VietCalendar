use crate::{db::*, routes};
use jsonwebtoken::{Algorithm, DecodingKey, Validation, decode, decode_header, jwk::JwkSet};
use reqwest::{Client, RequestBuilder, StatusCode, Url};
use serde::{Deserialize, de::DeserializeOwned};
use serde_json::{Value, json};
use sqlx::PgPool;
use std::{
    env,
    time::{Duration, Instant},
};
use tokio::sync::{Mutex, Semaphore};

pub struct Feco {
    issuer: String,
    discovery: Url,
    profile: Url,
    audience: String,
    client_id: Option<String>,
    introspection: Option<Url>,
    client: Client,
    insecure_hosts: Vec<String>,
    keys: Mutex<Option<(Instant, JwkSet)>>,
    requests: Semaphore,
}

#[derive(Deserialize)]
struct Discovery {
    issuer: String,
    jwks_uri: String,
}

#[derive(Deserialize)]
struct Profile {
    sub: String,
    name: Option<String>,
    email: Option<String>,
    #[serde(default)]
    email_verified: bool,
}

fn invalid() -> Error {
    error(401, "Invalid F-Eco access token")
}

fn unavailable() -> Error {
    error(503, "F-Eco authentication unavailable")
}

fn parse_insecure_hosts(allow_insecure_flag: Option<&str>, hosts_csv: Option<&str>) -> Vec<String> {
    let enabled = allow_insecure_flag
        .map(str::trim)
        .is_some_and(|v| v == "1" || v.eq_ignore_ascii_case("true"));
    if !enabled {
        return Vec::new();
    }
    hosts_csv
        .unwrap_or_default()
        .split(',')
        .map(|h| h.trim().to_ascii_lowercase())
        .filter(|h| !h.is_empty())
        .collect()
}

fn endpoint(value: &str, insecure_hosts: &[String]) -> anyhow::Result<Url> {
    let url = Url::parse(value)?;
    let loopback = match url.host() {
        Some(url::Host::Ipv4(ip)) => ip.is_loopback(),
        Some(url::Host::Ipv6(ip)) => ip.is_loopback(),
        Some(url::Host::Domain("localhost")) => true,
        _ => false,
    };
    let dev_allowlisted = match url.host() {
        Some(url::Host::Domain(host)) => insecure_hosts
            .iter()
            .any(|allowed| allowed.eq_ignore_ascii_case(host)),
        Some(url::Host::Ipv4(ip)) => {
            let s = ip.to_string();
            insecure_hosts.iter().any(|allowed| allowed == &s)
        }
        Some(url::Host::Ipv6(ip)) => {
            let s = ip.to_string();
            insecure_hosts.iter().any(|allowed| allowed == &s)
        }
        None => false,
    };
    anyhow::ensure!(
        (url.scheme() == "https" || (url.scheme() == "http" && (loopback || dev_allowlisted)))
            && url.host().is_some()
            && url.username().is_empty()
            && url.password().is_none()
            && url.fragment().is_none()
            && url.query().is_none(),
        "F-Eco endpoints require HTTPS or loopback HTTP"
    );
    Ok(url)
}

impl Feco {
    pub fn from_env() -> anyhow::Result<Option<Self>> {
        let vars = [
            "FECO_ISSUER_URL",
            "FECO_SERVER_URL",
            "FECO_AUDIENCE",
            "FECO_CLIENT_ID",
            "FECO_INTROSPECTION_URL",
        ]
        .map(|name| env::var(name).ok().filter(|v| !v.is_empty()));
        let [issuer, base, audience, client_id, introspection] = vars;
        let Some(issuer) = issuer else {
            anyhow::ensure!(
                base.is_none()
                    && audience.is_none()
                    && client_id.is_none()
                    && introspection.is_none(),
                "FECO_ISSUER_URL is required for F-Eco authentication"
            );
            return Ok(None);
        };
        let allow_insecure = env::var("FECO_ALLOW_INSECURE_HTTP").ok();
        let insecure_hosts_csv = env::var("FECO_INSECURE_HOSTS").ok();
        let insecure_hosts =
            parse_insecure_hosts(allow_insecure.as_deref(), insecure_hosts_csv.as_deref());
        Ok(Some(Self::new_with_insecure_hosts(
            issuer,
            &base.ok_or_else(|| anyhow::anyhow!("FECO_SERVER_URL is required"))?,
            audience.ok_or_else(|| anyhow::anyhow!("FECO_AUDIENCE is required"))?,
            client_id,
            introspection.as_deref(),
            insecure_hosts,
        )?))
    }

    #[cfg(test)]
    pub(crate) fn new(
        issuer: String,
        server: &str,
        audience: String,
        client_id: Option<String>,
        introspection: Option<&str>,
    ) -> anyhow::Result<Self> {
        Self::new_with_insecure_hosts(
            issuer,
            server,
            audience,
            client_id,
            introspection,
            Vec::new(),
        )
    }

    pub(crate) fn new_with_insecure_hosts(
        issuer: String,
        server: &str,
        audience: String,
        client_id: Option<String>,
        introspection: Option<&str>,
        insecure_hosts: Vec<String>,
    ) -> anyhow::Result<Self> {
        endpoint(&issuer, &insecure_hosts)?;
        Ok(Self {
            discovery: endpoint(
                &format!(
                    "{}/.well-known/openid-configuration",
                    issuer.trim_end_matches('/')
                ),
                &insecure_hosts,
            )?,
            profile: endpoint(server, &insecure_hosts)?.join("/v1/me")?,
            issuer,
            audience,
            client_id,
            introspection: introspection
                .map(|v| endpoint(v, &insecure_hosts))
                .transpose()?,
            client: Client::builder()
                .redirect(reqwest::redirect::Policy::none())
                .timeout(Duration::from_secs(8))
                .build()?,
            insecure_hosts,
            keys: Mutex::new(None),
            requests: Semaphore::new(8),
        })
    }

    async fn read<T: DeserializeOwned>(request: RequestBuilder) -> Result<T> {
        let response = request.send().await.map_err(|_| unavailable())?;
        match response.status() {
            StatusCode::UNAUTHORIZED | StatusCode::FORBIDDEN => Err(invalid()),
            code if code.is_success() => response.json().await.map_err(|_| unavailable()),
            _ => Err(unavailable()),
        }
    }

    async fn jwt(&self, token: &str) -> Result<()> {
        let header = decode_header(token).map_err(|_| invalid())?;
        if !matches!(
            header.alg,
            Algorithm::RS256 | Algorithm::ES256 | Algorithm::EdDSA
        ) {
            return Err(invalid());
        }
        let kid = header.kid.ok_or_else(invalid)?;
        let mut keys = self.keys.lock().await;
        if keys.as_ref().is_none_or(|(cached, set)| {
            cached.elapsed() >= Duration::from_secs(300)
                || (cached.elapsed() >= Duration::from_secs(10) && set.find(&kid).is_none())
        }) {
            let metadata: Discovery = Self::read(self.client.get(self.discovery.clone())).await?;
            if metadata.issuer != self.issuer {
                return Err(unavailable());
            }
            let jwks =
                endpoint(&metadata.jwks_uri, &self.insecure_hosts).map_err(|_| unavailable())?;
            *keys = Some((Instant::now(), Self::read(self.client.get(jwks)).await?));
        }
        let jwk = keys
            .as_ref()
            .and_then(|(_, set)| set.find(&kid))
            .ok_or_else(invalid)?;
        let key = DecodingKey::from_jwk(jwk).map_err(|_| invalid())?;
        drop(keys);
        let mut validation = Validation::new(header.alg);
        validation.leeway = 0;
        validation.validate_nbf = true;
        validation.set_required_spec_claims(&["iss", "aud", "sub", "exp"]);
        validation.set_issuer(&[&self.issuer]);
        validation.set_audience(&[&self.audience]);
        decode::<Value>(token, &key, &validation).map_err(|_| invalid())?;
        Ok(())
    }

    async fn opaque(&self, token: &str) -> Result<()> {
        let url = self.introspection.clone().ok_or_else(invalid)?;
        let claims: Value = Self::read(self.client.post(url).form(&[("token", token)])).await?;
        let aud = &claims["aud"];
        let audience_ok = aud.as_str() == Some(self.audience.as_str())
            || items(aud).iter().any(|v| v == &self.audience);
        let no_audience = aud.is_null() || aud.as_array().is_some_and(Vec::is_empty);
        let client_ok = self
            .client_id
            .as_ref()
            .is_some_and(|id| claims["client_id"] == *id);
        if claims["active"] != true
            || claims["token_use"] != "access_token"
            || claims["iss"].as_str().is_some_and(|iss| iss != self.issuer)
            || !(audience_ok || (no_audience && client_ok))
        {
            return Err(invalid());
        }
        Ok(())
    }

    async fn profile(&self, token: &str) -> Result<Profile> {
        let _permit = self
            .requests
            .try_acquire()
            .map_err(|_| error(429, "F-Eco authentication busy"))?;
        if token.bytes().filter(|&c| c == b'.').count() == 2 {
            self.jwt(token).await?;
        } else {
            self.opaque(token).await?;
        }
        // The profile endpoint rejects ID/refresh tokens and returns the app's pairwise subject.
        let profile: Profile =
            Self::read(self.client.get(self.profile.clone()).bearer_auth(token)).await?;
        if profile.sub.is_empty() || profile.sub.len() > 512 {
            return Err(invalid());
        }
        Ok(profile)
    }

    pub async fn exchange(
        &self,
        pool: &PgPool,
        access_token: &str,
        link_session: Option<&str>,
    ) -> Result<Value> {
        let profile = self.profile(access_token).await?;
        let mut tx = pool.begin().await?;
        let db = &mut *tx;
        q!(db, "SELECT pg_advisory_xact_lock(1341614676)::text AS lock");
        let identity = q!(
            db,
            "SELECT audience,user_id FROM feco_identity
             WHERE issuer=$1 AND subject=$2 AND audience IN ($3,'')
             ORDER BY (audience=$3) DESC LIMIT 1",
            self.issuer,
            profile.sub,
            self.audience
        )
        .first();
        let local = if let Some(token) = link_session {
            Some(q!(db, "SELECT id,password_hash IS NOT NULL AS local_password FROM app_user JOIN session ON user_id=id
                WHERE token=digest($1::text,'sha256') AND expires>now()", token)
                .first().ok_or_else(|| error(401, "Sign in locally to link your account"))?)
        } else {
            None
        };
        let select_user = format!("SELECT {} FROM app_user WHERE id=$1", routes::USER);
        let user = if let Some(identity) = identity {
            if local
                .as_ref()
                .is_some_and(|local| local["id"] != identity["user_id"])
            {
                return Err(error(
                    409,
                    "Tài khoản F-Eco đã được liên kết với một tài khoản VietCalendar khác.",
                ));
            }
            if identity["audience"] == "" {
                q!(
                    db,
                    "UPDATE feco_identity SET audience=$3 WHERE issuer=$1 AND subject=$2 AND audience=''",
                    self.issuer,
                    profile.sub,
                    self.audience
                );
            }
            q!(db, select_user, identity["user_id"]).first().unwrap()
        } else {
            let email = profile
                .email
                .map(|v| v.trim().to_lowercase())
                .filter(|v| profile.email_verified && v.len() <= 254 && valid_email(v))
                .ok_or_else(|| error(403, "F-Eco must provide a verified email"))?;
            // app_user enforces lowercase email and has a unique index on it.
            let matching_user = q!(
                db,
                format!(
                    "SELECT {} FROM app_user WHERE email=lower($1)",
                    routes::USER
                ),
                email
            )
            .first();
            if local.as_ref().is_some_and(|local| {
                local["local_password"] != true
                    || matching_user
                        .as_ref()
                        .is_none_or(|user| user["id"] != local["id"])
            }) {
                return Err(error(
                    409,
                    "Hãy đăng nhập bằng tài khoản VietCalendar có mật khẩu và cùng email với tài khoản F-Eco.",
                ));
            }
            let user = if let Some(user) = matching_user {
                user
            } else {
                let name = profile
                    .name
                    .as_deref()
                    .map(str::trim)
                    .filter(|name| !name.is_empty())
                    .unwrap_or(&email);
                let org = q!(db, "INSERT INTO organization(id,name,personal) VALUES(gen_random_uuid()::text,$1,true) RETURNING id", name)
                    .first().unwrap();
                let user = q!(
                    db,
                    format!(
                        "INSERT INTO app_user(org_id,name,email) VALUES($1,$2,lower($3))
                         ON CONFLICT (email) DO NOTHING RETURNING {}",
                        routes::USER
                    ),
                    org["id"],
                    name,
                    email
                )
                .first()
                .ok_or_else(|| error(409, "Email F-Eco vừa được đăng ký trên VietCalendar. Vui lòng thử đăng nhập lại."))?;
                q!(
                    db,
                    "INSERT INTO calendar(owner_id,name,color,org_default,is_primary)
                    VALUES($1,'Lịch cá nhân','#226844','none',true)",
                    user["id"]
                );
                user
            };
            let linked = q!(
                db,
                "INSERT INTO feco_identity(issuer,audience,subject,user_id) VALUES($1,$2,$3,$4)
                ON CONFLICT DO NOTHING",
                self.issuer,
                self.audience,
                profile.sub,
                user["id"]
            );
            if linked.count == 0 {
                return Err(error(
                    409,
                    "Liên kết tài khoản F-Eco vừa thay đổi. Vui lòng thử đăng nhập lại.",
                ));
            }
            user
        };
        let token = routes::session(db, &user).await?;
        tx.commit().await?;
        Ok(json!({"user":clean(user, &["departmentId"]),"accessToken":token}))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::{Json, Router, routing::get};
    use jsonwebtoken::{Algorithm, EncodingKey, Header, encode};
    use tokio::net::TcpListener;

    const TEST_KEY: &str = "302e020100300506032b65700422042087f3831a5c923a92e669b2b21b30276fe95e5840e68faf45984cf8123f162c33";
    const TEST_PUBLIC_KEY: &str = "UqMvgUDHbNGhAnWmw_sqEwwrFXsJcM7Pn9kkQLewq7k";

    #[test]
    fn non_https_dev_issuer_requires_explicit_flag_and_allowlist() {
        // Production strict: non-loopback HTTP is rejected even if allowlist is non-empty without dev flag.
        let strict_hosts = parse_insecure_hosts(None, Some("host.docker.internal"));
        assert!(strict_hosts.is_empty());
        assert!(endpoint("http://host.docker.internal:4444", &strict_hosts).is_err());

        // Dev flag false -> still rejected.
        let disabled_hosts = parse_insecure_hosts(Some("false"), Some("host.docker.internal"));
        assert!(disabled_hosts.is_empty());
        assert!(endpoint("http://host.docker.internal:4444", &disabled_hosts).is_err());

        // Dev flag enabled + allowlisted host -> allowed; other non-https hosts remain rejected.
        let dev_hosts =
            parse_insecure_hosts(Some("true"), Some("host.docker.internal, auth.local"));
        assert!(endpoint("http://host.docker.internal:4444", &dev_hosts).is_ok());
        assert!(endpoint("http://auth.local:8080/api", &dev_hosts).is_ok());
        assert!(endpoint("http://untrusted.example:4444", &dev_hosts).is_err());

        // Feco::new (production default) rejects http://host.docker.internal, whereas new_with_insecure_hosts accepts it.
        assert!(
            Feco::new(
                "http://host.docker.internal:4444".into(),
                "http://host.docker.internal:8080/api",
                "vietcalendar".into(),
                None,
                None,
            )
            .is_err()
        );
        assert!(
            Feco::new_with_insecure_hosts(
                "http://host.docker.internal:4444".into(),
                "http://host.docker.internal:8080/api",
                "vietcalendar".into(),
                None,
                None,
                dev_hosts,
            )
            .is_ok()
        );
    }

    #[tokio::test]
    async fn mock_issuer_jwt_verification_succeeds() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let issuer = format!("http://{}", listener.local_addr().unwrap());
        let discovery = json!({"issuer": issuer, "jwks_uri": format!("{issuer}/keys")});
        let mock = Router::new()
            .route(
                "/.well-known/openid-configuration",
                get(move || async move { Json(discovery) }),
            )
            .route(
                "/keys",
                get(|| async {
                    Json(json!({"keys":[{"kty":"OKP","crv":"Ed25519","alg":"EdDSA","kid":"test-key","x":TEST_PUBLIC_KEY}]}))
                }),
            );
        let task = tokio::spawn(async { axum::serve(listener, mock).await.unwrap() });

        let feco = Feco::new_with_insecure_hosts(
            issuer.clone(),
            &issuer,
            "vietcalendar".into(),
            Some("vietcalendar".into()),
            None,
            parse_insecure_hosts(Some("1"), Some("host.docker.internal")),
        )
        .unwrap();

        let mut header = Header::new(Algorithm::EdDSA);
        header.kid = Some("test-key".into());
        let exp = chrono::Utc::now().timestamp() + 120;
        let token = encode(
            &header,
            &json!({"iss": issuer, "aud": "vietcalendar", "sub": "user-1", "exp": exp}),
            &EncodingKey::from_ed_der(&hex::decode(TEST_KEY).unwrap()),
        )
        .unwrap();

        feco.jwt(&token).await.unwrap();
        task.abort();
    }
}

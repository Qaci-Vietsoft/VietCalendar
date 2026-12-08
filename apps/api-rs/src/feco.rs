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

fn endpoint(value: &str) -> anyhow::Result<Url> {
    let url = Url::parse(value)?;
    let loopback = match url.host() {
        Some(url::Host::Ipv4(ip)) => ip.is_loopback(),
        Some(url::Host::Ipv6(ip)) => ip.is_loopback(),
        Some(url::Host::Domain("localhost")) => true,
        _ => false,
    };
    anyhow::ensure!(
        (url.scheme() == "https" || (url.scheme() == "http" && loopback))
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
        Ok(Some(Self::new(
            issuer,
            &base.ok_or_else(|| anyhow::anyhow!("FECO_SERVER_URL is required"))?,
            audience.ok_or_else(|| anyhow::anyhow!("FECO_AUDIENCE is required"))?,
            client_id,
            introspection.as_deref(),
        )?))
    }

    pub(crate) fn new(
        issuer: String,
        server: &str,
        audience: String,
        client_id: Option<String>,
        introspection: Option<&str>,
    ) -> anyhow::Result<Self> {
        endpoint(&issuer)?;
        Ok(Self {
            discovery: endpoint(&format!(
                "{}/.well-known/openid-configuration",
                issuer.trim_end_matches('/')
            ))?,
            profile: endpoint(server)?.join("/v1/me")?,
            issuer,
            audience,
            client_id,
            introspection: introspection.map(endpoint).transpose()?,
            client: Client::builder()
                .redirect(reqwest::redirect::Policy::none())
                .timeout(Duration::from_secs(8))
                .build()?,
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
            let jwks = endpoint(&metadata.jwks_uri).map_err(|_| unavailable())?;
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
        let existing = q!(
            db,
            format!(
                "SELECT {} FROM app_user WHERE feco_issuer=$1 AND feco_subject=$2",
                routes::USER
            ),
            self.issuer,
            profile.sub
        )
        .first();
        let local = if let Some(token) = link_session {
            Some(q!(db, "SELECT id,email,feco_subject,password_hash IS NOT NULL AS local_password FROM app_user JOIN session ON user_id=id
                WHERE token=digest($1::text,'sha256') AND expires>now()", token)
                .first().ok_or_else(|| error(401, "Sign in locally to link your account"))?)
        } else {
            None
        };
        let user = if let Some(existing) = existing {
            if local
                .as_ref()
                .is_some_and(|local| local["id"] != existing["id"])
            {
                return Err(error(409, "F-Eco identity is already linked"));
            }
            existing
        } else {
            let email = profile
                .email
                .map(|v| v.trim().to_lowercase())
                .filter(|v| profile.email_verified && v.len() <= 254 && valid_email(v))
                .ok_or_else(|| error(403, "F-Eco must provide a verified email"))?;
            if let Some(local) = local {
                if local["email"] != email
                    || local["local_password"] != true
                    || !local["feco_subject"].is_null()
                {
                    return Err(error(
                        409,
                        "Local account cannot be linked to this F-Eco identity",
                    ));
                }
                q!(db, format!("UPDATE app_user SET feco_issuer=$1,feco_subject=$2 WHERE id=$3 RETURNING {}", routes::USER),
                    self.issuer, profile.sub, local["id"]).first().unwrap()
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
                        "INSERT INTO app_user(org_id,name,email,feco_issuer,feco_subject)
                    VALUES($1,$2,$3,$4,$5) RETURNING {}",
                        routes::USER
                    ),
                    org["id"],
                    name,
                    email,
                    self.issuer,
                    profile.sub
                )
                .first()
                .unwrap();
                q!(
                    db,
                    "INSERT INTO calendar(owner_id,name,color,org_default,is_primary)
                    VALUES($1,'Lịch cá nhân','#226844','none',true)",
                    user["id"]
                );
                user
            }
        };
        let token = routes::session(db, &user).await?;
        tx.commit().await?;
        Ok(json!({"user":clean(user, &["departmentId"]),"accessToken":token}))
    }
}

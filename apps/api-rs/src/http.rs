use crate::{
    db::{Result, error, internal},
    feco::Feco,
    routes,
};
use axum::{
    Json, Router,
    body::to_bytes,
    extract::{FromRequestParts, Path, Request, State},
    http::{HeaderValue, Method, StatusCode, header},
    response::{IntoResponse, Response},
    routing::{MethodFilter, get, on},
};
use serde_json::{Map, Value, json};
use sqlx::PgPool;
use std::{
    collections::{HashMap, HashSet},
    path::PathBuf,
    sync::Arc,
};
use tower_http::services::{ServeDir, ServeFile};
use tower_http::set_header::SetResponseHeader;

const LIMIT: usize = 5 * 1024 * 1024;

struct Operation {
    path: String,
    query: jsonschema::Validator,
    arrays: HashSet<String>,
    body: Option<jsonschema::Validator>,
    calendar: bool,
    no_content: bool,
}

fn validator(mut schema: Value, components: &Value) -> anyhow::Result<jsonschema::Validator> {
    schema["components"] = components.clone();
    jsonschema::options()
        .with_draft(jsonschema::Draft::Draft202012)
        .should_validate_formats(true)
        .build(&schema)
        .map_err(|err| anyhow::anyhow!("{err}"))
}

#[derive(Clone)]
pub(crate) struct ApiState {
    pub(crate) pool: PgPool,
    pub(crate) feco: Option<Arc<Feco>>,
    pub(crate) local_auth: bool,
    pub(crate) secure: bool,
}

pub fn app(pool: PgPool, web: Option<PathBuf>) -> anyhow::Result<Router> {
    let feco = Feco::from_env()?.map(Arc::new);
    let local_auth = match std::env::var("AUTH_LOCAL_ENABLED") {
        Ok(value) => value
            .parse::<bool>()
            .map_err(|_| anyhow::anyhow!("AUTH_LOCAL_ENABLED must be true or false"))?,
        Err(std::env::VarError::NotPresent) => feco.is_none(),
        Err(err) => return Err(err.into()),
    };
    let state = ApiState {
        pool,
        feco,
        local_auth,
        secure: std::env::var("PUBLIC_URL").is_ok_and(|url| url.starts_with("https://")),
    };
    router(state, web)
}

pub(crate) fn router(state: ApiState, web: Option<PathBuf>) -> anyhow::Result<Router> {
    let spec: Value = serde_yaml::from_str(include_str!("../../../docs/api-contract.yaml"))?;
    let components = json!({"schemas": spec["components"]["schemas"]});
    let mut app = Router::new().route("/healthz", get(|| async { Json(json!({"ok":true})) }));
    for (path, methods) in spec["paths"].as_object().unwrap() {
        for (method, op) in methods.as_object().unwrap() {
            let filter = match method.as_str() {
                "get" => MethodFilter::GET,
                "post" => MethodFilter::POST,
                "put" => MethodFilter::PUT,
                "delete" => MethodFilter::DELETE,
                _ => anyhow::bail!("Unsupported OpenAPI method {method}"),
            };
            let mut arrays = HashSet::new();
            let mut required = Vec::new();
            let mut properties = Map::new();
            if let Some(params) = op["parameters"].as_array() {
                for p in params.iter().filter(|p| p["in"] == "query") {
                    let name = p["name"].as_str().unwrap();
                    let schema = &p["schema"];
                    if p["required"] == true {
                        required.push(name);
                    }
                    if schema["type"] == "array" {
                        arrays.insert(name.to_owned());
                    }
                    properties.insert(name.to_owned(), schema.clone());
                }
            }
            let query = validator(
                json!({"type":"object","additionalProperties":false,
                "properties":properties,"required":required}),
                &components,
            )?;
            let content = &op["requestBody"]["content"];
            let body = content["application/json"]
                .get("schema")
                .cloned()
                .map(|s| validator(s, &components))
                .transpose()?;
            let operation = Arc::new(Operation {
                path: path.clone(),
                query,
                arrays,
                body,
                calendar: content.get("text/calendar").is_some(),
                no_content: op["responses"].get("204").is_some(),
            });
            app = app.route(
                &format!("/api/v1{path}"),
                on(
                    filter,
                    move |State(state): State<ApiState>, req: Request| {
                        handle(state, operation.clone(), req)
                    },
                ),
            );
        }
    }
    let not_found = || async { error(404, "Not found") };
    app = app
        .route("/api/{*rest}", axum::routing::any(not_found))
        .method_not_allowed_fallback(not_found);
    if let Some(web) = web {
        let shell = SetResponseHeader::overriding(
            ServeFile::new(web.join("index.html")),
            header::CACHE_CONTROL,
            HeaderValue::from_static("no-store"),
        );
        app = app.fallback_service(ServeDir::new(&web).fallback(shell));
    } else {
        app = app.fallback(not_found);
    }
    Ok(app.with_state(state))
}

async fn handle(state: ApiState, op: Arc<Operation>, req: Request) -> Result<Response> {
    let (mut parts, body) = req.into_parts();
    let mut query = Map::new();
    for (k, v) in url::form_urlencoded::parse(parts.uri.query().unwrap_or("").as_bytes()) {
        let key = k.into_owned();
        if op.arrays.contains(&key) || query.contains_key(&key) {
            let entry = query.entry(key).or_insert_with(|| json!([]));
            if !entry.is_array() {
                *entry = json!([entry.clone()]);
            }
            entry.as_array_mut().unwrap().push(json!(v));
        } else {
            query.insert(key, json!(v));
        }
    }
    let query = Value::Object(query);
    op.query
        .validate(&query)
        .map_err(|e| error(400, e.to_string()))?;

    let id = if op.path.contains('{') {
        let Path(params) = Path::<HashMap<String, String>>::from_request_parts(&mut parts, &())
            .await
            .map_err(|e| error(400, e.to_string()))?;
        params.into_values().next().unwrap_or_default()
    } else {
        String::new()
    };

    let input = if op.body.is_some() || op.calendar {
        let media_type = parts
            .headers
            .get(header::CONTENT_TYPE)
            .and_then(|v| v.to_str().ok())
            .unwrap_or("")
            .split(';')
            .next()
            .unwrap_or("")
            .trim();
        if op.calendar && media_type != "text/calendar" {
            return Err(error(422, "Expected text/calendar"));
        }
        if !op.calendar && media_type != "application/json" {
            return Err(error(415, "Unsupported media type"));
        }
        let bytes = to_bytes(body, if op.calendar { LIMIT } else { 1024 * 1024 })
            .await
            .map_err(|_| error(413, "Request body too large"))?;
        if op.calendar {
            json!(std::str::from_utf8(&bytes).map_err(|_| error(422, "Invalid calendar encoding"))?)
        } else {
            let value = serde_json::from_slice(&bytes).map_err(|_| error(400, "Invalid JSON"))?;
            op.body.as_ref().unwrap().validate(&value).map_err(|e| {
                if op.path == "/auth/feco/exchange" {
                    error(400, "Invalid exchange request")
                } else {
                    error(400, e.to_string())
                }
            })?;
            value
        }
    } else {
        Value::Null
    };

    let method = if parts.method == Method::HEAD {
        Method::GET
    } else {
        parts.method
    };
    let read = method == Method::GET;
    if !read && let Some(origin) = parts.headers.get(header::ORIGIN) {
        let host = parts
            .headers
            .get(header::HOST)
            .and_then(|v| v.to_str().ok())
            .or_else(|| parts.uri.authority().map(|a| a.as_str()))
            .unwrap_or("");
        let scheme = if state.secure { "https" } else { "http" };
        if origin != &format!("{scheme}://{host}") {
            return Err(error(403, "Cross-origin write rejected"));
        }
    }
    let token = if let Some(value) = parts.headers.get(header::AUTHORIZATION) {
        value
            .to_str()
            .ok()
            .and_then(|v| v.split_once(' '))
            .filter(|(scheme, _)| scheme.eq_ignore_ascii_case("bearer"))
            .map(|(_, token)| token)
            .filter(|token| valid_session(token))
            .ok_or_else(|| error(401, "Invalid bearer session"))?
    } else {
        parts
            .headers
            .get(header::COOKIE)
            .and_then(|v| v.to_str().ok())
            .unwrap_or("")
            .split(';')
            .filter_map(|piece| piece.trim_start().strip_prefix("vc_session="))
            .find(|token| valid_session(token))
            .unwrap_or("")
    };

    if op.path == "/auth/feco/exchange" {
        let feco = state
            .feco
            .as_ref()
            .ok_or_else(|| error(503, "F-Eco authentication unavailable"))?;
        let link = (input["linkExisting"] == true).then_some(token);
        let session = feco
            .exchange(&state.pool, crate::db::text(&input["accessToken"]), link)
            .await?;
        let mut response = Json(session).into_response();
        response
            .headers_mut()
            .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
        return Ok(response);
    }
    if matches!(op.path.as_str(), "/auth/register" | "/auth/login") {
        if !state.local_auth {
            return Err(error(403, "Local authentication disabled"));
        }
        let (user, token) =
            routes::auth(&state.pool, op.path.ends_with("register"), &input).await?;
        let secure = if state.secure { "; Secure" } else { "" };
        let cookie =
            format!("vc_session={token}; Path=/; HttpOnly; SameSite=Lax; Max-Age=1209600{secure}");
        let mut response = Json(user).into_response();
        response
            .headers_mut()
            .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
        response.headers_mut().insert(
            header::SET_COOKIE,
            HeaderValue::from_str(&cookie).map_err(internal)?,
        );
        return Ok(response);
    }
    let mut tx = state.pool.begin().await?;
    if read {
        sqlx::query("SET TRANSACTION ISOLATION LEVEL REPEATABLE READ READ ONLY")
            .execute(&mut *tx)
            .await?;
    } else if !op.calendar && op.path != "/auth/logout" {
        sqlx::query("SELECT pg_advisory_xact_lock(1341614676)")
            .execute(&mut *tx)
            .await?;
    }
    let mut request = routes::Call {
        path: &op.path,
        method: method.as_str(),
        id: &id,
        query: &query,
        input,
        token,
        cookie: None,
    };
    let data = routes::dispatch(&mut tx, &mut request).await?;
    tx.commit().await?;
    let mut response = if op.no_content {
        StatusCode::NO_CONTENT.into_response()
    } else if op.path == "/calendars/{id}/export" {
        let filename = HeaderValue::from_str(&format!("attachment; filename=\"{id}.ics\""))
            .map_err(internal)?;
        (
            [
                (
                    header::CONTENT_TYPE,
                    HeaderValue::from_static("text/calendar; charset=utf-8"),
                ),
                (header::CONTENT_DISPOSITION, filename),
            ],
            data.as_str().unwrap_or("").to_owned(),
        )
            .into_response()
    } else {
        Json(data).into_response()
    };
    if let Some(mut cookie) = request.cookie {
        if state.secure {
            cookie.push_str("; Secure");
        }
        response.headers_mut().insert(
            header::SET_COOKIE,
            HeaderValue::from_str(&cookie).map_err(internal)?,
        );
    }
    if ["/public/", "/bookings/", "/invites/"]
        .iter()
        .any(|p| op.path.starts_with(p))
    {
        response
            .headers_mut()
            .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    }
    Ok(response)
}

fn valid_session(token: &str) -> bool {
    token.len() == 64
        && token
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

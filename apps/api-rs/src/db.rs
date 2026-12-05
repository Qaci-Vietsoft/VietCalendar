use axum::{
    Json,
    http::StatusCode,
    response::{IntoResponse, Response},
};
use chrono::{DateTime, NaiveDate, SecondsFormat, Utc};
use serde_json::{Map, Value, json};
use sqlx::{
    Column, Either, Executor, PgConnection, PgPool, Row, Statement, TypeInfo,
    postgres::PgArguments, types::Json as SqlJson,
};
use std::fmt::Display;

pub type Result<T> = std::result::Result<T, Error>;
pub type Db = PgConnection;

#[derive(Debug)]
pub struct Error(pub u16, pub String);

pub fn error(status: u16, message: impl Into<String>) -> Error {
    Error(status, message.into())
}

pub fn internal(detail: impl Display) -> Error {
    eprintln!("{detail}");
    error(500, "Internal error")
}

impl From<sqlx::Error> for Error {
    fn from(err: sqlx::Error) -> Self {
        match err.as_database_error().and_then(|e| e.code()).as_deref() {
            Some("23505") => error(409, "Already exists"),
            Some("23P01") => error(409, "Time already reserved"),
            _ => internal(err),
        }
    }
}

impl IntoResponse for Error {
    fn into_response(self) -> Response {
        (
            StatusCode::from_u16(self.0).unwrap(),
            Json(json!({"code": format!("HTTP_{}", self.0), "message": self.1})),
        )
            .into_response()
    }
}

pub fn text(v: &Value) -> &str {
    v.as_str().unwrap_or("")
}

pub fn items(v: &Value) -> &[Value] {
    v.as_array().map(Vec::as_slice).unwrap_or_default()
}

pub fn int(v: &Value) -> i64 {
    v.as_i64().unwrap_or_default()
}

pub fn flag(v: &Value) -> bool {
    v.as_bool().unwrap_or_default()
}

pub fn clean(mut v: Value, keys: &[&str]) -> Value {
    for &key in keys {
        if v[key].is_null() {
            v.as_object_mut().unwrap().remove(key);
        }
    }
    v
}

pub fn strip(mut v: Value, keys: &[&str]) -> Value {
    for &key in keys {
        v.as_object_mut().unwrap().remove(key);
    }
    v
}

pub fn required(row: Option<Value>, message: &str) -> Result<Value> {
    row.ok_or_else(|| error(404, message))
}

pub struct Rows {
    pub rows: Vec<Value>,
    pub count: u64,
}

impl Rows {
    pub fn first(self) -> Option<Value> {
        self.rows.into_iter().next()
    }
}

pub fn iso(ms: i64) -> Result<String> {
    DateTime::from_timestamp_millis(ms)
        .map(|d| d.to_rfc3339_opts(SecondsFormat::Millis, true))
        .ok_or_else(|| error(422, "Date-time out of range"))
}

pub fn token() -> String {
    hex::encode(rand::random::<[u8; 32]>())
}

pub fn valid_email(email: &str) -> bool {
    email
        .split_once('@')
        .is_some_and(|(a, b)| !a.is_empty() && !b.is_empty() && !b.contains('@'))
        && !email.chars().any(char::is_whitespace)
}

// The contract validates and supplies JSON values. PostgreSQL determines the
// wire types of the placeholders from each static statement.
pub async fn query(db: &mut Db, sql: &str, values: Value) -> Result<Rows> {
    let statement = db.prepare(sql).await?;
    let Some(Either::Left(types)) = statement.parameters() else {
        return Err(internal("PostgreSQL did not describe query parameters"));
    };
    let values = items(&values);
    if values.len() != types.len() {
        return Err(internal(format!("Incorrect argument count: {sql}")));
    }
    let mut query = sqlx::query_with(sql, PgArguments::default());
    for (value, ty) in values.iter().zip(types) {
        let string = value.as_str();
        query = match ty.name() {
            "TEXT" | "VARCHAR" => query.bind(string),
            "BOOL" => query.bind(value.as_bool()),
            "INT4" => query.bind(value.as_i64().and_then(|n| i32::try_from(n).ok())),
            "INT8" => query.bind(value.as_i64()),
            "JSON" | "JSONB" => query.bind((!value.is_null()).then_some(SqlJson(value))),
            "TEXT[]" => query.bind(
                value
                    .as_array()
                    .map(|a| a.iter().map(text).collect::<Vec<_>>()),
            ),
            "TIMESTAMPTZ" => query.bind(
                string
                    .map(str::parse::<DateTime<Utc>>)
                    .transpose()
                    .map_err(internal)?,
            ),
            "DATE" => query.bind(
                string
                    .map(str::parse::<NaiveDate>)
                    .transpose()
                    .map_err(internal)?,
            ),
            "UUID" => query.bind(
                string
                    .map(str::parse::<uuid::Uuid>)
                    .transpose()
                    .map_err(internal)?,
            ),
            kind => {
                return Err(internal(format!(
                    "Unsupported parameter type {kind}: {sql}"
                )));
            }
        };
    }
    // SELECT and RETURNING queries carry column metadata, including CTEs.
    if statement.columns().is_empty() {
        return Ok(Rows {
            rows: vec![],
            count: query.execute(db).await?.rows_affected(),
        });
    }
    let mut rows = Vec::new();
    for row in query.fetch_all(db).await? {
        let mut out = Map::new();
        macro_rules! decode {
            ($i:expr, $ty:ty) => {{ json!(row.try_get::<Option<$ty>, _>($i)?) }};
        }
        for (i, col) in row.columns().iter().enumerate() {
            let value = match col.type_info().name() {
                "TEXT" | "VARCHAR" => decode!(i, String),
                "BOOL" => decode!(i, bool),
                "INT4" => decode!(i, i32),
                "INT8" => decode!(i, i64),
                "JSON" | "JSONB" => row
                    .try_get::<Option<SqlJson<Value>>, _>(i)?
                    .map_or(Value::Null, |v| v.0),
                "TEXT[]" => decode!(i, Vec<String>),
                "TIMESTAMPTZ" => json!(
                    row.try_get::<Option<DateTime<Utc>>, _>(i)?
                        .map(|v| iso(v.timestamp_millis()))
                        .transpose()?
                ),
                "UUID" => json!(
                    row.try_get::<Option<uuid::Uuid>, _>(i)?
                        .map(|v| v.to_string())
                ),
                kind => return Err(internal(format!("Unsupported result type {kind}: {sql}"))),
            };
            out.insert(col.name().into(), value);
        }
        rows.push(Value::Object(out));
    }
    Ok(Rows {
        count: rows.len() as u64,
        rows,
    })
}

macro_rules! q {
    ($db:expr, $sql:expr $(, $value:expr)* $(,)?) => {
        $crate::db::query($db, &$sql, serde_json::json!([$($value),*])).await?
    };
}
pub(crate) use q;

pub async fn migrate(pool: &PgPool, seed: bool) -> anyhow::Result<()> {
    let mut tx = pool.begin().await?;
    sqlx::query("SELECT pg_advisory_xact_lock(1341614675)")
        .execute(&mut *tx)
        .await?;
    sqlx::query("CREATE TABLE IF NOT EXISTS schema_migrations (name text PRIMARY KEY)")
        .execute(&mut *tx)
        .await?;
    let applied: Vec<String> = sqlx::query_scalar("SELECT name FROM schema_migrations")
        .fetch_all(&mut *tx)
        .await?;
    macro_rules! migrations {
        ($($name:literal),*) => {[
            $(($name, include_str!(concat!("../migrations/", $name)))),*
        ]};
    }
    for (name, source) in migrations!(
        "001_initial.sql",
        "002_calendar.sql",
        "003_group_name.sql",
        "004_invitations.sql",
        "005_resources_schedules.sql",
        "006_tasks_alarms_import.sql",
        "007_review_fixes.sql"
    ) {
        if applied.iter().any(|n| n == name) {
            continue;
        }
        sqlx::raw_sql(source).execute(&mut *tx).await?;
        sqlx::query("INSERT INTO schema_migrations(name) VALUES($1)")
            .bind(name)
            .execute(&mut *tx)
            .await?;
    }
    if seed {
        sqlx::raw_sql(include_str!("../seed.sql"))
            .execute(&mut *tx)
            .await?;
    }
    tx.commit().await?;
    Ok(())
}

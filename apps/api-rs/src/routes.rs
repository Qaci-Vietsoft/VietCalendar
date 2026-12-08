use crate::{availability, db::*, events, holidays, ics, invitations, schedules, time};
use serde_json::{Value, json};
use std::collections::HashMap;

pub(crate) const USER: &str = r#"id,name,email,department_id AS "departmentId",CASE WHEN admin THEN 'admin' ELSE 'member' END AS "orgRole""#;

pub struct Call<'a> {
    pub path: &'a str,
    pub method: &'a str,
    pub id: &'a str,
    pub query: &'a Value,
    pub input: Value,
    pub token: &'a str,
    pub cookie: Option<String>,
}

pub async fn calendars(db: &mut Db, user: &str) -> Result<Vec<Value>> {
    Ok(q!(db, r#"SELECT c.id,c.name,color,owner_id AS "ownerId",org_default::text AS "orgDefault",is_primary AS primary,
 CASE WHEN owner_id=$1 THEN 'manage'::permission ELSE greatest(CASE WHEN owner.org_id=viewer.org_id THEN org_default ELSE 'none'::permission END,(SELECT max(role) FROM calendar_grant g WHERE g.calendar_id=c.id AND ((principal_type='user' AND principal_id=$1) OR (principal_type='group' AND principal_id IN (SELECT group_id FROM group_member WHERE user_id=$1))))) END::text AS "effectiveRole"
 FROM calendar c JOIN app_user owner ON owner.id=c.owner_id JOIN app_user viewer ON viewer.id=$1 ORDER BY c.name,c.id"#, user).rows)
}

pub fn rank(role: &Value) -> usize {
    ["none", "busy", "details", "edit", "manage"]
        .iter()
        .position(|r| role == *r)
        .unwrap_or_default()
}

pub async fn access(db: &mut Db, user: &str, id: &str, needed: usize) -> Result<Value> {
    let calendar = calendars(db, user)
        .await?
        .into_iter()
        .find(|c| c["id"] == id && rank(&c["effectiveRole"]) > 0)
        .ok_or_else(|| error(404, "Calendar unavailable"))?;
    if rank(&calendar["effectiveRole"]) < needed {
        return Err(error(403, "Insufficient calendar access"));
    }
    Ok(calendar)
}

pub async fn auth(pool: &sqlx::PgPool, register: bool, input: &Value) -> Result<(Value, String)> {
    // Keep password work from consuming the connections needed by other routes.
    static PASSWORD_WORK: tokio::sync::Semaphore = tokio::sync::Semaphore::const_new(4);
    let email = text(&input["email"]).trim().to_lowercase();
    let password = text(&input["password"]);
    if email.is_empty() || password.is_empty() {
        return Err(error(422, "Email and password required"));
    }
    let permit = PASSWORD_WORK.acquire().await.map_err(internal)?;
    let user_or_hash = if register {
        let name = text(&input["name"]);
        if name.trim().is_empty() {
            return Err(error(422, "Name required"));
        }
        let hash: String = sqlx::query_scalar(
            "SELECT crypt(encode(digest($1::text,'sha256'),'hex'),gen_salt('bf',10))",
        )
        .bind(password)
        .fetch_one(pool)
        .await?;
        json!(hash)
    } else {
        let mut conn = pool.acquire().await?;
        q!(&mut *conn, format!("SELECT {USER} FROM app_user WHERE email=$1 AND password_hash=crypt(encode(digest($2::text,'sha256'),'hex'),password_hash)"), email, password)
            .first().ok_or_else(|| error(401, "Invalid credentials"))?
    };
    drop(permit);
    let mut tx = pool.begin().await?;
    let db = &mut *tx;
    let user = if register {
        // Serialize local registration with F-Eco account creation and linking.
        q!(db, "SELECT pg_advisory_xact_lock(1341614676)::text AS lock");
        let user = q!(
            db,
            format!(
                "INSERT INTO app_user(email,password_hash,name) VALUES($1,$2,$3) RETURNING {USER}"
            ),
            email,
            user_or_hash,
            input["name"]
        )
        .first()
        .unwrap();
        q!(
            db,
            "INSERT INTO calendar(owner_id,name,color,org_default,is_primary) VALUES($1,'Lịch cá nhân','#226844','busy',true)",
            user["id"]
        );
        user
    } else {
        user_or_hash
    };
    let token = session(db, &user).await?;
    tx.commit().await?;
    Ok((clean(user, &["departmentId"]), token))
}

pub async fn session(db: &mut Db, user: &Value) -> Result<String> {
    let token = token();
    q!(
        db,
        "INSERT INTO session(token,user_id) VALUES(digest($1::text,'sha256'),$2)",
        token,
        user["id"]
    );
    Ok(token)
}

pub async fn dispatch(db: &mut Db, req: &mut Call<'_>) -> Result<Value> {
    let Call {
        path,
        method: m,
        id,
        query,
        input,
        token,
        ..
    } = req;
    let (path, m, id) = (*path, *m, *id);
    match path {
        "/public/{slug}/bookings" => return schedules::book(db, id, input).await,
        "/public/{slug}" | "/public/{slug}/slots" => {
            return schedules::public(db, id, path.ends_with("/slots").then_some(*query)).await;
        }
        "/bookings/{token}" => return schedules::manage(db, m, id, input).await,
        _ if path.starts_with("/invites/") => {
            return invitations::invitation(
                db,
                path,
                id,
                input,
                (!input.is_null() && !token.is_empty()).then_some(*token),
            )
            .await;
        }
        _ => {}
    }
    let user = q!(db, format!("SELECT {USER},settings,org_id FROM app_user JOIN session ON user_id=id WHERE token=digest($1::text,'sha256') AND expires>now()"),
        token).first().ok_or_else(|| error(401, "Sign in required"))?;
    let uid = text(&user["id"]);
    let org = text(&user["org_id"]);
    let search = text(&query["search"]).trim();
    match path {
        "/auth/logout" => {
            q!(db, "DELETE FROM session WHERE token=digest($1::text,'sha256')", token);
            req.cookie = Some("vc_session=; Path=/; HttpOnly; SameSite=Lax; Max-Age=0".into());
            Ok(Value::Null)
        }
        "/me" => Ok(clean(strip(user, &["org_id", "settings"]), &["departmentId"])),
        "/me/settings" => {
            if m == "GET" { return Ok(user["settings"].clone()); }
            time::zone(text(&input["timezone"]))?;
            icu_locale_core::Locale::try_from_str(text(&input["locale"]))
                .map_err(|_| error(422, "Invalid locale"))?;
            time::validate_hours(&input["workingHours"])?;
            q!(db, "UPDATE app_user SET settings=$2 WHERE id=$1", uid, input);
            Ok(input.clone())
        }
        "/directory/people" => Ok(json!(q!(db, format!(r#"SELECT {USER} FROM app_user WHERE org_id=$1 AND
            (strpos(lower(name),lower($2))>0 OR strpos(lower(email),lower($2))>0 OR EXISTS(SELECT FROM department d
            WHERE d.id=department_id AND strpos(lower(d.name),lower($2))>0)) ORDER BY name,id"#), org, search)
            .rows.into_iter().map(|r| clean(r, &["departmentId"])).collect::<Vec<_>>())),
        "/directory/groups" => Ok(json!(q!(db, r#"SELECT g.id,g.name,ARRAY(SELECT u.id FROM group_member m JOIN app_user u ON u.id=m.user_id
            WHERE m.group_id=g.id AND u.org_id=g.org_id ORDER BY u.id) AS "memberIds" FROM org_group g
            WHERE g.org_id=$1 AND strpos(lower(g.name),lower($2))>0 ORDER BY g.name,g.id"#, org, search).rows)),
        "/directory/departments" => Ok(json!(q!(db, "SELECT id,name FROM department WHERE org_id=$1 AND strpos(lower(name),lower($2))>0 ORDER BY name,id", org, search).rows)),
        "/calendars/{id}/export" => {
            access(db, uid, id, 2).await?;
            Ok(json!(ics::export(db, id).await?))
        }
        "/calendars/{id}/import" => {
            access(db, uid, id, 3).await?;
            ics::import(db, uid, id, text(input).to_owned(), text(&user["settings"]["timezone"]).to_owned()).await
        }
        "/calendars" | "/calendars/{id}" | "/calendars/{id}/acl" => calendar_route(db, uid, path, m, id, input).await,
        "/contacts" | "/contacts/{id}" => contacts(db, uid, m, id, input, search).await,
        "/tasks" | "/tasks/{id}" => tasks(db, uid, m, id, input).await,
        "/notifications" | "/notifications/{id}/read" => notifications(db, uid, m, id).await,
        "/resources" => Ok(json!(q!(db, r#"SELECT id,calendar_id AS "calendarId",name,kind,capacity,floor,equipment FROM resource
            WHERE org_id=$1 ORDER BY kind DESC,floor,name,id"#, org).rows)),
        "/schedules" | "/schedules/{id}" => schedules::route(db, uid, m, id, input).await,
        "/availability" | "/suggestions" => availability::route(db, uid, org, input, path == "/suggestions").await,
        "/events/{id}/attendees" => invitations::attendees(db, id, uid).await,
        "/events/{id}/rsvp" | "/events/{id}/proposal" => invitations::invitation(db, path, id, input, Some(uid)).await,
        "/events" | "/events/{id}" => events::route(db, uid, org, m, id, input, query).await,
        "/occurrences" => events::occurrences(db, uid, query).await,
        "/almanac" => almanac(db, query, &user["settings"]).await,
        "/adjustments" | "/adjustments/{id}" => adjustments(db, m, id, input, user["orgRole"] == "admin").await,
        _ => Err(error(404, "Not found")),
    }
}

async fn calendar_route(
    db: &mut Db,
    user: &str,
    path: &str,
    m: &str,
    id: &str,
    input: &Value,
) -> Result<Value> {
    if id.is_empty() && m == "GET" {
        return Ok(json!(
            calendars(db, user)
                .await?
                .into_iter()
                .filter(|c| rank(&c["effectiveRole"]) > 0)
                .map(|c| strip(c, &["primary"]))
                .collect::<Vec<_>>()
        ));
    }
    let c = if id.is_empty() {
        Value::Null
    } else {
        access(db, user, id, 4).await?
    };
    if path.ends_with("/acl") {
        if m == "GET" {
            return Ok(json!(q!(db, r#"SELECT principal_type AS "principalType",principal_id AS "principalId",role::text FROM calendar_grant
                WHERE calendar_id=$1 ORDER BY principal_type,principal_id"#, id).rows));
        }
        q!(db, "DELETE FROM calendar_grant WHERE calendar_id=$1", id);
        for g in items(input) {
            let table = if g["principalType"] == "user" {
                "app_user"
            } else {
                "org_group"
            };
            if q!(db, format!("INSERT INTO calendar_grant SELECT $1,$2,id,$4::text::permission FROM {table} WHERE id=$3"),
                id, g["principalType"], g["principalId"], g["role"]).count == 0 {
                return Err(error(422, "Unknown principal"));
            }
        }
        return Ok(Value::Null);
    }
    if m == "DELETE" {
        if c["ownerId"] != user
            || flag(&c["primary"])
            || q!(db, "SELECT id FROM resource WHERE calendar_id=$1", id).count > 0
        {
            return Err(error(403, "Calendar protected"));
        }
        schedules::cancel_calendar(db, id).await?;
        for event in q!(db, "SELECT id,body FROM event WHERE calendar_id=$1", id).rows {
            events::delete(db, text(&event["id"]), &event["body"]).await?;
        }
        q!(db, "DELETE FROM calendar WHERE id=$1", id);
        return Ok(Value::Null);
    }
    let key = if id.is_empty() {
        q!(db, "INSERT INTO calendar(name,color,org_default,owner_id) VALUES($1,$2,$3::text::permission,$4) RETURNING id",
            input["name"], input["color"], input["orgDefault"], user).first().unwrap()["id"].clone()
    } else {
        q!(
            db,
            "UPDATE calendar SET name=$1,color=$2,org_default=$3::text::permission WHERE id=$4",
            input["name"],
            input["color"],
            input["orgDefault"],
            id
        );
        json!(id)
    };
    Ok(strip(
        required(
            calendars(db, user)
                .await?
                .into_iter()
                .find(|c| c["id"] == key),
            "Calendar unavailable",
        )?,
        &["primary"],
    ))
}

async fn contacts(
    db: &mut Db,
    user: &str,
    m: &str,
    id: &str,
    input: &Value,
    search: &str,
) -> Result<Value> {
    match m {
        "GET" => Ok(json!(q!(db, "SELECT id,name,email FROM contact WHERE owner_id=$1 AND (strpos(lower(name),lower($2))>0 OR strpos(email,lower($2))>0) ORDER BY name,email", user, search).rows)),
        "DELETE" => changed(q!(db, "DELETE FROM contact WHERE id=$1 AND owner_id=$2", id, user), "Contact unavailable"),
        _ => {
            let name = text(&input["name"]).trim();
            let email = text(&input["email"]).trim().to_lowercase();
            if name.is_empty() || !valid_email(&email) { return Err(error(422, "Name and email required")); }
            let rows = if id.is_empty() {
                q!(db, "INSERT INTO contact(owner_id,name,email) VALUES($1,$2,$3) RETURNING id,name,email", user, name, email)
            } else {
                q!(db, "UPDATE contact SET name=$3,email=$4 WHERE id=$1 AND owner_id=$2 RETURNING id,name,email", id, user, name, email)
            };
            required(rows.first(), "Contact unavailable")
        }
    }
}

pub fn changed(rows: Rows, message: &str) -> Result<Value> {
    if rows.count == 0 {
        Err(error(404, message))
    } else {
        Ok(Value::Null)
    }
}

async fn tasks(db: &mut Db, user: &str, m: &str, id: &str, input: &Value) -> Result<Value> {
    let fields = "id,title,done,due,reminder";
    match m {
        "GET" => Ok(json!(q!(db, format!("SELECT {fields} FROM task WHERE owner_id=$1 ORDER BY done,due NULLS LAST,created_at,id"), user)
            .rows.into_iter().map(|r| clean(r, &["due", "reminder"])).collect::<Vec<_>>())),
        "DELETE" => changed(q!(db, "DELETE FROM task WHERE id=$1 AND owner_id=$2", id, user), "Task unavailable"),
        _ => {
            let title = text(&input["title"]).trim();
            if title.is_empty() { return Err(error(422, "Title required")); }
            for key in ["due", "reminder"] {
                if let Some(v) = input[key].as_str() { time::instant(v)?; }
            }
            let rows = if id.is_empty() {
                q!(db, format!("INSERT INTO task(owner_id,title,done,due,reminder) VALUES($1,$2,$3,$4,$5) RETURNING {fields}"),
                    user, title, input["done"], input["due"], input["reminder"])
            } else {
                q!(db, format!("UPDATE task SET title=$2,done=$3,due=$4,reminder=$5 WHERE owner_id=$1 AND id=$6 RETURNING {fields}"),
                    user, title, input["done"], input["due"], input["reminder"], id)
            };
            Ok(clean(required(rows.first(), "Task unavailable")?, &["due", "reminder"]))
        }
    }
}

async fn notifications(db: &mut Db, user: &str, m: &str, id: &str) -> Result<Value> {
    if m == "GET" {
        return Ok(json!(
            q!(
                db,
                r#"SELECT id,message,created_at AS "createdAt",read,event_id AS "eventId"
            FROM notification WHERE user_id=$1 ORDER BY created_at DESC,id LIMIT 200"#,
                user
            )
            .rows
            .into_iter()
            .map(|r| clean(r, &["eventId"]))
            .collect::<Vec<_>>()
        ));
    }
    changed(
        q!(
            db,
            "UPDATE notification SET read=true WHERE id=$1 AND user_id=$2",
            id,
            user
        ),
        "Notification unavailable",
    )
}

async fn adjustments(db: &mut Db, m: &str, id: &str, input: &Value, admin: bool) -> Result<Value> {
    if m == "GET" {
        return Ok(json!(
            q!(db, "SELECT * FROM day_adjustment ORDER BY date").rows
        ));
    }
    if !admin {
        return Err(error(403, "Administrator required"));
    }
    if m == "DELETE" {
        return changed(
            q!(db, "DELETE FROM day_adjustment WHERE id=$1", id),
            "Adjustment unavailable",
        );
    }
    let rows = if id.is_empty() {
        q!(
            db,
            "INSERT INTO day_adjustment(date,kind,label) VALUES($1,$2,$3) RETURNING *",
            input["date"],
            input["kind"],
            input["label"]
        )
    } else {
        q!(
            db,
            "UPDATE day_adjustment SET date=$1,kind=$2,label=$3 WHERE id=$4 RETURNING *",
            input["date"],
            input["kind"],
            input["label"],
            id
        )
    };
    required(rows.first(), "Adjustment unavailable")
}

async fn almanac(db: &mut Db, query: &Value, settings: &Value) -> Result<Value> {
    let start = text(&query["start"]);
    let end = text(&query["end"]);
    let mut day = time::date(start)?;
    let last = time::date(end)?;
    if day >= last || (last - day).num_days() > 366 || start < "1900-01-01" || end > "2100-01-01" {
        return Err(error(422, "Unsupported almanac range"));
    }
    let changes: HashMap<_, _> = q!(
        db,
        "SELECT date,label FROM day_adjustment WHERE date >= $1 AND date < $2",
        start,
        end
    )
    .rows
    .into_iter()
    .map(|r| (text(&r["date"]).to_owned(), r["label"].clone()))
    .collect();
    let mut days = Vec::new();
    while day < last {
        days.push(holidays::almanac(
            day,
            flag(&settings["showSolarTerms"]),
            flag(&settings["showAuspicious"]),
            changes.get(&day.to_string()).and_then(Value::as_str),
        )?);
        day = day.succ_opt().unwrap();
    }
    Ok(json!(days))
}

use crate::{db::*, routes::access, time};
use serde_json::{Value, json};
use std::collections::BTreeSet;

pub async fn invitation(
    db: &mut Db,
    path: &str,
    id: &str,
    input: &Value,
    user: Option<&str>,
) -> Result<Value> {
    let base = "SELECT a.*,e.body,u.email AS organizer FROM attendee a JOIN event e ON e.id=a.event_id JOIN app_user u ON u.id=e.organizer_id WHERE";
    let public = path.starts_with("/invites/");
    let mut guest = required(if public {
        q!(db, format!("{base} (a.event_id,a.email) IN (SELECT event_id,email FROM invitation_link WHERE digest=digest($1::text,'sha256'))"), id)
    } else {
        q!(db, format!("{base} event_id=$1 AND a.user_id=$2"), id, user)
    }.first(), "Invitation unavailable")?;
    if public && let Some(session) = user {
        q!(
            db,
            "UPDATE attendee a SET user_id=u.id FROM app_user u JOIN session s ON s.user_id=u.id
            WHERE a.event_id=$1 AND a.email=$2 AND a.email=u.email AND a.user_id IS NULL
            AND s.token=digest($3::text,'sha256') AND s.expires>now()",
            guest["event_id"],
            guest["email"],
            session
        );
    }
    if path.ends_with("/rsvp") && !input.is_null() {
        q!(
            db,
            "UPDATE attendee SET answer=$3,note=$4 WHERE event_id=$1 AND email=$2",
            guest["event_id"],
            guest["email"],
            input["answer"],
            input["note"]
        );
        guest["answer"] = input["answer"].clone();
        guest["note"] = input["note"].clone();
    } else if path.ends_with("/proposal") {
        let mut body = strip(guest["body"].clone(), &["repeat"]);
        body["when"] = input.clone();
        time::validate(&body)?;
        q!(
            db,
            "UPDATE attendee SET proposal=$3 WHERE event_id=$1 AND email=$2",
            guest["event_id"],
            guest["email"],
            input
        );
        return Ok(Value::Null);
    }
    Ok(clean(
        json!({"title":guest["body"]["title"],"when":guest["body"]["when"],"location":guest["body"]["location"],
        "organizer":guest["organizer"],"proposal":guest["proposal"],"answer":guest["answer"],"note":guest["note"]}),
        &["location", "proposal"],
    ))
}

pub async fn attendees(db: &mut Db, id: &str, user: &str) -> Result<Value> {
    let event = required(
        q!(
            db,
            "SELECT organizer_id,calendar_id FROM event WHERE id=$1",
            id
        )
        .first(),
        "Event unavailable",
    )?;
    if event["organizer_id"] != user {
        access(db, user, text(&event["calendar_id"]), 3).await?;
    }
    Ok(json!(
        q!(
            db,
            "SELECT email,answer,note,proposal FROM attendee WHERE event_id=$1 ORDER BY email",
            id
        )
        .rows
        .into_iter()
        .map(|r| clean(r, &["proposal"]))
        .collect::<Vec<_>>()
    ))
}

pub async fn notify(
    db: &mut Db,
    id: &str,
    body: &Value,
    cancel: bool,
    key: Option<&str>,
    following: bool,
) -> Result<()> {
    let event = q!(db, "UPDATE event SET sequence=sequence+1 FROM app_user u WHERE event.id=$1 AND event.organizer_id=u.id
        RETURNING uid,sequence,stop_key,event.body AS old_body,u.email AS organizer", id).first().unwrap();
    let previous = q!(db, "SELECT email FROM attendee WHERE event_id=$1", id).rows;
    let previous: BTreeSet<_> = previous.iter().map(|r| text(&r["email"])).collect();
    let current: BTreeSet<_> = items(&body["guests"])
        .iter()
        .map(|g| text(&g["email"]))
        .collect();
    if !cancel && key.is_some() && current != previous {
        return Err(error(422, "Change guests for the whole series"));
    }
    let exceptions = if !cancel && key.is_none() && !current.is_empty() {
        json!(crate::events::overrides(db, id).await?)
    } else {
        Value::Null
    };
    let recipients = if cancel && key.is_some() {
        previous.clone()
    } else {
        previous.union(&current).copied().collect()
    };
    for email in recipients {
        let removed = cancel || !current.contains(email);
        let token = if removed { None } else { Some(token()) };
        if let Some(token) = &token {
            q!(
                db,
                "INSERT INTO attendee(event_id,email,user_id,approval_status)
                SELECT e.id,lower($2),u.id,
                  CASE
                    WHEN u.id IS NULL THEN 'trusted'
                    WHEN u.org_id = organizer.org_id THEN 'trusted'
                    WHEN EXISTS (SELECT 1 FROM contact c WHERE c.owner_id = u.id AND lower(c.email) = lower(organizer.email)) THEN 'trusted'
                    WHEN EXISTS (SELECT 1 FROM trusted_sender ts WHERE ts.user_id = u.id AND lower(ts.sender_email) = lower(organizer.email)) THEN 'trusted'
                    ELSE 'pending'
                  END
                FROM event e
                JOIN app_user organizer ON organizer.id=e.organizer_id
                LEFT JOIN app_user u ON lower(u.email)=lower($2)
                WHERE e.id=$1
                ON CONFLICT(event_id,email) DO UPDATE SET user_id=COALESCE(attendee.user_id, excluded.user_id)",
                id,
                email
            );
            q!(
                db,
                "INSERT INTO invitation_link VALUES(digest($1::text,'sha256'),$2,$3)",
                token,
                id,
                email
            );
        } else if key.is_none() {
            q!(
                db,
                "DELETE FROM attendee WHERE event_id=$1 AND email=$2",
                id,
                email
            );
        }
        q!(
            db,
            "DELETE FROM invitation_outbox WHERE recipient=$1 AND payload->>'uid'=$2 AND payload->>'booking' IS NULL AND
            (payload->>'key' IS NOT DISTINCT FROM $3 OR $4)",
            email,
            event["uid"],
            key,
            removed && key.is_none()
        );
        q!(
            db,
            "INSERT INTO invitation_outbox(recipient,payload) VALUES($1,$2)",
            email,
            clean(
                json!({"uid":event["uid"],"sequence":event["sequence"],"organizer":event["organizer"],
                "body":if removed && !cancel { &event["old_body"] } else { body }, "method":if removed {"CANCEL"} else {"REQUEST"},
                "key":key,"following":following,"token":token,"stop":event["stop_key"],"exceptions":exceptions,"zone":if key.is_some() { &event["old_body"]["when"]["timezone"] } else { &body["when"]["timezone"] }}),
                &["key", "token"]
            )
        );
    }
    Ok(())
}

pub async fn pending(db: &mut Db, user: &str) -> Result<Value> {
    let rows = q!(
        db,
        r#"SELECT e.id AS "eventId", e.body, u.email AS "organizerEmail", u.name AS "organizerName", a.approval_status AS "approvalStatus"
           FROM attendee a
           JOIN event e ON e.id = a.event_id
           JOIN app_user u ON u.id = e.organizer_id
           WHERE a.user_id = $1 AND a.approval_status = 'pending'
           ORDER BY e.id"#,
        user
    )
    .rows;
    Ok(json!(
        rows.into_iter()
            .map(|r| {
                let mut item = json!({
                    "eventId": r["eventId"],
                    "title": r["body"]["title"],
                    "when": r["body"]["when"],
                    "organizerEmail": r["organizerEmail"],
                    "organizerName": r["organizerName"],
                    "approvalStatus": r["approvalStatus"],
                });
                if let Some(loc) = r["body"]["location"].as_str()
                    && !loc.is_empty()
                {
                    item["location"] = json!(loc);
                }
                item
            })
            .collect::<Vec<_>>()
    ))
}

pub async fn approve(db: &mut Db, id: &str, user: &str, trust_sender: bool) -> Result<Value> {
    let row = required(
        q!(
            db,
            "UPDATE attendee SET approval_status='approved' WHERE event_id=$1 AND user_id=$2 RETURNING event_id",
            id,
            user
        )
        .first(),
        "Invitation unavailable",
    )?;
    if trust_sender
        && let Some(org_row) = q!(
            db,
            "SELECT lower(u.email) AS email FROM event e JOIN app_user u ON u.id = e.organizer_id WHERE e.id = $1",
            id
        )
        .first()
    {
        q!(
            db,
            "INSERT INTO trusted_sender(user_id, sender_email) VALUES($1, $2) ON CONFLICT DO NOTHING",
            user,
            org_row["email"]
        );
    }
    Ok(json!({
        "eventId": row["event_id"],
        "approvalStatus": "approved",
        "trustedSender": trust_sender,
    }))
}

pub async fn reject(db: &mut Db, id: &str, user: &str) -> Result<Value> {
    let row = required(
        q!(
            db,
            "UPDATE attendee SET approval_status='rejected', answer='no' WHERE event_id=$1 AND user_id=$2 RETURNING event_id",
            id,
            user
        )
        .first(),
        "Invitation unavailable",
    )?;
    Ok(json!({
        "eventId": row["event_id"],
        "approvalStatus": "rejected",
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::http::{ApiState, router};
    use sqlx::postgres::PgPoolOptions;

    async fn call_api(
        client: &reqwest::Client,
        base: &str,
        method: reqwest::Method,
        path: &str,
        cookie: &str,
        body: Option<Value>,
    ) -> (u16, Value) {
        let mut req = client
            .request(method, format!("{base}{path}"))
            .header("cookie", cookie);
        if let Some(b) = body {
            req = req.json(&b);
        }
        let resp = req.send().await.unwrap();
        let status = resp.status().as_u16();
        let json = resp.json::<Value>().await.unwrap_or(Value::Null);
        (status, json)
    }

    #[allow(clippy::too_many_arguments)]
    async fn seed_test_users(
        db: &mut Db,
        org1: &str,
        org2: &str,
        stranger_id: &str,
        stranger_email: &str,
        recipient_id: &str,
        recipient_email: &str,
        cal1: &str,
        cal2: &str,
        tok1: &str,
        tok2: &str,
    ) -> Result<()> {
        q!(
            db,
            "INSERT INTO organization(id,name) VALUES($1,'Org 1'),($2,'Org 2')",
            org1,
            org2
        );
        q!(
            db,
            "INSERT INTO app_user(id,org_id,email,name,password_hash) VALUES($1,$2,$3,'Stranger',''),($4,$5,$6,'Recipient','')",
            stranger_id,
            org1,
            stranger_email,
            recipient_id,
            org2,
            recipient_email
        );
        q!(
            db,
            "INSERT INTO calendar(id,owner_id,name,color,org_default,is_primary) VALUES($1,$2,'S','#4338ca','busy',true),($3,$4,'R','#4338ca','busy',true)",
            cal1,
            stranger_id,
            cal2,
            recipient_id
        );
        q!(
            db,
            "INSERT INTO session(token,user_id) VALUES(digest($1::text,'sha256'),$2),(digest($3::text,'sha256'),$4)",
            tok1,
            stranger_id,
            tok2,
            recipient_id
        );
        Ok(())
    }

    #[tokio::test]
    async fn unknown_sender_invitation_is_held_and_can_be_approved_and_trusted() {
        let Ok(database) = std::env::var("VIETCAL_TEST_DATABASE_URL") else {
            return;
        };
        let pool = PgPoolOptions::new()
            .max_connections(5)
            .connect(&database)
            .await
            .unwrap();
        crate::db::migrate(&pool, true).await.unwrap();
        let app = router(ApiState {
            pool: pool.clone(),
            feco: None,
            local_auth: true,
            secure: false,
        })
        .unwrap();
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        tokio::spawn(async move {
            axum::serve(listener, app).await.unwrap();
        });

        let suffix = crate::db::token()[..8].to_string();
        let stranger_email = format!("stranger-{suffix}@external.test");
        let recipient_email = format!("recipient-{suffix}@internal.test");

        let mut tx = pool.begin().await.unwrap();
        let org1 = format!("org1-{suffix}");
        let org2 = format!("org2-{suffix}");
        let stranger_id = format!("u-stranger-{suffix}");
        let recipient_id = format!("u-recip-{suffix}");
        let cal1 = format!("cal1-{suffix}");
        let cal2 = format!("cal2-{suffix}");
        let tok1 = crate::db::token();
        let tok2 = crate::db::token();
        seed_test_users(
            &mut tx,
            &org1,
            &org2,
            &stranger_id,
            &stranger_email,
            &recipient_id,
            &recipient_email,
            &cal1,
            &cal2,
            &tok1,
            &tok2,
        )
        .await
        .unwrap();
        tx.commit().await.unwrap();

        let client = reqwest::Client::new();
        let stranger_cookie = format!("vc_session={tok1}");
        let recip_cookie = format!("vc_session={tok2}");

        // 1. Stranger creates event inviting recipient
        let (st, ev) = call_api(
            &client,
            &base,
            reqwest::Method::POST,
            "/api/v1/events",
            &stranger_cookie,
            Some(json!({
                "calendarId": cal1,
                "title": "Unknown Invite",
                "kind": "event",
                "busy": true,
                "when": { "start": "2026-12-20T09:00:00Z", "end": "2026-12-20T10:00:00Z", "timezone": "UTC" },
                "guests": [{ "email": recipient_email }],
                "resourceIds": [],
                "reminders": []
            })),
        )
        .await;
        assert_eq!(st, 200, "create event failed: {ev}");
        let ev_id = ev["id"].as_str().unwrap().to_owned();

        // 2. Recipient sees it in /invitations/pending, NOT in /occurrences
        let (st, pending_list) = call_api(
            &client,
            &base,
            reqwest::Method::GET,
            "/api/v1/invitations/pending",
            &recip_cookie,
            None,
        )
        .await;
        assert_eq!(st, 200);
        assert!(
            pending_list
                .as_array()
                .unwrap()
                .iter()
                .any(|p| p["eventId"] == ev_id)
        );
        let (st, occs) = call_api(
            &client,
            &base,
            reqwest::Method::GET,
            &format!("/api/v1/occurrences?calendarIds={cal2}&start=2026-12-19T00:00:00Z&end=2026-12-21T00:00:00Z"),
            &recip_cookie,
            None,
        )
        .await;
        assert_eq!(st, 200);
        assert!(
            !occs
                .as_array()
                .unwrap()
                .iter()
                .any(|o| o["eventId"] == ev_id)
        );

        // 3. Approve with trustSender = true -> visible in /occurrences, future invites trusted
        let (st, res) = call_api(
            &client,
            &base,
            reqwest::Method::POST,
            &format!("/api/v1/invitations/{ev_id}/approve"),
            &recip_cookie,
            Some(json!({ "trustSender": true })),
        )
        .await;
        assert_eq!(st, 200, "approve failed: {res}");

        let (st, occs_after) = call_api(
            &client,
            &base,
            reqwest::Method::GET,
            &format!("/api/v1/occurrences?calendarIds={cal2}&start=2026-12-19T00:00:00Z&end=2026-12-21T00:00:00Z"),
            &recip_cookie,
            None,
        )
        .await;
        assert_eq!(st, 200);
        assert!(
            occs_after
                .as_array()
                .unwrap()
                .iter()
                .any(|o| o["eventId"] == ev_id)
        );

        // 4. Second invite from same sender is auto-trusted
        let (st, ev2) = call_api(
            &client,
            &base,
            reqwest::Method::POST,
            "/api/v1/events",
            &stranger_cookie,
            Some(json!({
                "calendarId": cal1,
                "title": "Trusted Followup",
                "kind": "event",
                "busy": true,
                "when": { "start": "2026-12-20T11:00:00Z", "end": "2026-12-20T12:00:00Z", "timezone": "UTC" },
                "guests": [{ "email": recipient_email }],
                "resourceIds": [],
                "reminders": []
            })),
        )
        .await;
        assert_eq!(st, 200);
        let ev2_id = ev2["id"].as_str().unwrap().to_owned();
        let (st, occs2) = call_api(
            &client,
            &base,
            reqwest::Method::GET,
            &format!("/api/v1/occurrences?calendarIds={cal2}&start=2026-12-19T00:00:00Z&end=2026-12-21T00:00:00Z"),
            &recip_cookie,
            None,
        )
        .await;
        assert_eq!(st, 200);
        assert!(
            occs2
                .as_array()
                .unwrap()
                .iter()
                .any(|o| o["eventId"] == ev2_id)
        );
    }
}

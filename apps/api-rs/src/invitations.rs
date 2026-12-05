use crate::{db::*, routes::access, time};
use serde_json::{Value, json};
use std::collections::BTreeSet;

pub async fn invitation(
    db: &mut Db,
    path: &str,
    id: &str,
    input: &Value,
    email: Option<&str>,
) -> Result<Value> {
    let base = "SELECT a.*,e.body,u.email AS organizer FROM attendee a JOIN event e ON e.id=a.event_id JOIN app_user u ON u.id=e.organizer_id WHERE";
    let mut guest = required(if path.starts_with("/invites/") {
        q!(db, format!("{base} (a.event_id,a.email) IN (SELECT event_id,email FROM invitation_link WHERE digest=digest($1::text,'sha256'))"), id)
    } else {
        q!(db, format!("{base} event_id=$1 AND a.email=$2"), id, email)
    }.first(), "Invitation unavailable")?;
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
        RETURNING uid,sequence,event.body AS old_body,u.email AS organizer", id).first().unwrap();
    let previous = q!(db, "SELECT email FROM attendee WHERE event_id=$1", id).rows;
    let previous: BTreeSet<_> = previous.iter().map(|r| text(&r["email"])).collect();
    let current: BTreeSet<_> = items(&body["guests"])
        .iter()
        .map(|g| text(&g["email"]))
        .collect();
    if key.is_some() && current != previous {
        return Err(error(422, "Change guests for the whole series"));
    }
    for &email in previous.union(&current) {
        let removed = cancel || !current.contains(email);
        let token = if removed { None } else { Some(token()) };
        if let Some(token) = &token {
            q!(
                db,
                "INSERT INTO attendee(event_id,email) VALUES($1,$2) ON CONFLICT DO NOTHING",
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
            "DELETE FROM invitation_outbox WHERE recipient=$1 AND payload->>'uid'=$2 AND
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
                "key":key,"following":following,"token":token}),
                &["key", "token"]
            )
        );
    }
    Ok(())
}

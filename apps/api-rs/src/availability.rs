use crate::{
    db::*,
    events::{busy, expand, merge},
    holidays,
    routes::{access, calendars, rank},
    time::{self, DAY, MINUTE},
};
use chrono::NaiveDate;
use serde_json::{Value, json};
use std::collections::{HashMap, HashSet};

pub const GRID: i64 = 15 * MINUTE;
pub type Interval = (i64, i64);

pub fn range(a: i64, b: i64) -> Result<Value> {
    Ok(json!({"start":iso(a)?,"end":iso(b)?}))
}

pub async fn day_type(
    db: &mut Db,
) -> Result<impl Fn(NaiveDate) -> vietcal_core::Result<Option<String>> + use<>> {
    let changes: HashMap<_, _> = q!(db, "SELECT date,kind FROM day_adjustment")
        .rows
        .into_iter()
        .map(|r| (text(&r["date"]).to_owned(), text(&r["kind"]).to_owned()))
        .collect();
    let bundle = crate::holiday_source::shared().bundle_snapshot();
    Ok(move |date: NaiveDate| {
        holidays::day_type_with_bundle(
            date,
            changes.get(&date.to_string()).map(String::as_str),
            &bundle,
        )
    })
}

pub async fn busy_of(
    db: &mut Db,
    id: &str,
    start: i64,
    end: i64,
    skip: Option<&str>,
    readable: Option<&HashSet<String>>,
    budget: &mut time::ExpansionBudget,
) -> Result<Vec<Interval>> {
    let mut intervals = Vec::new();
    for row in q!(db, "SELECT e.id,e.body,e.stop_key,c.id AS calendar_id FROM event e JOIN calendar c ON c.id=e.calendar_id WHERE
        (c.owner_id=$1 OR EXISTS(SELECT FROM attendee WHERE event_id=e.id AND user_id=$1 AND answer='yes' AND approval_status IN ('trusted', 'approved'))) AND e.id IS DISTINCT FROM $2",
        id,skip).rows {
        if readable.is_some_and(|ids| !ids.contains(text(&row["calendar_id"]))) {
            continue;
        }
        expand(db, &row, start..end, budget, |e,_| {
            let (a,b) = time::bounds(&e["when"])?;
            if busy(e) && a < end && b > start { intervals.push((a.max(start),b.min(end))); }
            Ok(())
        }).await?;
    }
    Ok(merge(intervals))
}

async fn reserved(db: &mut Db, id: &str, start: i64, end: i64) -> Result<Vec<Interval>> {
    let rows = q!(db, "SELECT greatest(lower(during),$2::timestamptz) AS a,least(upper(during),$3::timestamptz) AS b
        FROM reservation WHERE resource_id=$1 AND during && tstzrange($2,$3) ORDER BY 1", id, iso(start)?, iso(end)?).rows;
    let intervals = rows
        .into_iter()
        .map(|r| Ok((time::instant(text(&r["a"]))?, time::instant(text(&r["b"]))?)))
        .collect::<Result<Vec<_>>>()?;
    Ok(merge(intervals))
}

struct Subject<'a> {
    id: &'a str,
    busy: Vec<Interval>,
    windows: Option<Vec<Interval>>,
}

pub async fn route(
    db: &mut Db,
    user: &str,
    org: &str,
    input: &Value,
    suggest: bool,
) -> Result<Value> {
    let duration = if suggest {
        let value = int(&input["durationMinutes"]);
        if !(1..=1440).contains(&value) {
            return Err(error(
                422,
                "Duration must be a whole number of minutes from 1 to 1440",
            ));
        }
        value * MINUTE
    } else {
        0
    };
    let start = time::instant(text(&input["range"]["start"]))?;
    let end = time::instant(text(&input["range"]["end"]))?;
    if end <= start
        || end - start > 366 * DAY
        || (items(&input["userIds"]).is_empty() && items(&input["resourceIds"]).is_empty())
    {
        return Err(error(422, "Invalid availability request"));
    }
    time::validate_window(start, end)?;
    let mut budget = time::ExpansionBudget::default();
    let kind = day_type(db).await?;
    let readable: HashSet<_> = calendars(db, user)
        .await?
        .into_iter()
        .filter(|calendar| rank(&calendar["effectiveRole"]) >= 1)
        .map(|calendar| text(&calendar["id"]).to_owned())
        .collect();
    let mut subjects = Vec::new();
    let mut seen = HashSet::new();
    for id in items(&input["userIds"])
        .iter()
        .map(text)
        .filter(|id| seen.insert(*id))
    {
        let person = required(
            q!(
                db,
                "SELECT c.id,u.settings FROM calendar c JOIN app_user u ON u.id=c.owner_id
            WHERE u.org_id=$1 AND u.id=$2 AND c.is_primary",
                org,
                id
            )
            .first(),
            "Person unavailable",
        )?;
        access(db, user, text(&person["id"]), 1).await?;
        let settings = &person["settings"];
        let windows = if suggest {
            Some(time::working_windows(
                time::zone(text(&settings["timezone"]))?,
                &settings["workingHours"],
                start,
                end,
                &kind,
            )?)
        } else {
            None
        };
        subjects.push(Subject {
            id,
            busy: busy_of(
                db,
                id,
                start,
                end,
                None,
                (id != user).then_some(&readable),
                &mut budget,
            )
            .await?,
            windows,
        });
    }
    seen.clear();
    for id in items(&input["resourceIds"])
        .iter()
        .map(text)
        .filter(|id| seen.insert(*id))
    {
        required(
            q!(
                db,
                "SELECT id FROM resource WHERE org_id=$1 AND id=$2",
                org,
                id
            )
            .first(),
            "Resource unavailable",
        )?;
        subjects.push(Subject {
            id,
            busy: reserved(db, id, start, end).await?,
            windows: None,
        });
    }
    if !suggest {
        let answer = subjects
            .into_iter()
            .map(|s| {
                let intervals = s
                    .busy
                    .into_iter()
                    .map(|(a, b)| range(a, b))
                    .collect::<Result<Vec<_>>>()?;
                Ok(json!({"subjectId":s.id,"intervals":intervals}))
            })
            .collect::<Result<Vec<_>>>()?;
        return Ok(json!(answer));
    }
    let mut slots = Vec::new();
    let mut t = start + (-start).rem_euclid(GRID);
    while t + duration <= end {
        if subjects.iter().all(|s| {
            s.windows
                .as_ref()
                .is_none_or(|w| w.iter().any(|(a, b)| *a <= t && t + duration <= *b))
                && !s.busy.iter().any(|(a, b)| *a < t + duration && *b > t)
        }) {
            slots.push(range(t, t + duration)?);
        }
        t += GRID;
    }
    Ok(json!(slots))
}

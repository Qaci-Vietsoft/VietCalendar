//! Per-account SQLite offline cache, FIFO mutation queue, and bounded local
//! event version history (last 20 revisions per event).

use rusqlite::{Connection, OptionalExtension, params};
use std::path::{Path, PathBuf};
use vietcal_client::{
    Calendar as ApiCalendar, Event as ApiEvent, EventInput, Occurrence as ApiOccurrence, Scope,
};

pub const MAX_HISTORY_PER_EVENT: usize = 20;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MutationKind {
    Create,
    Update,
    Delete,
}

impl MutationKind {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Create => "create",
            Self::Update => "update",
            Self::Delete => "delete",
        }
    }

    pub fn from_str_value(s: &str) -> Option<Self> {
        match s {
            "create" => Some(Self::Create),
            "update" => Some(Self::Update),
            "delete" => Some(Self::Delete),
            _ => None,
        }
    }
}

#[derive(Debug, Clone)]
pub struct QueuedMutation {
    pub seq: i64,
    pub kind: MutationKind,
    pub event_id: Option<String>,
    pub scope: Option<Scope>,
    pub instance_key: Option<String>,
    pub payload_json: String,
    pub created_at: String,
}

#[derive(Debug, Clone)]
pub struct EventRevision {
    pub rev_id: i64,
    pub event_id: String,
    pub saved_at: String,
    pub summary: String,
    pub event: ApiEvent,
}

/// Resolves the app data root (`FECO_APP_DATA_DIR`, fallback to OS data dir).
pub fn resolve_app_data_dir(override_base: Option<&Path>) -> PathBuf {
    if let Some(base) = override_base {
        return base.to_path_buf();
    }
    if let Ok(feco) = std::env::var("FECO_APP_DATA_DIR")
        && !feco.trim().is_empty()
    {
        return PathBuf::from(feco);
    }
    #[cfg(target_os = "windows")]
    {
        if let Ok(dir) = std::env::var("LOCALAPPDATA").or_else(|_| std::env::var("APPDATA")) {
            return PathBuf::from(dir).join("VietCalendar");
        }
    }
    #[cfg(target_os = "macos")]
    {
        if let Ok(home) = std::env::var("HOME") {
            return PathBuf::from(home)
                .join("Library")
                .join("Application Support")
                .join("VietCalendar");
        }
    }
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    {
        if let Ok(xdg) = std::env::var("XDG_DATA_HOME")
            && !xdg.trim().is_empty()
        {
            return PathBuf::from(xdg).join("vietcalendar");
        }
        if let Ok(home) = std::env::var("HOME") {
            return PathBuf::from(home)
                .join(".local")
                .join("share")
                .join("vietcalendar");
        }
    }
    std::env::temp_dir().join("vietcalendar")
}

/// Deterministic per-account directory using FNV-1a 64-bit hash of `subject`.
pub fn account_cache_dir(base_dir: Option<&Path>, subject: &str) -> PathBuf {
    let root = resolve_app_data_dir(base_dir);
    let mut hash: u64 = 0xcbf29ce484222325;
    for b in subject.as_bytes() {
        hash ^= *b as u64;
        hash = hash.wrapping_mul(0x100000001b3);
    }
    root.join("accounts").join(format!("{hash:016x}"))
}

pub fn wipe_account_cache(base_dir: Option<&Path>, subject: &str) {
    let dir = account_cache_dir(base_dir, subject);
    let _ = std::fs::remove_dir_all(dir);
}

/// Account-local snapshots managed by the notification worker.
pub(crate) struct ReminderStore {
    conn: Connection,
}

impl ReminderStore {
    pub fn open_for_subject(subject: &str) -> Result<Self, rusqlite::Error> {
        let dir = account_cache_dir(None, subject);
        let _ = std::fs::create_dir_all(&dir);
        Self::new(Connection::open(dir.join("reminders.db"))?)
    }

    pub(crate) fn new(conn: Connection) -> Result<Self, rusqlite::Error> {
        conn.execute_batch(
            "CREATE TABLE IF NOT EXISTS reminder_occurrences (
                singleton INTEGER PRIMARY KEY CHECK (singleton = 1),
                json TEXT NOT NULL
            )",
        )?;
        Ok(Self { conn })
    }

    pub fn replace(&self, items: &[ApiOccurrence]) -> Result<(), rusqlite::Error> {
        let json = serde_json::to_string(items)
            .map_err(|error| rusqlite::Error::ToSqlConversionFailure(Box::new(error)))?;
        self.conn.execute(
            "INSERT OR REPLACE INTO reminder_occurrences (singleton, json) VALUES (1, ?1)",
            [json],
        )?;
        Ok(())
    }

    pub fn load(&self) -> Vec<ApiOccurrence> {
        self.conn
            .query_row(
                "SELECT json FROM reminder_occurrences WHERE singleton = 1",
                [],
                |row| row.get::<_, String>(0),
            )
            .ok()
            .and_then(|json| serde_json::from_str(&json).ok())
            .unwrap_or_default()
    }
}

pub struct OfflineStore {
    conn: Connection,
    db_path: PathBuf,
}

impl OfflineStore {
    pub fn open_for_subject(
        base_dir: Option<&Path>,
        subject: &str,
    ) -> Result<Self, rusqlite::Error> {
        let dir = account_cache_dir(base_dir, subject);
        let _ = std::fs::create_dir_all(&dir);
        let db_path = dir.join("cache.db");
        let conn = Connection::open(&db_path)?;
        let store = Self { conn, db_path };
        store.init_schema()?;
        Ok(store)
    }

    pub fn open_in_memory() -> Result<Self, rusqlite::Error> {
        let conn = Connection::open_in_memory()?;
        let store = Self {
            conn,
            db_path: PathBuf::from(":memory:"),
        };
        store.init_schema()?;
        Ok(store)
    }

    pub fn db_path(&self) -> &Path {
        &self.db_path
    }

    fn init_schema(&self) -> Result<(), rusqlite::Error> {
        self.conn.execute_batch(
            "
            PRAGMA journal_mode = WAL;
            CREATE TABLE IF NOT EXISTS calendars (
                id TEXT PRIMARY KEY,
                json TEXT NOT NULL
            );
            CREATE TABLE IF NOT EXISTS occurrences (
                instance_key TEXT PRIMARY KEY,
                event_id TEXT NOT NULL,
                calendar_id TEXT NOT NULL,
                json TEXT NOT NULL
            );
            CREATE TABLE IF NOT EXISTS events (
                id TEXT PRIMARY KEY,
                json TEXT NOT NULL
            );
            CREATE TABLE IF NOT EXISTS pending_mutations (
                seq INTEGER PRIMARY KEY AUTOINCREMENT,
                kind TEXT NOT NULL,
                event_id TEXT,
                scope TEXT,
                instance_key TEXT,
                payload_json TEXT NOT NULL,
                created_at TEXT NOT NULL
            );
            CREATE TABLE IF NOT EXISTS event_history (
                rev_id INTEGER PRIMARY KEY AUTOINCREMENT,
                event_id TEXT NOT NULL,
                saved_at TEXT NOT NULL,
                summary TEXT NOT NULL,
                event_json TEXT NOT NULL
            );
            CREATE INDEX IF NOT EXISTS idx_history_event_rev
                ON event_history(event_id, rev_id DESC);
            ",
        )
    }

    pub fn save_calendars(&mut self, calendars: &[ApiCalendar]) -> Result<(), rusqlite::Error> {
        let tx = self.conn.transaction()?;
        tx.execute("DELETE FROM calendars", [])?;
        {
            let mut stmt = tx.prepare("INSERT INTO calendars (id, json) VALUES (?1, ?2)")?;
            for c in calendars {
                if let Ok(json) = serde_json::to_string(c) {
                    stmt.execute(params![c.id, json])?;
                }
            }
        }
        tx.commit()
    }

    pub fn load_calendars(&self) -> Vec<ApiCalendar> {
        let Ok(mut stmt) = self.conn.prepare("SELECT json FROM calendars") else {
            return Vec::new();
        };
        let Ok(rows) = stmt.query_map([], |row| row.get::<_, String>(0)) else {
            return Vec::new();
        };
        rows.filter_map(|r| r.ok())
            .filter_map(|j| serde_json::from_str::<ApiCalendar>(&j).ok())
            .collect()
    }

    pub fn replace_occurrences(&mut self, occs: &[ApiOccurrence]) -> Result<(), rusqlite::Error> {
        let tx = self.conn.transaction()?;
        tx.execute("DELETE FROM occurrences", [])?;
        {
            let mut stmt = tx.prepare(
                "INSERT INTO occurrences (instance_key, event_id, calendar_id, json) VALUES (?1, ?2, ?3, ?4)",
            )?;
            for o in occs {
                if let Ok(json) = serde_json::to_string(o) {
                    stmt.execute(params![o.instance_key, o.event_id, o.calendar_id, json])?;
                }
            }
        }
        tx.commit()
    }

    pub fn upsert_occurrence(&self, occ: &ApiOccurrence) -> Result<(), rusqlite::Error> {
        let json = serde_json::to_string(occ).unwrap_or_default();
        self.conn.execute(
            "INSERT OR REPLACE INTO occurrences (instance_key, event_id, calendar_id, json) VALUES (?1, ?2, ?3, ?4)",
            params![occ.instance_key, occ.event_id, occ.calendar_id, json],
        )?;
        Ok(())
    }

    pub fn delete_occurrences_for_event(
        &self,
        event_id: &str,
        instance_key: Option<&str>,
    ) -> Result<(), rusqlite::Error> {
        if let Some(key) = instance_key {
            self.conn.execute(
                "DELETE FROM occurrences WHERE event_id = ?1 AND instance_key = ?2",
                params![event_id, key],
            )?;
        } else {
            self.conn.execute(
                "DELETE FROM occurrences WHERE event_id = ?1",
                params![event_id],
            )?;
        }
        Ok(())
    }

    pub fn load_occurrences(&self) -> Vec<ApiOccurrence> {
        let Ok(mut stmt) = self.conn.prepare("SELECT json FROM occurrences") else {
            return Vec::new();
        };
        let Ok(rows) = stmt.query_map([], |row| row.get::<_, String>(0)) else {
            return Vec::new();
        };
        rows.filter_map(|r| r.ok())
            .filter_map(|j| serde_json::from_str::<ApiOccurrence>(&j).ok())
            .collect()
    }

    pub fn save_event(&self, ev: &ApiEvent) -> Result<(), rusqlite::Error> {
        let json = serde_json::to_string(ev).unwrap_or_default();
        self.conn.execute(
            "INSERT OR REPLACE INTO events (id, json) VALUES (?1, ?2)",
            params![ev.id, json],
        )?;
        Ok(())
    }

    pub fn load_event(&self, event_id: &str) -> Option<ApiEvent> {
        let json: Option<String> = self
            .conn
            .query_row(
                "SELECT json FROM events WHERE id = ?1",
                params![event_id],
                |row| row.get(0),
            )
            .optional()
            .ok()
            .flatten();
        json.and_then(|j| serde_json::from_str(&j).ok())
    }

    pub fn enqueue_create(
        &self,
        input: &EventInput,
        created_at: &str,
    ) -> Result<i64, rusqlite::Error> {
        let payload = serde_json::to_string(input).unwrap_or_default();
        self.conn.execute(
            "INSERT INTO pending_mutations (kind, event_id, scope, instance_key, payload_json, created_at)
             VALUES (?1, NULL, NULL, NULL, ?2, ?3)",
            params![MutationKind::Create.as_str(), payload, created_at],
        )?;
        Ok(self.conn.last_insert_rowid())
    }

    pub fn enqueue_update(
        &self,
        event_id: &str,
        scope: Scope,
        instance_key: Option<&str>,
        input: &EventInput,
        created_at: &str,
    ) -> Result<i64, rusqlite::Error> {
        let payload = serde_json::to_string(input).unwrap_or_default();
        self.conn.execute(
            "INSERT INTO pending_mutations (kind, event_id, scope, instance_key, payload_json, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![
                MutationKind::Update.as_str(),
                event_id,
                scope_to_str(scope),
                instance_key,
                payload,
                created_at
            ],
        )?;
        Ok(self.conn.last_insert_rowid())
    }

    pub fn enqueue_delete(
        &self,
        event_id: &str,
        scope: Scope,
        instance_key: Option<&str>,
        created_at: &str,
    ) -> Result<i64, rusqlite::Error> {
        self.conn.execute(
            "INSERT INTO pending_mutations (kind, event_id, scope, instance_key, payload_json, created_at)
             VALUES (?1, ?2, ?3, ?4, '{}', ?5)",
            params![
                MutationKind::Delete.as_str(),
                event_id,
                scope_to_str(scope),
                instance_key,
                created_at
            ],
        )?;
        Ok(self.conn.last_insert_rowid())
    }

    pub fn list_pending_mutations(&self) -> Vec<QueuedMutation> {
        let Ok(mut stmt) = self.conn.prepare(
            "SELECT seq, kind, event_id, scope, instance_key, payload_json, created_at
             FROM pending_mutations ORDER BY seq ASC",
        ) else {
            return Vec::new();
        };
        let Ok(rows) = stmt.query_map([], |row| {
            let seq: i64 = row.get(0)?;
            let kind_s: String = row.get(1)?;
            let event_id: Option<String> = row.get(2)?;
            let scope_s: Option<String> = row.get(3)?;
            let instance_key: Option<String> = row.get(4)?;
            let payload_json: String = row.get(5)?;
            let created_at: String = row.get(6)?;
            Ok((
                seq,
                kind_s,
                event_id,
                scope_s,
                instance_key,
                payload_json,
                created_at,
            ))
        }) else {
            return Vec::new();
        };
        rows.filter_map(|r| r.ok())
            .filter_map(
                |(seq, kind_s, event_id, scope_s, instance_key, payload_json, created_at)| {
                    Some(QueuedMutation {
                        seq,
                        kind: MutationKind::from_str_value(&kind_s)?,
                        event_id,
                        scope: scope_s.as_deref().and_then(str_to_scope),
                        instance_key,
                        payload_json,
                        created_at,
                    })
                },
            )
            .collect()
    }

    pub fn pending_count(&self) -> usize {
        self.conn
            .query_row("SELECT COUNT(*) FROM pending_mutations", [], |r| {
                r.get::<_, i64>(0)
            })
            .unwrap_or(0) as usize
    }

    pub fn remove_mutation(&self, seq: i64) -> Result<(), rusqlite::Error> {
        self.conn
            .execute("DELETE FROM pending_mutations WHERE seq = ?1", params![seq])?;
        Ok(())
    }

    pub fn record_history(
        &self,
        event_id: &str,
        saved_at: &str,
        summary: &str,
        ev: &ApiEvent,
    ) -> Result<(), rusqlite::Error> {
        let json = serde_json::to_string(ev).unwrap_or_default();
        self.conn.execute(
            "INSERT INTO event_history (event_id, saved_at, summary, event_json) VALUES (?1, ?2, ?3, ?4)",
            params![event_id, saved_at, summary, json],
        )?;
        // Prune to keep at most MAX_HISTORY_PER_EVENT revisions per event.
        self.conn.execute(
            "DELETE FROM event_history
             WHERE event_id = ?1
               AND rev_id NOT IN (
                   SELECT rev_id FROM event_history
                   WHERE event_id = ?1
                   ORDER BY rev_id DESC
                   LIMIT ?2
               )",
            params![event_id, MAX_HISTORY_PER_EVENT as i64],
        )?;
        Ok(())
    }

    pub fn list_history(&self, event_id: &str) -> Vec<EventRevision> {
        let Ok(mut stmt) = self.conn.prepare(
            "SELECT rev_id, event_id, saved_at, summary, event_json
             FROM event_history
             WHERE event_id = ?1
             ORDER BY rev_id DESC",
        ) else {
            return Vec::new();
        };
        let Ok(rows) = stmt.query_map(params![event_id], |row| {
            Ok((
                row.get::<_, i64>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, String>(2)?,
                row.get::<_, String>(3)?,
                row.get::<_, String>(4)?,
            ))
        }) else {
            return Vec::new();
        };
        rows.filter_map(|r| r.ok())
            .filter_map(|(rev_id, event_id, saved_at, summary, json)| {
                let event = serde_json::from_str::<ApiEvent>(&json).ok()?;
                Some(EventRevision {
                    rev_id,
                    event_id,
                    saved_at,
                    summary,
                    event,
                })
            })
            .collect()
    }
}

fn scope_to_str(scope: Scope) -> &'static str {
    match scope {
        Scope::This => "this",
        Scope::Following => "following",
        Scope::All => "all",
    }
}

fn str_to_scope(s: &str) -> Option<Scope> {
    match s {
        "this" => Some(Scope::This),
        "following" => Some(Scope::Following),
        "all" => Some(Scope::All),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use vietcal_client::{EventKind, Timed, When};

    fn sample_event(id: &str, title: &str) -> ApiEvent {
        ApiEvent {
            id: id.to_string(),
            calendar_id: "cal-1".to_string(),
            title: title.to_string(),
            when: When::Timed(Timed {
                start: "2026-12-09T09:00:00+07:00".to_string(),
                end: "2026-12-09T10:00:00+07:00".to_string(),
                timezone: "Asia/Ho_Chi_Minh".to_string(),
            }),
            kind: EventKind::Event,
            busy: true,
            guests: Vec::new(),
            resource_ids: Vec::new(),
            reminders: Vec::new(),
            repeat: None,
            description: None,
            location: None,
            meeting_url: None,
        }
    }

    #[test]
    fn per_account_cache_is_isolated_and_wiped_on_logout() {
        let base = std::env::temp_dir().join(format!("vietcal-d4-iso-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);

        {
            let store_a = OfflineStore::open_for_subject(Some(&base), "user-a").unwrap();
            let store_b = OfflineStore::open_for_subject(Some(&base), "user-b").unwrap();
            assert_ne!(store_a.db_path(), store_b.db_path());

            store_a
                .save_event(&sample_event("ev-a", "Sự kiện A"))
                .unwrap();
            assert!(store_a.load_event("ev-a").is_some());
            assert!(store_b.load_event("ev-a").is_none());
        }

        wipe_account_cache(Some(&base), "user-a");
        assert!(!account_cache_dir(Some(&base), "user-a").exists());
        assert!(account_cache_dir(Some(&base), "user-b").exists());

        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn history_is_bounded_to_20_revisions_and_restorable() {
        let store = OfflineStore::open_in_memory().unwrap();
        for i in 1..=25 {
            store
                .record_history(
                    "ev-1",
                    &format!("2026-12-09T10:{i:02}:00"),
                    &format!("Phiên bản {i}"),
                    &sample_event("ev-1", &format!("Tiêu đề {i}")),
                )
                .unwrap();
        }
        let revs = store.list_history("ev-1");
        assert_eq!(revs.len(), MAX_HISTORY_PER_EVENT);
        assert_eq!(revs[0].event.title, "Tiêu đề 25");
        assert_eq!(revs[19].event.title, "Tiêu đề 6");
    }

    #[test]
    fn mutation_queue_preserves_fifo_order() {
        let store = OfflineStore::open_in_memory().unwrap();
        let input = EventInput {
            calendar_id: "cal-1".to_string(),
            title: "Offline event".to_string(),
            when: When::Timed(Timed {
                start: "2026-12-09T14:00:00+07:00".to_string(),
                end: "2026-12-09T15:00:00+07:00".to_string(),
                timezone: "Asia/Ho_Chi_Minh".to_string(),
            }),
            kind: EventKind::Event,
            busy: true,
            guests: Vec::new(),
            resource_ids: Vec::new(),
            reminders: Vec::new(),
            repeat: None,
            description: None,
            location: None,
            meeting_url: None,
        };
        let s1 = store.enqueue_create(&input, "2026-12-09T09:00:00").unwrap();
        let s2 = store
            .enqueue_update("ev-1", Scope::All, None, &input, "2026-12-09T09:01:00")
            .unwrap();
        let s3 = store
            .enqueue_delete("ev-2", Scope::This, Some("ev-2:1"), "2026-12-09T09:02:00")
            .unwrap();
        assert!(s1 < s2 && s2 < s3);

        let list = store.list_pending_mutations();
        assert_eq!(list.len(), 3);
        assert_eq!(list[0].kind, MutationKind::Create);
        assert_eq!(list[1].kind, MutationKind::Update);
        assert_eq!(list[2].kind, MutationKind::Delete);
    }
}

use super::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ConnectStep {
    BrowserOpened(AttemptId),
    NeedsCalendarChoice(AccountId),
    Connected(AccountId),
}

pub(super) fn migrate(db: &Connection) -> Result<(), StoreError> {
    let mut stmt = db.prepare("SELECT name FROM pragma_table_info('calendar')")?;
    let columns = stmt
        .query_map([], |row| row.get::<_, String>(0))?
        .collect::<Result<Vec<_>, _>>()?;
    for (column, sql) in [
        (
            "visible",
            "ALTER TABLE calendar ADD COLUMN visible INTEGER NOT NULL DEFAULT 1",
        ),
        (
            "color",
            "ALTER TABLE calendar ADD COLUMN color TEXT NOT NULL DEFAULT '#4285f4'",
        ),
        (
            "custom_name",
            "ALTER TABLE calendar ADD COLUMN custom_name TEXT",
        ),
    ] {
        if !columns.iter().any(|name| name == column) {
            db.execute_batch(sql)?;
        }
    }
    let has_version: bool = db.query_row(
        "SELECT EXISTS(SELECT 1 FROM pragma_table_info('event') WHERE name='version')",
        [],
        |row| row.get(0),
    )?;
    if !has_version {
        db.execute_batch("ALTER TABLE event ADD COLUMN version TEXT")?;
    }
    let has_ready: bool = db.query_row(
        "SELECT EXISTS(SELECT 1 FROM pragma_table_info('account') WHERE name='ready')",
        [],
        |row| row.get(0),
    )?;
    if !has_ready {
        db.execute_batch("ALTER TABLE account ADD COLUMN ready INTEGER NOT NULL DEFAULT 1")?;
    }
    // Earlier desktops skipped confirmation for single-calendar accounts.
    db.execute_batch(
        "UPDATE account SET ready=1 WHERE ready=0 AND
         (SELECT COUNT(*) FROM calendar WHERE account=account.id AND active=1 AND selected=1)=1 AND
         (SELECT COUNT(*) FROM calendar WHERE account=account.id AND active=1)=1",
    )?;
    Ok(())
}

impl Store {
    pub async fn begin_connect(&self, request: ConnectRequest) -> Result<ConnectStep, StoreError> {
        match request {
            ConnectRequest::Google => self.begin_oauth(Provider::Google).await,
            ConnectRequest::Microsoft => self.begin_oauth(Provider::Microsoft).await,
            ConnectRequest::AppleSystem => self.connect_system().await,
            ConnectRequest::AppleCalDav {
                apple_id,
                app_password,
            } => {
                let id = self
                    .connect_dav(
                        Provider::Apple,
                        Secret::new("https://caldav.icloud.com/"),
                        apple_id,
                        app_password,
                    )
                    .await?;
                Ok(ConnectStep::NeedsCalendarChoice(id))
            }
            ConnectRequest::Ics { url } => {
                let id = self
                    .connect_feed(Provider::Ics, "Lịch .ics".into(), url)
                    .await?;
                Ok(ConnectStep::Connected(id))
            }
        }
    }

    pub fn cancel_connect(&self, attempt: AttemptId) {
        if let Ok(mut active) = self.0.attempts.lock()
            && let Some(cancel) = active.remove(&attempt)
        {
            let _ = cancel.send(());
        }
    }

    pub async fn discover(&self, account: AccountId) -> Result<Vec<CalendarView>, StoreError> {
        self.rediscover(account).await?;
        self.calendars(account).await
    }

    pub async fn set_visible(&self, calendar: CalendarId, visible: bool) {
        let _ = self.update_calendar(
            calendar,
            "UPDATE calendar SET visible=?2 WHERE id=?1",
            visible,
        );
    }

    pub async fn set_color(&self, calendar: CalendarId, hex: &str) {
        if let Some(hex) = hex
            .strip_prefix('#')
            .filter(|hex| hex.len() == 6 && hex.bytes().all(|b| b.is_ascii_hexdigit()))
        {
            let _ = self.update_calendar(
                calendar,
                "UPDATE calendar SET color=?2 WHERE id=?1",
                format!("#{}", hex.to_ascii_lowercase()),
            );
        }
    }

    pub async fn rename(&self, calendar: CalendarId, name: &str) {
        if !name.trim().is_empty() {
            let _ = self.update_calendar(
                calendar,
                "UPDATE calendar SET custom_name=?2 WHERE id=?1",
                name.trim(),
            );
        }
    }

    fn update_calendar(
        &self,
        calendar: CalendarId,
        sql: &str,
        value: impl rusqlite::ToSql,
    ) -> Result<(), StoreError> {
        if self
            .db()?
            .execute(sql, params![calendar.to_string(), value])?
            > 0
        {
            self.notify(StoreChange::Calendar(calendar));
        }
        Ok(())
    }

    pub async fn sync_now(&self, account: AccountId) -> Result<(), StoreError> {
        self.retry_failed(account).await
    }

    pub async fn retry_failed(&self, account: AccountId) -> Result<(), StoreError> {
        self.refresh_retry(account, true).await
    }

    pub fn last_used_writable(&self) -> Option<CalendarId> {
        self.db().ok()?.query_row(
            "SELECT id FROM calendar WHERE id=(SELECT value FROM setting WHERE key='last_calendar') AND writable=1 AND selected=1 AND active=1",
            [],
            |row| row.get::<_, String>(0),
        ).ok().and_then(|id| id.parse().ok())
    }

    pub async fn set_last_used(&self, calendar: CalendarId) {
        if let Ok(db) = self.db() {
            let _ = db.execute("INSERT OR REPLACE INTO setting SELECT 'last_calendar',id FROM calendar WHERE id=?1 AND writable=1 AND selected=1 AND active=1", [calendar.to_string()]);
        }
    }
}

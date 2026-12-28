//! Personal contacts kept on this device.

use crate::{Store, StoreError};
use rusqlite::{OptionalExtension, Row, params};
use uuid::Uuid;
use vietcal_client::{BirthdayCalendar, Contact, ContactInput};
use vietcal_core::vietnamese::compare_vietnamese_name;

const FIELDS: &str =
    "id,name,email,birthday_month,birthday_day,birthday_year,birthday_calendar,birthday_leap_month";

fn contact(row: &Row<'_>) -> rusqlite::Result<Contact> {
    let month: Option<i64> = row.get(3)?;
    let calendar: Option<String> = row.get(6)?;
    let leap: bool = row.get(7)?;
    Ok(Contact {
        id: row.get(0)?,
        name: row.get(1)?,
        email: row.get(2)?,
        birthday_month: month,
        birthday_day: row.get(4)?,
        birthday_year: row.get(5)?,
        birthday_calendar: calendar.map(|c| match c.as_str() {
            "lunar" => BirthdayCalendar::Lunar,
            _ => BirthdayCalendar::Solar,
        }),
        birthday_leap_month: month.map(|_| leap),
    })
}

impl Store {
    /// All contacts, ordered by Vietnamese given name, then full name.
    pub fn contacts(&self) -> Result<Vec<Contact>, StoreError> {
        let db = self.db()?;
        let mut stmt = db.prepare(&format!("SELECT {FIELDS} FROM contact"))?;
        let mut contacts = stmt
            .query_map([], contact)?
            .collect::<Result<Vec<_>, _>>()?;
        contacts.sort_by(|a, b| {
            compare_vietnamese_name(&a.name, &b.name).then_with(|| a.email.cmp(&b.email))
        });
        Ok(contacts)
    }

    /// Creates a contact, or replaces the one with `id`. Same rules as the server.
    pub fn save_contact(&self, id: Option<&str>, input: &ContactInput) -> Result<(), StoreError> {
        let name = input.name.trim();
        let email = input.email.trim().to_lowercase();
        let valid_email = email.split_once('@').is_some_and(|(user, host)| {
            !user.is_empty() && !host.is_empty() && !host.contains('@')
        }) && !email.chars().any(char::is_whitespace);
        if name.is_empty() {
            return Err(StoreError::InvalidSource);
        }
        if !valid_email {
            return Err(StoreError::InvalidContactEmail);
        }
        let birthday = vietcal_core::birthday::parse(
            input.birthday_month,
            input.birthday_day,
            input.birthday_year,
            input.birthday_calendar.map(|c| match c {
                BirthdayCalendar::Solar => "solar",
                BirthdayCalendar::Lunar => "lunar",
            }),
            input.birthday_leap_month,
        )
        .map_err(|_| StoreError::InvalidSource)?;
        let db = self.db()?;
        let taken = db
            .query_row(
                "SELECT 1 FROM contact WHERE email=?1 AND id!=?2",
                params![email, id.unwrap_or_default()],
                |_| Ok(()),
            )
            .optional()?;
        if taken.is_some() {
            return Err(StoreError::DuplicateContact);
        }
        let new_id = Uuid::new_v4().to_string();
        let sql = if id.is_some() {
            "UPDATE contact SET name=?2,email=?3,birthday_month=?4,birthday_day=?5,birthday_year=?6,birthday_calendar=?7,birthday_leap_month=?8 WHERE id=?1"
        } else {
            "INSERT INTO contact(id,name,email,birthday_month,birthday_day,birthday_year,birthday_calendar,birthday_leap_month) VALUES (?1,?2,?3,?4,?5,?6,?7,?8)"
        };
        let changed = db.execute(
            sql,
            params![
                id.unwrap_or(&new_id),
                name,
                email,
                birthday.map(|b| b.month),
                birthday.map(|b| b.day),
                birthday.and_then(|b| b.year),
                birthday.map(|b| if b.lunar { "lunar" } else { "solar" }),
                birthday.is_some_and(|b| b.leap_month),
            ],
        )?;
        if changed == 0 {
            return Err(StoreError::StaleRevision);
        }
        Ok(())
    }

    pub fn delete_contact(&self, id: &str) -> Result<(), StoreError> {
        self.db()?
            .execute("DELETE FROM contact WHERE id=?1", [id])?;
        Ok(())
    }

    /// Working days and hours, when the user has changed them.
    pub fn working_hours(&self) -> Result<Option<String>, StoreError> {
        Ok(self
            .db()?
            .query_row(
                "SELECT value FROM setting WHERE key='working_hours'",
                [],
                |row| row.get(0),
            )
            .optional()?)
    }

    pub fn set_working_hours(&self, value: &str) -> Result<(), StoreError> {
        self.db()?.execute(
            "INSERT OR REPLACE INTO setting(key,value) VALUES ('working_hours',?1)",
            [value],
        )?;
        Ok(())
    }
}

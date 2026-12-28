//! Pure calendar calculations and interchange shared by the API and desktop.

pub mod birthday;
pub mod edit;
pub mod holidays;
pub mod ics;
pub mod lunar;
pub mod meeting;
pub mod quick_create;
pub mod rrule;
pub mod time;
pub mod timetable;
pub mod value;
pub mod vietnamese;

#[cfg(test)]
mod fixtures;

pub const APP_NAME: &str = "VietCalendar";
pub type Result<T> = std::result::Result<T, Error>;

#[derive(Debug)]
pub struct Error(String);

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for Error {}

fn error(message: impl Into<String>) -> Error {
    Error(message.into())
}

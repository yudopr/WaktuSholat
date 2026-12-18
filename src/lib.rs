pub mod cache;
pub mod engine;
pub mod schedule;
pub mod scraper;
pub mod settings;

pub type Result<T> = std::result::Result<T, Box<dyn std::error::Error + Send + Sync>>;
pub mod language;
pub mod reminders;

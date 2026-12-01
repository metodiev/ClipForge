use thiserror::Error;

#[derive(Debug, Error)]
pub enum CoreError {
    #[error("database error: {0}")]
    Db(#[from] rusqlite::Error),
    #[error("settings serialization error: {0}")]
    Json(#[from] serde_json::Error),
    #[error("entry {0} was not found")]
    EntryNotFound(i64),
    #[error("collection \"{0}\" already exists")]
    DuplicateCollection(String),
    #[error("collection {0} was not found")]
    CollectionNotFound(i64),
    #[error("invalid value for setting \"{key}\": {reason}")]
    InvalidSetting { key: &'static str, reason: String },
    #[error("migration {version} failed: {message}")]
    Migration { version: u32, message: String },
}

pub type Result<T> = std::result::Result<T, CoreError>;

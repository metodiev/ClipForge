use std::sync::Mutex;

use clipforge_core::{Database, Result};

/// Shared state for Tauri commands.
///
/// A single connection behind a mutex is intentional: SQLite allows one writer
/// and this workload is low-frequency, so pooling would add complexity without
/// throughput gains.
pub struct AppState {
    db: Mutex<Database>,
}

impl AppState {
    pub fn new(db: Database) -> Self {
        Self { db: Mutex::new(db) }
    }

    pub fn with_db<T>(&self, action: impl FnOnce(&mut Database) -> Result<T>) -> Result<T> {
        let mut db = self
            .db
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        action(&mut db)
    }
}

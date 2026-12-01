pub mod collections;
pub mod entries;

use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

use rusqlite::Connection;
use serde_json::Value;

use crate::error::{CoreError, Result};
use crate::platform::{AppMatchKind, ExcludedApp};
use crate::settings::Settings;

/// Embedded migrations, applied in order and tracked with `PRAGMA user_version`.
const MIGRATIONS: &[(u32, &str, &str)] = &[(
    1,
    "0001_init",
    include_str!("../../../../migrations/0001_init.sql"),
)];

/// SQLite-backed store for clipboard history, settings and collections.
pub struct Database {
    conn: Connection,
}

impl Database {
    /// Opens (or creates) the database at `path` and applies pending migrations.
    pub fn open(path: impl AsRef<Path>) -> Result<Self> {
        let conn = Connection::open(path)?;
        Self::prepare(conn)
    }

    pub fn open_in_memory() -> Result<Self> {
        Self::prepare(Connection::open_in_memory()?)
    }

    fn prepare(conn: Connection) -> Result<Self> {
        conn.busy_timeout(std::time::Duration::from_secs(5))?;
        conn.execute_batch(
            "PRAGMA foreign_keys = ON;
             PRAGMA journal_mode = WAL;
             PRAGMA synchronous = NORMAL;
             PRAGMA temp_store = MEMORY;",
        )?;
        let db = Self { conn };
        db.migrate()?;
        Ok(db)
    }

    fn migrate(&self) -> Result<()> {
        let current: u32 = self
            .conn
            .query_row("PRAGMA user_version", [], |row| row.get(0))?;
        for (version, name, sql) in MIGRATIONS {
            if *version <= current {
                continue;
            }
            self.conn.execute_batch("BEGIN")?;
            let applied = self
                .conn
                .execute_batch(sql)
                .and_then(|()| {
                    self.conn
                        .execute_batch(&format!("PRAGMA user_version = {version}"))
                })
                .and_then(|()| self.conn.execute_batch("COMMIT"));
            if let Err(error) = applied {
                let _ = self.conn.execute_batch("ROLLBACK");
                return Err(CoreError::Migration {
                    version: *version,
                    message: format!("{name}: {error}"),
                });
            }
        }
        Ok(())
    }

    pub fn schema_version(&self) -> Result<u32> {
        Ok(self
            .conn
            .query_row("PRAGMA user_version", [], |row| row.get(0))?)
    }

    /// Effective journal mode; useful for diagnostics and startup checks.
    pub fn journal_mode(&self) -> Result<String> {
        Ok(self
            .conn
            .query_row("PRAGMA journal_mode", [], |row| row.get(0))?)
    }

    pub(crate) fn conn(&self) -> &Connection {
        &self.conn
    }

    pub(crate) fn conn_mut(&mut self) -> &mut Connection {
        &mut self.conn
    }

    /// Loads settings, falling back to defaults for absent keys.
    pub fn load_settings(&self) -> Result<Settings> {
        let mut map = serde_json::Map::new();
        let mut statement = self.conn.prepare("SELECT key, value FROM settings")?;
        let rows = statement.query_map([], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
        })?;
        for row in rows {
            let (key, raw) = row?;
            let value: Value = serde_json::from_str(&raw)?;
            map.insert(key, value);
        }
        let settings: Settings = if map.is_empty() {
            Settings::default()
        } else {
            serde_json::from_value(Value::Object(map))?
        };
        settings.validate()?;
        Ok(settings)
    }

    /// Persists settings atomically, per field, after validation.
    pub fn save_settings(&mut self, settings: &Settings) -> Result<()> {
        settings.validate()?;
        let Value::Object(fields) = serde_json::to_value(settings)? else {
            unreachable!("Settings always serializes to a JSON object");
        };
        let now = now_ms();
        let tx = self.conn.transaction()?;
        {
            let mut statement = tx.prepare(
                "INSERT INTO settings (key, value, updated_at) VALUES (?1, ?2, ?3)
                 ON CONFLICT (key) DO UPDATE SET value = excluded.value, updated_at = excluded.updated_at",
            )?;
            for (key, value) in fields {
                statement.execute(rusqlite::params![key, value.to_string(), now])?;
            }
        }
        tx.commit()?;
        Ok(())
    }

    pub fn list_excluded_apps(&self) -> Result<Vec<ExcludedApp>> {
        let mut statement = self.conn.prepare(
            "SELECT id, match_kind, pattern FROM excluded_apps ORDER BY match_kind, pattern",
        )?;
        let rows = statement.query_map([], |row| {
            Ok((
                row.get::<_, i64>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, String>(2)?,
            ))
        })?;
        let mut apps = Vec::new();
        for row in rows {
            let (id, kind, pattern) = row?;
            let match_kind = AppMatchKind::parse(&kind).ok_or_else(|| CoreError::Migration {
                version: self.schema_version().unwrap_or(0),
                message: format!("unknown excluded app match kind {kind}"),
            })?;
            apps.push(ExcludedApp {
                id,
                match_kind,
                pattern,
            });
        }
        Ok(apps)
    }

    /// Adds an exclusion. Returns `false` when the rule already existed.
    pub fn add_excluded_app(&mut self, match_kind: AppMatchKind, pattern: &str) -> Result<bool> {
        let pattern = pattern.trim();
        if pattern.is_empty() {
            return Err(CoreError::InvalidSetting {
                key: "excludedApps",
                reason: "pattern must not be empty".into(),
            });
        }
        let changed = self.conn.execute(
            "INSERT INTO excluded_apps (match_kind, pattern, created_at) VALUES (?1, ?2, ?3)
             ON CONFLICT (match_kind, pattern) DO NOTHING",
            rusqlite::params![match_kind.as_str(), pattern, now_ms()],
        )?;
        Ok(changed > 0)
    }

    pub fn remove_excluded_app(&mut self, id: i64) -> Result<bool> {
        Ok(self
            .conn
            .execute("DELETE FROM excluded_apps WHERE id = ?1", [id])?
            > 0)
    }
}

/// Wall-clock timestamp in milliseconds, the storage format for all timestamps.
pub fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|elapsed| elapsed.as_millis() as i64)
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::Theme;

    #[test]
    fn migrations_apply_and_are_idempotent() {
        let db = Database::open_in_memory().unwrap();
        assert_eq!(db.schema_version().unwrap(), 1);
        db.migrate().unwrap();
        assert_eq!(db.schema_version().unwrap(), 1);
    }

    #[test]
    fn settings_default_when_empty_and_roundtrip() {
        let mut db = Database::open_in_memory().unwrap();
        assert_eq!(db.load_settings().unwrap(), Settings::default());

        let settings = Settings {
            history_limit: 42,
            theme: Theme::Dark,
            retention_days: Some(30),
            ..Default::default()
        };
        db.save_settings(&settings).unwrap();
        assert_eq!(db.load_settings().unwrap(), settings);
    }

    #[test]
    fn invalid_settings_are_rejected_before_writing() {
        let mut db = Database::open_in_memory().unwrap();
        let settings = Settings {
            history_limit: 1,
            ..Default::default()
        };
        assert!(db.save_settings(&settings).is_err());
        assert_eq!(db.load_settings().unwrap(), Settings::default());
    }

    #[test]
    fn excluded_apps_are_unique() {
        let mut db = Database::open_in_memory().unwrap();
        assert!(db
            .add_excluded_app(AppMatchKind::BundleId, "com.1password.1password")
            .unwrap());
        assert!(!db
            .add_excluded_app(AppMatchKind::BundleId, "com.1password.1password")
            .unwrap());
        let apps = db.list_excluded_apps().unwrap();
        assert_eq!(apps.len(), 1);
        assert_eq!(apps[0].pattern, "com.1password.1password");
        assert!(db.remove_excluded_app(apps[0].id).unwrap());
        assert!(db.list_excluded_apps().unwrap().is_empty());
    }
}

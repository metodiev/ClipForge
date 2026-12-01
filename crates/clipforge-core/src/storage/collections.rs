use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};

use crate::error::{CoreError, Result};
use crate::model::ClipboardEntry;

use super::entries::{row_to_entry, ENTRY_COLUMNS};
use super::{now_ms, Database};

pub const COLLECTION_NAME_MAX_CHARS: usize = 80;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Collection {
    pub id: i64,
    pub name: String,
    pub description: Option<String>,
    pub entry_count: u32,
    pub created_at: i64,
    pub updated_at: i64,
}

impl Database {
    pub fn create_collection(
        &mut self,
        name: &str,
        description: Option<&str>,
    ) -> Result<Collection> {
        let name = validate_name(name)?;
        if self.find_collection_id(&name)?.is_some() {
            return Err(CoreError::DuplicateCollection(name));
        }
        let now = now_ms();
        self.conn().execute(
            "INSERT INTO collections (name, description, created_at, updated_at) VALUES (?1, ?2, ?3, ?3)",
            params![name, description, now],
        )?;
        Ok(Collection {
            id: self.conn().last_insert_rowid(),
            name,
            description: description.map(str::to_owned),
            entry_count: 0,
            created_at: now,
            updated_at: now,
        })
    }

    pub fn list_collections(&self) -> Result<Vec<Collection>> {
        let mut statement = self.conn().prepare(
            "SELECT c.id, c.name, c.description, c.created_at, c.updated_at,
                    (SELECT COUNT(*) FROM collection_entries ce
                     JOIN clipboard_entries e ON e.id = ce.entry_id
                     WHERE ce.collection_id = c.id AND e.deleted_at IS NULL)
             FROM collections c
             ORDER BY c.name COLLATE NOCASE",
        )?;
        let rows = statement.query_map([], |row| {
            Ok(Collection {
                id: row.get(0)?,
                name: row.get(1)?,
                description: row.get(2)?,
                entry_count: row.get::<_, i64>(5)? as u32,
                created_at: row.get(3)?,
                updated_at: row.get(4)?,
            })
        })?;
        Ok(rows.collect::<std::result::Result<Vec<_>, _>>()?)
    }

    pub fn update_collection(
        &mut self,
        id: i64,
        name: &str,
        description: Option<&str>,
    ) -> Result<()> {
        let name = validate_name(name)?;
        if let Some(existing) = self.find_collection_id(&name)? {
            if existing != id {
                return Err(CoreError::DuplicateCollection(name));
            }
        }
        let changed = self.conn().execute(
            "UPDATE collections SET name = ?2, description = ?3, updated_at = ?4 WHERE id = ?1",
            params![id, name, description, now_ms()],
        )?;
        if changed == 0 {
            return Err(CoreError::CollectionNotFound(id));
        }
        Ok(())
    }

    pub fn delete_collection(&mut self, id: i64) -> Result<()> {
        let changed = self
            .conn()
            .execute("DELETE FROM collections WHERE id = ?1", [id])?;
        if changed == 0 {
            return Err(CoreError::CollectionNotFound(id));
        }
        Ok(())
    }

    /// Adds an entry to a collection. Returns `false` when already present.
    pub fn add_to_collection(&mut self, collection_id: i64, entry_id: i64) -> Result<bool> {
        self.ensure_collection(collection_id)?;
        self.ensure_entry(entry_id)?;
        let changed = self.conn().execute(
            "INSERT INTO collection_entries (collection_id, entry_id, added_at) VALUES (?1, ?2, ?3)
             ON CONFLICT DO NOTHING",
            params![collection_id, entry_id, now_ms()],
        )?;
        Ok(changed > 0)
    }

    pub fn remove_from_collection(&mut self, collection_id: i64, entry_id: i64) -> Result<bool> {
        let changed = self.conn().execute(
            "DELETE FROM collection_entries WHERE collection_id = ?1 AND entry_id = ?2",
            params![collection_id, entry_id],
        )?;
        Ok(changed > 0)
    }

    /// Live entries in a collection, newest first.
    pub fn collection_entries(&self, collection_id: i64) -> Result<Vec<ClipboardEntry>> {
        self.ensure_collection(collection_id)?;
        let sql = format!(
            "SELECT {ENTRY_COLUMNS} FROM clipboard_entries e
             JOIN collection_entries ce ON ce.entry_id = e.id
             WHERE ce.collection_id = ?1 AND e.deleted_at IS NULL
             ORDER BY e.last_copied_at DESC, e.id DESC"
        );
        let mut statement = self.conn().prepare(&sql)?;
        let rows = statement.query_map([collection_id], row_to_entry)?;
        Ok(rows.collect::<std::result::Result<Vec<_>, _>>()?)
    }

    pub fn collection_ids_for_entry(&self, entry_id: i64) -> Result<Vec<i64>> {
        let mut statement = self
            .conn()
            .prepare("SELECT collection_id FROM collection_entries WHERE entry_id = ?1")?;
        let rows = statement.query_map([entry_id], |row| row.get(0))?;
        Ok(rows.collect::<std::result::Result<Vec<_>, _>>()?)
    }

    fn find_collection_id(&self, name: &str) -> Result<Option<i64>> {
        lookup(
            self.conn(),
            "SELECT id FROM collections WHERE name = ?1",
            name,
        )
    }

    fn ensure_collection(&self, collection_id: i64) -> Result<()> {
        if lookup(
            self.conn(),
            "SELECT id FROM collections WHERE id = ?1",
            collection_id,
        )?
        .is_none()
        {
            return Err(CoreError::CollectionNotFound(collection_id));
        }
        Ok(())
    }

    fn ensure_entry(&self, entry_id: i64) -> Result<()> {
        if lookup(
            self.conn(),
            "SELECT id FROM clipboard_entries WHERE id = ?1 AND deleted_at IS NULL",
            entry_id,
        )?
        .is_none()
        {
            return Err(CoreError::EntryNotFound(entry_id));
        }
        Ok(())
    }
}

fn lookup(conn: &Connection, sql: &str, value: impl rusqlite::ToSql) -> Result<Option<i64>> {
    Ok(conn.query_row(sql, [value], |row| row.get(0)).ok())
}

fn validate_name(name: &str) -> Result<String> {
    let name = name.trim();
    if name.is_empty() {
        return Err(CoreError::InvalidSetting {
            key: "collectionName",
            reason: "must not be empty".into(),
        });
    }
    if name.chars().count() > COLLECTION_NAME_MAX_CHARS {
        return Err(CoreError::InvalidSetting {
            key: "collectionName",
            reason: format!("must be at most {COLLECTION_NAME_MAX_CHARS} characters"),
        });
    }
    Ok(name.to_owned())
}

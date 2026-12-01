use rusqlite::types::Value;
use rusqlite::{params, params_from_iter, Row};
use serde::{Deserialize, Serialize};

use crate::error::{CoreError, Result};
use crate::model::{
    Category, ClipboardEntry, ClipboardPayload, InsertOutcome, NewEntry, PayloadKind, StoredBlob,
};

use super::Database;

pub(crate) const ENTRY_COLUMNS: &str =
    "e.id, e.payload_kind, e.category, e.content, e.content_html, e.preview, \
     e.size_bytes, e.is_pinned, e.is_favorite, e.is_sensitive, e.source_app_name, \
     e.source_app_id, e.created_at, e.last_copied_at, e.expires_at";

/// Keyset pagination cursor over `(last_copied_at, id)` in descending order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct EntryCursor {
    pub last_copied_at: i64,
    pub id: i64,
}

/// IPC and storage use snake_case keys throughout; see `tests/ipc_contract.rs`.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct EntryQuery {
    /// Substring or FTS term. Case-insensitive.
    pub text: Option<String>,
    pub category: Option<Category>,
    pub pinned_only: bool,
    pub favorites_only: bool,
    pub created_after: Option<i64>,
    pub created_before: Option<i64>,
    /// Entries that look like credentials are included by default; the UI can
    /// hide them.
    pub include_sensitive: bool,
    /// Restricts the page to entries in this collection.
    pub collection_id: Option<i64>,
    pub cursor: Option<EntryCursor>,
    pub limit: u32,
}

impl Default for EntryQuery {
    fn default() -> Self {
        Self {
            text: None,
            category: None,
            pinned_only: false,
            favorites_only: false,
            created_after: None,
            created_before: None,
            include_sensitive: true,
            collection_id: None,
            cursor: None,
            limit: 50,
        }
    }
}

impl EntryQuery {
    pub fn with_limit(limit: u32) -> Self {
        Self {
            limit,
            ..Self::default()
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Page {
    pub entries: Vec<ClipboardEntry>,
    pub next_cursor: Option<EntryCursor>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CategoryCount {
    pub category: Category,
    pub count: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HistoryStats {
    pub total: u64,
    pub pinned: u64,
    pub favorites: u64,
    pub sensitive: u64,
    pub by_category: Vec<CategoryCount>,
}

/// Shortest query handled by the trigram FTS index; shorter terms use LIKE.
const FTS_MIN_CHARS: usize = 3;
const MAX_PAGE_SIZE: u32 = 200;

impl Database {
    /// Inserts a new entry, or promotes the existing live entry with the same
    /// content hash so re-copying content does not create duplicates.
    pub fn insert_or_promote(&mut self, new: &NewEntry) -> Result<InsertOutcome> {
        let tx = self.conn_mut().transaction()?;

        let existing: Option<i64> = tx
            .query_row(
                "SELECT id FROM clipboard_entries WHERE content_hash = ?1 AND deleted_at IS NULL",
                [&new.content_hash[..]],
                |row| row.get(0),
            )
            .ok();

        if let Some(entry_id) = existing {
            tx.execute(
                "UPDATE clipboard_entries
                 SET last_copied_at = ?2,
                     is_sensitive = MAX(is_sensitive, ?3),
                     source_app_name = COALESCE(?4, source_app_name),
                     source_app_id = COALESCE(?5, source_app_id),
                     expires_at = ?6
                 WHERE id = ?1",
                params![
                    entry_id,
                    new.now,
                    i64::from(new.is_sensitive),
                    new.source_app.name,
                    new.source_app.id,
                    new.expires_at
                ],
            )?;
            tx.commit()?;
            return Ok(InsertOutcome {
                entry_id,
                promoted: true,
            });
        }

        let payload = &new.payload;
        let content: Option<String> = match payload {
            ClipboardPayload::Text { text } => Some(text.clone()),
            ClipboardPayload::Html { text, .. } => text.clone(),
            ClipboardPayload::Files { paths } => Some(paths.join("\n")),
            ClipboardPayload::Image { .. } => None,
        };

        tx.execute(
            "INSERT INTO clipboard_entries (
                payload_kind, category, content, content_html, preview, content_hash,
                size_bytes, is_pinned, is_favorite, is_sensitive, source_app_name,
                source_app_id, created_at, last_copied_at, expires_at
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, 0, 0, ?8, ?9, ?10, ?11, ?11, ?12)",
            params![
                payload.kind().as_str(),
                new.category.as_str(),
                content.as_deref(),
                payload.html(),
                new.preview,
                &new.content_hash[..],
                payload.size_bytes() as i64,
                i64::from(new.is_sensitive),
                new.source_app.name,
                new.source_app.id,
                new.now,
                new.expires_at
            ],
        )?;
        let entry_id = tx.last_insert_rowid();

        if let Some((mime, bytes)) = payload.image() {
            tx.execute(
                "INSERT INTO entry_blobs (entry_id, mime, byte_len, data) VALUES (?1, ?2, ?3, ?4)",
                params![entry_id, mime, bytes.len() as i64, bytes],
            )?;
        }

        tx.commit()?;
        Ok(InsertOutcome {
            entry_id,
            promoted: false,
        })
    }

    /// Page of live entries, newest first.
    pub fn list_entries(&self, query: &EntryQuery) -> Result<Page> {
        let limit = query.limit.clamp(1, MAX_PAGE_SIZE);
        let mut filters: Vec<String> = vec!["e.deleted_at IS NULL".into()];
        let mut values: Vec<Value> = Vec::new();
        let mut full_text_search = false;

        if let Some(text) = query
            .text
            .as_deref()
            .map(str::trim)
            .filter(|t| !t.is_empty())
        {
            if text.chars().count() >= FTS_MIN_CHARS {
                filters.push("entries_fts MATCH ?".into());
                values.push(Value::Text(fts_phrase(text)));
                full_text_search = true;
            } else {
                filters
                    .push("(e.content LIKE ? ESCAPE '\\' OR e.preview LIKE ? ESCAPE '\\')".into());
                let pattern = format!("%{}%", escape_like(text));
                values.push(Value::Text(pattern.clone()));
                values.push(Value::Text(pattern));
            }
        }
        if let Some(category) = query.category {
            filters.push("e.category = ?".into());
            values.push(Value::Text(category.as_str().into()));
        }
        if query.pinned_only {
            filters.push("e.is_pinned = 1".into());
        }
        if query.favorites_only {
            filters.push("e.is_favorite = 1".into());
        }
        if !query.include_sensitive {
            filters.push("e.is_sensitive = 0".into());
        }
        if let Some(collection_id) = query.collection_id {
            filters.push(
                "EXISTS (SELECT 1 FROM collection_entries ce
                          WHERE ce.entry_id = e.id AND ce.collection_id = ?)"
                    .into(),
            );
            values.push(Value::Integer(collection_id));
        }
        if let Some(after) = query.created_after {
            filters.push("e.created_at >= ?".into());
            values.push(Value::Integer(after));
        }
        if let Some(before) = query.created_before {
            filters.push("e.created_at <= ?".into());
            values.push(Value::Integer(before));
        }
        if let Some(cursor) = query.cursor {
            filters.push("(e.last_copied_at < ? OR (e.last_copied_at = ? AND e.id < ?))".into());
            values.push(Value::Integer(cursor.last_copied_at));
            values.push(Value::Integer(cursor.last_copied_at));
            values.push(Value::Integer(cursor.id));
        }

        values.push(Value::Integer(i64::from(limit) + 1));
        // Only touch the FTS table when a full-text term is present: joining it
        // unconditionally would scan the entire index for every list request.
        let from = if full_text_search {
            "clipboard_entries e JOIN entries_fts ON entries_fts.rowid = e.id"
        } else {
            "clipboard_entries e"
        };
        let sql = format!(
            "SELECT {ENTRY_COLUMNS} FROM {from}
             WHERE {filters}
             ORDER BY e.last_copied_at DESC, e.id DESC
             LIMIT ?",
            filters = filters.join(" AND ")
        );

        let mut statement = self.conn().prepare(&sql)?;
        let mut entries = statement
            .query_map(params_from_iter(values.iter()), row_to_entry)?
            .collect::<std::result::Result<Vec<_>, _>>()?;

        let next_cursor = if entries.len() > limit as usize {
            entries.truncate(limit as usize);
            entries.last().map(|entry| EntryCursor {
                last_copied_at: entry.last_copied_at,
                id: entry.id,
            })
        } else {
            None
        };
        Ok(Page {
            entries,
            next_cursor,
        })
    }

    pub fn get_entry(&self, id: i64) -> Result<ClipboardEntry> {
        let sql = format!(
            "SELECT {ENTRY_COLUMNS} FROM clipboard_entries e WHERE e.id = ?1 AND e.deleted_at IS NULL"
        );
        self.conn()
            .query_row(&sql, [id], row_to_entry)
            .map_err(|error| match error {
                rusqlite::Error::QueryReturnedNoRows => CoreError::EntryNotFound(id),
                other => other.into(),
            })
    }

    pub fn get_blob(&self, entry_id: i64) -> Result<Option<StoredBlob>> {
        let blob = self
            .conn()
            .query_row(
                "SELECT mime, data FROM entry_blobs WHERE entry_id = ?1",
                [entry_id],
                |row| {
                    Ok(StoredBlob {
                        mime: row.get(0)?,
                        data: row.get(1)?,
                    })
                },
            )
            .ok();
        Ok(blob)
    }

    pub fn set_pinned(&mut self, id: i64, pinned: bool) -> Result<()> {
        self.set_flag(id, "is_pinned", pinned)
    }

    pub fn set_favorite(&mut self, id: i64, favorite: bool) -> Result<()> {
        self.set_flag(id, "is_favorite", favorite)
    }

    /// Promotes an entry to the top of the history without changing its
    /// payload, used when the user copies an entry back to the clipboard.
    pub fn touch_entry(&mut self, id: i64, now: i64) -> Result<()> {
        let changed = self.conn().execute(
            "UPDATE clipboard_entries SET last_copied_at = ?2 WHERE id = ?1 AND deleted_at IS NULL",
            params![id, now],
        )?;
        if changed == 0 {
            return Err(CoreError::EntryNotFound(id));
        }
        Ok(())
    }

    fn set_flag(&mut self, id: i64, column: &str, value: bool) -> Result<()> {
        let changed = self.conn().execute(
            &format!(
                "UPDATE clipboard_entries SET {column} = ?2 WHERE id = ?1 AND deleted_at IS NULL"
            ),
            params![id, i64::from(value)],
        )?;
        if changed == 0 {
            return Err(CoreError::EntryNotFound(id));
        }
        Ok(())
    }

    /// Soft-deletes an entry. Re-copying the same content afterwards creates a
    /// fresh entry, which matches user expectations for "delete then copy".
    pub fn delete_entry(&mut self, id: i64) -> Result<()> {
        let changed = self.conn().execute(
            "UPDATE clipboard_entries SET deleted_at = ?2 WHERE id = ?1 AND deleted_at IS NULL",
            params![id, super::now_ms()],
        )?;
        if changed == 0 {
            return Err(CoreError::EntryNotFound(id));
        }
        Ok(())
    }

    /// Soft-deletes history. Pinned and favorite entries survive unless
    /// `include_protected` is true.
    pub fn clear_history(&mut self, include_protected: bool) -> Result<u64> {
        let filter = if include_protected {
            ""
        } else {
            " AND is_pinned = 0 AND is_favorite = 0"
        };
        let changed = self.conn().execute(
            &format!(
                "UPDATE clipboard_entries SET deleted_at = ?1 WHERE deleted_at IS NULL{filter}"
            ),
            params![super::now_ms()],
        )?;
        Ok(changed as u64)
    }

    /// Hard-deletes entries whose retention deadline has passed.
    pub fn purge_expired(&mut self, now: i64) -> Result<u64> {
        let changed = self.conn().execute(
            "DELETE FROM clipboard_entries WHERE deleted_at IS NULL AND expires_at IS NOT NULL AND expires_at <= ?1",
            [now],
        )?;
        Ok(changed as u64)
    }

    /// Hard-deletes soft-deleted rows older than `deleted_before`.
    pub fn purge_deleted(&mut self, deleted_before: i64) -> Result<u64> {
        let changed = self.conn().execute(
            "DELETE FROM clipboard_entries WHERE deleted_at IS NOT NULL AND deleted_at <= ?1",
            [deleted_before],
        )?;
        Ok(changed as u64)
    }

    /// Enforces the history capacity, keeping pinned and favorite entries.
    pub fn trim_to_limit(&mut self, limit: u32) -> Result<u64> {
        let changed = self.conn().execute(
            "DELETE FROM clipboard_entries WHERE id IN (
                 SELECT id FROM clipboard_entries
                 WHERE deleted_at IS NULL AND is_pinned = 0 AND is_favorite = 0
                 ORDER BY last_copied_at DESC, id DESC
                 LIMIT -1 OFFSET ?1
             )",
            [i64::from(limit)],
        )?;
        Ok(changed as u64)
    }

    pub fn count_entries(&self) -> Result<u64> {
        Ok(self.conn().query_row(
            "SELECT COUNT(*) FROM clipboard_entries WHERE deleted_at IS NULL",
            [],
            |row| row.get::<_, i64>(0),
        )? as u64)
    }

    /// Sidebar statistics in a single round trip.
    pub fn history_stats(&self) -> Result<HistoryStats> {
        let (total, pinned, favorites, sensitive) = self.conn().query_row(
            "SELECT COUNT(*),
                    COALESCE(SUM(is_pinned), 0),
                    COALESCE(SUM(is_favorite), 0),
                    COALESCE(SUM(is_sensitive), 0)
             FROM clipboard_entries WHERE deleted_at IS NULL",
            [],
            |row| {
                Ok((
                    row.get::<_, i64>(0)? as u64,
                    row.get::<_, i64>(1)? as u64,
                    row.get::<_, i64>(2)? as u64,
                    row.get::<_, i64>(3)? as u64,
                ))
            },
        )?;

        let mut statement = self.conn().prepare(
            "SELECT category, COUNT(*) FROM clipboard_entries
             WHERE deleted_at IS NULL GROUP BY category",
        )?;
        let rows = statement.query_map([], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, i64>(1)? as u64))
        })?;
        let mut by_category = Vec::new();
        for row in rows {
            let (category, count) = row?;
            if let Some(category) = Category::parse(&category) {
                by_category.push(CategoryCount { category, count });
            }
        }
        by_category.sort_by_key(|entry| entry.category.as_str());

        Ok(HistoryStats {
            total,
            pinned,
            favorites,
            sensitive,
            by_category,
        })
    }
}

pub(crate) fn row_to_entry(row: &Row<'_>) -> rusqlite::Result<ClipboardEntry> {
    let payload_kind: String = row.get(1)?;
    let category: String = row.get(2)?;
    Ok(ClipboardEntry {
        id: row.get(0)?,
        payload_kind: PayloadKind::parse(&payload_kind).unwrap_or(PayloadKind::Text),
        category: Category::parse(&category).unwrap_or(Category::Other),
        content: row.get(3)?,
        content_html: row.get(4)?,
        preview: row.get(5)?,
        size_bytes: row.get::<_, i64>(6)? as u64,
        is_pinned: row.get::<_, i64>(7)? != 0,
        is_favorite: row.get::<_, i64>(8)? != 0,
        is_sensitive: row.get::<_, i64>(9)? != 0,
        source_app_name: row.get(10)?,
        source_app_id: row.get(11)?,
        created_at: row.get(12)?,
        last_copied_at: row.get(13)?,
        expires_at: row.get(14)?,
    })
}

/// Quotes a user query as an FTS5 phrase so operators cannot leak into the
/// index syntax.
fn fts_phrase(text: &str) -> String {
    format!("\"{}\"", text.replace('"', "\"\""))
}

fn escape_like(text: &str) -> String {
    text.replace('\\', "\\\\")
        .replace('%', "\\%")
        .replace('_', "\\_")
}

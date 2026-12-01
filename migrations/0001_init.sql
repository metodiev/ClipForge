-- ClipForge schema v1
--
-- Timestamps are Unix epoch milliseconds (UTC) stored as INTEGER.
-- Deletes are soft (deleted_at) so the partial unique index on content_hash
-- only governs live rows and previously deleted content can be captured again.

CREATE TABLE clipboard_entries (
    id              INTEGER PRIMARY KEY AUTOINCREMENT,
    payload_kind    TEXT    NOT NULL CHECK (payload_kind IN ('text', 'html', 'image', 'files')),
    category        TEXT    NOT NULL CHECK (category IN ('text', 'code', 'image', 'url', 'files', 'email', 'other')),
    content         TEXT,
    content_html    TEXT,
    preview         TEXT    NOT NULL,
    content_hash    BLOB    NOT NULL,
    size_bytes      INTEGER NOT NULL CHECK (size_bytes >= 0),
    is_pinned       INTEGER NOT NULL DEFAULT 0 CHECK (is_pinned IN (0, 1)),
    is_favorite     INTEGER NOT NULL DEFAULT 0 CHECK (is_favorite IN (0, 1)),
    is_sensitive    INTEGER NOT NULL DEFAULT 0 CHECK (is_sensitive IN (0, 1)),
    source_app_name TEXT,
    source_app_id   TEXT,
    created_at      INTEGER NOT NULL,
    last_copied_at  INTEGER NOT NULL,
    expires_at      INTEGER,
    deleted_at      INTEGER
);

-- One live row per payload: re-copying an existing payload promotes the row
-- instead of inserting a duplicate (see storage::entries::insert_or_promote).
CREATE UNIQUE INDEX ux_entries_hash_live
    ON clipboard_entries (content_hash)
    WHERE deleted_at IS NULL;

CREATE INDEX ix_entries_recent
    ON clipboard_entries (last_copied_at DESC, id DESC)
    WHERE deleted_at IS NULL;

CREATE INDEX ix_entries_pinned_recent
    ON clipboard_entries (last_copied_at DESC, id DESC)
    WHERE deleted_at IS NULL AND is_pinned = 1;

CREATE INDEX ix_entries_favorite_recent
    ON clipboard_entries (last_copied_at DESC, id DESC)
    WHERE deleted_at IS NULL AND is_favorite = 1;

CREATE INDEX ix_entries_category_recent
    ON clipboard_entries (category, last_copied_at DESC, id DESC)
    WHERE deleted_at IS NULL;

CREATE INDEX ix_entries_expiry
    ON clipboard_entries (expires_at)
    WHERE expires_at IS NOT NULL AND deleted_at IS NULL;

-- Binary payloads live outside the main table so list queries never read
-- image bytes.
CREATE TABLE entry_blobs (
    entry_id INTEGER PRIMARY KEY REFERENCES clipboard_entries (id) ON DELETE CASCADE,
    mime     TEXT    NOT NULL,
    byte_len INTEGER NOT NULL,
    data     BLOB    NOT NULL
);

CREATE TABLE collections (
    id          INTEGER PRIMARY KEY AUTOINCREMENT,
    name        TEXT    NOT NULL COLLATE NOCASE UNIQUE,
    description TEXT,
    created_at  INTEGER NOT NULL,
    updated_at  INTEGER NOT NULL
);

CREATE TABLE collection_entries (
    collection_id INTEGER NOT NULL REFERENCES collections (id) ON DELETE CASCADE,
    entry_id      INTEGER NOT NULL REFERENCES clipboard_entries (id) ON DELETE CASCADE,
    added_at      INTEGER NOT NULL,
    PRIMARY KEY (collection_id, entry_id)
) WITHOUT ROWID;

CREATE INDEX ix_collection_entries_entry
    ON collection_entries (entry_id);

CREATE TABLE settings (
    key        TEXT PRIMARY KEY,
    value      TEXT    NOT NULL,
    updated_at INTEGER NOT NULL
) WITHOUT ROWID;

CREATE TABLE excluded_apps (
    id         INTEGER PRIMARY KEY AUTOINCREMENT,
    match_kind TEXT    NOT NULL CHECK (match_kind IN ('bundle_id', 'exe_name', 'wm_class')),
    pattern    TEXT    NOT NULL,
    created_at INTEGER NOT NULL,
    UNIQUE (match_kind, pattern)
);

-- Full-text index. The trigram tokenizer provides substring matching (and
-- works for CJK text); queries shorter than three characters fall back to
-- LIKE in storage::entries.
CREATE VIRTUAL TABLE entries_fts USING fts5 (
    content,
    preview,
    content = 'clipboard_entries',
    content_rowid = 'id',
    tokenize = 'trigram'
);

CREATE TRIGGER trg_entries_fts_insert AFTER INSERT ON clipboard_entries BEGIN
    INSERT INTO entries_fts (rowid, content, preview)
    VALUES (new.id, new.content, new.preview);
END;

CREATE TRIGGER trg_entries_fts_delete AFTER DELETE ON clipboard_entries BEGIN
    INSERT INTO entries_fts (entries_fts, rowid, content, preview)
    VALUES ('delete', old.id, old.content, old.preview);
END;

CREATE TRIGGER trg_entries_fts_update AFTER UPDATE OF content, preview ON clipboard_entries BEGIN
    INSERT INTO entries_fts (entries_fts, rowid, content, preview)
    VALUES ('delete', old.id, old.content, old.preview);
    INSERT INTO entries_fts (rowid, content, preview)
    VALUES (new.id, new.content, new.preview);
END;

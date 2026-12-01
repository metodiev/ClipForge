# Database design

SQLite is the single source of truth. The schema lives in `migrations/` and is
applied automatically at startup by `clipforge_core::storage::Database`.

## Migration policy

- Migrations are append-only, numbered (`0001_init.sql`, `0002_…`) and tracked
  with `PRAGMA user_version`.
- Each migration runs inside a transaction; a failure rolls back and aborts
  startup with a typed `CoreError::Migration`, never a partially migrated DB.
- Embedded with `include_str!`, so the binary never depends on files on disk.
- Never edit a shipped migration; add a new one.

## Tables

### `clipboard_entries`

| Column | Type | Notes |
| --- | --- | --- |
| `id` | INTEGER PK | Autoincrement. |
| `payload_kind` | TEXT | `text`, `html`, `image`, `files` (checked). |
| `category` | TEXT | `text`, `code`, `image`, `url`, `files`, `email`, `other` (checked). |
| `content` | TEXT NULL | Plain text, HTML fallback, or newline-joined file paths. NULL for images. |
| `content_html` | TEXT NULL | Rich markup for pasting with formatting. |
| `preview` | TEXT | One-line, control-character-free preview for the list. |
| `content_hash` | BLOB(32) | SHA-256 over kind + payload bytes. |
| `size_bytes` | INTEGER | Stored payload size. |
| `is_pinned`, `is_favorite` | INTEGER 0/1 | Protected entries are never trimmed or cleared implicitly. |
| `is_sensitive` | INTEGER 0/1 | Result of the credential heuristic; never contains the reason or content. |
| `source_app_name`, `source_app_id` | TEXT NULL | Best-effort foreground application. |
| `created_at`, `last_copied_at` | INTEGER | Epoch milliseconds (UTC). |
| `expires_at` | INTEGER NULL | Retention deadline. |
| `deleted_at` | INTEGER NULL | Soft delete marker. |

Deliberate deviations from the brief's sketch: `content_type` is split into
`payload_kind` (how it was captured) and `category` (what it looks like), and
`preview` is materialised so list rendering never decodes payloads.

**Duplicate suppression.** `ux_entries_hash_live` is a *partial* unique index on
`content_hash` where `deleted_at IS NULL`. Re-copying existing content promotes
the row (`last_copied_at` updated) instead of creating a duplicate, while deleted
content can be captured again as a new row.

**Indexes** cover every list path: recent, pinned-recent, favorite-recent,
category+recent and expiry. All are partial (`deleted_at IS NULL`) so they stay
small as history churns.

### `entry_blobs`

`(entry_id PK → clipboard_entries.id ON DELETE CASCADE, mime, byte_len, data)`.
Binary payloads are stored out of line so `SELECT` on history never reads image
bytes and the list stays fast with large images.

### `collections` / `collection_entries`

Collections are user-defined groupings. `name` is `COLLATE NOCASE UNIQUE`.
`collection_entries` is a `WITHOUT ROWID` join table with cascading deletes and a
reverse index for "which collections contain this entry".

### `settings`

Key/value store (`key TEXT PK, value TEXT /* JSON */, updated_at`). `Settings` is
serialised per field as snake_case JSON (the whole IPC surface uses snake_case;
see `crates/clipforge-core/tests/ipc_contract.rs`). Missing keys fall back to
defaults and the whole struct is validated on read *and* write. Invalid values are
rejected rather than silently clamped.

### `excluded_apps`

`(id, match_kind ∈ {bundle_id, exe_name, wm_class}, pattern, created_at)` with
`UNIQUE (match_kind, pattern)`. Patterns support `*` wildcards, are matched
case-insensitively against both the source id and name.

### `entries_fts` (FTS5)

External-content FTS5 table over `content` and `preview` using the **trigram**
tokenizer:

- substring search (`script` matches `TypeScript`) and CJK support, which the
  default `unicode61` tokenizer cannot provide;
- `content = 'clipboard_entries'` avoids duplicating payload text;
- triggers keep the index in sync on insert, delete and content update.

Queries of 1–2 characters use `LIKE` with escaped wildcards because trigram
tokens need three characters. User input is always quoted as an FTS phrase so
query operators (`AND`, `NEAR`, `*`) cannot leak into the matcher.

## Delete, retention and purge semantics

| Operation | Effect |
| --- | --- |
| Delete entry | `deleted_at = now`; row and blob remain until purge, so an accidental delete can be recovered by tooling. Re-copying the same content creates a new entry. |
| Clear history | Soft-deletes all live entries; pinned/favorite rows survive unless explicitly included. |
| Trim to capacity | Hard-deletes the oldest **unprotected** entries beyond `historyLimit`. |
| Retention purge | Hard-deletes entries whose `expires_at <= now`. |
| Secure delete | `purge_deleted(cutoff)` hard-deletes soft-deleted rows (and cascading blobs); the UI triggers it immediately for "secure delete". |

SQLite does not guarantee physical erasure on flash storage; encryption at rest
(Phase 5) is the mitigation for that limitation and is documented as such.

## Timestamps

All timestamps are epoch milliseconds UTC (`INTEGER`), computed by
`storage::now_ms()`. No SQLite date strings, no timezone ambiguity, trivially
comparable and indexable.

## Size and performance notes

- 50,000 entries with average 1 KB text ≈ 60–80 MB plus FTS index; acceptable for
  a local app. The FTS trigram index is the largest component (~2–3× text size).
- List queries use keyset pagination on `(last_copied_at, id)`, never `OFFSET`,
  so page N costs the same as page 1.
- Writes are serialised through a single connection (WAL, `synchronous=NORMAL`).

## Encryption (planned, Phase 5)

SQLCipher is the intended mechanism: `rusqlite` with `bundled-sqlcipher`, key
generated on first run, stored in the OS secret store (Keychain / DPAPI /
libsecret), and `PRAGMA key` issued before migrations. Until that feature flag is
implemented and tested on all three platforms, ClipForge stores data unencrypted
and says so in the UI — it does not claim encryption.

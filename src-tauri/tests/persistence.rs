//! Verifies the on-disk persistence path the desktop shell uses: a real file
//! database, the WAL settings applied at open, and data surviving a reopen.

use clipforge_core::{
    CaptureResult, CaptureService, ClipboardPayload, Database, EntryQuery, ExclusionMatcher,
    Settings, SourceApplication,
};
use clipforge_lib::state::AppState;

fn capture(db: &mut Database, text: &str, now: i64) {
    let service = CaptureService::new(&Settings::default(), ExclusionMatcher::default());
    let result = service
        .handle(
            db,
            ClipboardPayload::Text { text: text.into() },
            SourceApplication {
                name: Some("Terminal".into()),
                id: Some("com.apple.Terminal".into()),
            },
            now,
        )
        .unwrap();
    assert!(matches!(result, CaptureResult::Stored(_)));
}

#[test]
fn file_database_persists_entries_across_reopen() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("clipforge.sqlite3");

    {
        let mut db = Database::open(&path).unwrap();
        capture(&mut db, "first entry", 1_000);
        capture(&mut db, "second entry", 2_000);
        assert_eq!(db.count_entries().unwrap(), 2);
    }

    let db = Database::open(&path).unwrap();
    assert_eq!(db.schema_version().unwrap(), 1);
    let page = db.list_entries(&EntryQuery::with_limit(10)).unwrap();
    assert_eq!(page.entries.len(), 2);
    // Newest first.
    assert_eq!(page.entries[0].content.as_deref(), Some("second entry"));
    assert_eq!(
        page.entries[0].source_app_id.as_deref(),
        Some("com.apple.Terminal")
    );

    let journal_mode = db.journal_mode().expect("journal mode is readable");
    assert_eq!(journal_mode.to_lowercase(), "wal");
}

#[test]
fn app_state_serialises_access_to_one_connection() {
    let directory = tempfile::tempdir().unwrap();
    let db = Database::open(directory.path().join("state.sqlite3")).unwrap();
    let state = AppState::new(db);

    state
        .with_db(|db| {
            capture(db, "through app state", 1_000);
            Ok(())
        })
        .unwrap();

    let count = state.with_db(|db| db.count_entries()).unwrap();
    assert_eq!(count, 1);

    // An error must not poison the mutex for later commands.
    assert!(state
        .with_db(|db| db.delete_entry(9_999).map(|_| ()))
        .is_err());
    assert_eq!(state.with_db(|db| db.count_entries()).unwrap(), 1);
}

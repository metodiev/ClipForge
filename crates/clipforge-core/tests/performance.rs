//! Performance baseline for the history store.
//!
//! Ignored by default because seeding 50,000 rows is slow in debug builds and
//! CI timing is noisy. Run explicitly:
//!
//! ```bash
//! cargo test -p clipforge-core --release --test performance -- --ignored --nocapture
//! ```
//!
//! The assertions are deliberately loose: they catch algorithmic regressions
//! (a table scan where an index existed) without failing on slow machines.
//! The measured numbers are recorded in `docs/performance.md`.

use std::time::{Duration, Instant};

use clipforge_core::hash::content_hash;
use clipforge_core::{
    Category, ClipboardPayload, Database, EntryQuery, NewEntry, SourceApplication,
};

const SEED_ROWS: usize = 50_000;
const WORDS: [&str; 10] = [
    "invoice", "snippet", "release", "review", "deploy", "meeting", "design", "budget", "roadmap",
    "incident",
];

fn entry(index: usize) -> NewEntry {
    let word = WORDS[index % WORDS.len()];
    let text = format!(
        "{word} note {index}: the quick brown fox jumps over the lazy dog while the team reviews \
         the quarterly plan and takes notes about item {index}"
    );
    let payload = ClipboardPayload::Text { text };
    let hash = content_hash(&payload);
    NewEntry {
        payload,
        category: Category::Text,
        preview: format!("{word} note {index}"),
        content_hash: hash,
        is_sensitive: false,
        source_app: SourceApplication {
            name: Some("Bench".into()),
            id: Some("dev.clipforge.bench".into()),
        },
        now: 1_700_000_000_000 + index as i64,
        expires_at: None,
    }
}

fn seed(db: &mut Database) {
    for index in 0..SEED_ROWS {
        db.insert_or_promote(&entry(index)).unwrap();
    }
}

fn time<T>(label: &str, budget: Duration, action: impl FnOnce() -> T) -> T {
    let start = Instant::now();
    let value = action();
    let elapsed = start.elapsed();
    println!("{label:<38} {:>9.2} ms", elapsed.as_secs_f64() * 1000.0);
    assert!(
        elapsed <= budget,
        "{label} took {elapsed:?}, budget is {budget:?}"
    );
    value
}

#[test]
#[ignore = "performance baseline; run explicitly in release mode"]
fn history_performance_at_50k_rows() {
    let mut db = Database::open_in_memory().unwrap();

    let seed_start = Instant::now();
    seed(&mut db);
    println!(
        "{:<38} {:>9.2} s",
        "seed 50,000 entries",
        seed_start.elapsed().as_secs_f64()
    );
    assert_eq!(db.count_entries().unwrap(), SEED_ROWS as u64);

    let first_page = time("first page (limit 50)", Duration::from_millis(500), || {
        db.list_entries(&EntryQuery::with_limit(50)).unwrap()
    });
    assert_eq!(first_page.entries.len(), 50);

    time(
        "full-text search 'quarterly'",
        Duration::from_millis(500),
        || {
            let query = EntryQuery {
                text: Some("quarterly".into()),
                ..EntryQuery::with_limit(50)
            };
            let page = db.list_entries(&query).unwrap();
            assert_eq!(page.entries.len(), 50);
        },
    );

    time(
        "LIKE fallback search 'qu'",
        Duration::from_millis(1500),
        || {
            let query = EntryQuery {
                text: Some("qu".into()),
                ..EntryQuery::with_limit(50)
            };
            assert!(!db.list_entries(&query).unwrap().entries.is_empty());
        },
    );

    time(
        "category filter (url, empty)",
        Duration::from_millis(200),
        || {
            let query = EntryQuery {
                category: Some(Category::Url),
                ..EntryQuery::with_limit(50)
            };
            assert!(db.list_entries(&query).unwrap().entries.is_empty());
        },
    );

    time("walk 500 pages of 50", Duration::from_millis(2000), || {
        let mut query = EntryQuery::with_limit(50);
        let mut pages = 0;
        let mut rows = 0;
        loop {
            let page = db.list_entries(&query).unwrap();
            pages += 1;
            rows += page.entries.len();
            match page.next_cursor {
                Some(cursor) if pages < 500 => query.cursor = Some(cursor),
                _ => break,
            }
        }
        assert_eq!(rows, 500 * 50);
    });

    time("100 inserts", Duration::from_millis(2000), || {
        for index in SEED_ROWS..SEED_ROWS + 100 {
            db.insert_or_promote(&entry(index)).unwrap();
        }
    });

    time("trim to 10,000", Duration::from_millis(2000), || {
        let removed = db.trim_to_limit(10_000).unwrap();
        assert_eq!(removed as usize, SEED_ROWS + 100 - 10_000);
    });

    // Keep the prune path honest too: deleting a large history must not be
    // quadratic in the number of rows.
    time(
        "clear remaining history",
        Duration::from_millis(2000),
        || {
            assert_eq!(db.clear_history(true).unwrap(), 10_000);
        },
    );
}

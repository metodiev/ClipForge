use clipforge_core::{
    CaptureResult, CaptureService, Category, ClipboardPayload, CoreError, Database, EntryQuery,
    ExclusionMatcher, Settings, SourceApplication,
};

fn database() -> Database {
    Database::open_in_memory().unwrap()
}

fn capture(db: &mut Database, text: &str, now: i64) -> i64 {
    let service = CaptureService::new(&Settings::default(), ExclusionMatcher::default());
    match service
        .handle(
            db,
            ClipboardPayload::Text { text: text.into() },
            SourceApplication::default(),
            now,
        )
        .unwrap()
    {
        CaptureResult::Stored(outcome) => outcome.entry_id,
        CaptureResult::Skipped(reason) => panic!("unexpected skip: {reason:?}"),
    }
}

fn texts(page: &clipforge_core::Page) -> Vec<&str> {
    page.entries
        .iter()
        .map(|entry| entry.content.as_deref().unwrap_or(""))
        .collect()
}

#[test]
fn full_text_search_finds_substrings_and_ignores_case() {
    let mut db = database();
    capture(&mut db, "Rust ownership and borrowing", 1_000);
    capture(&mut db, "TypeScript generics explained", 2_000);
    capture(&mut db, "unrelated note", 3_000);

    let query = EntryQuery {
        text: Some("OWNERSHIP".into()),
        ..EntryQuery::with_limit(20)
    };
    let page = db.list_entries(&query).unwrap();
    assert_eq!(texts(&page), ["Rust ownership and borrowing"]);

    // Substring inside a word, which the trigram tokenizer supports.
    let query = EntryQuery {
        text: Some("script".into()),
        ..EntryQuery::with_limit(20)
    };
    assert_eq!(db.list_entries(&query).unwrap().entries.len(), 1);
}

#[test]
fn short_queries_fall_back_to_like_escaping() {
    let mut db = database();
    capture(&mut db, "100% done", 1_000);
    capture(&mut db, "1000 items", 2_000);

    let query = EntryQuery {
        text: Some("0%".into()),
        ..EntryQuery::with_limit(20)
    };
    let page = db.list_entries(&query).unwrap();
    assert_eq!(texts(&page), ["100% done"]);
}

#[test]
fn pagination_walks_every_entry_once() {
    let mut db = database();
    for index in 0..5 {
        capture(&mut db, &format!("item {index}"), 1_000 + index);
    }

    let mut seen = Vec::new();
    let mut query = EntryQuery::with_limit(2);
    loop {
        let page = db.list_entries(&query).unwrap();
        assert!(page.entries.len() <= 2);
        seen.extend(page.entries.into_iter().map(|entry| entry.id));
        match page.next_cursor {
            Some(cursor) => query.cursor = Some(cursor),
            None => break,
        }
    }
    seen.sort_unstable();
    seen.dedup();
    assert_eq!(seen.len(), 5);
}

#[test]
fn filters_by_pin_favorite_category_and_sensitivity() {
    let mut db = database();
    let plain = capture(&mut db, "plain text", 1_000);
    let pinned = capture(&mut db, "pinned text", 2_000);
    let favorite = capture(&mut db, "favorite text", 3_000);
    let secret = capture(&mut db, "password=hunter2", 4_000);
    capture(&mut db, "https://example.com", 5_000);

    db.set_pinned(pinned, true).unwrap();
    db.set_favorite(favorite, true).unwrap();

    let query = EntryQuery {
        pinned_only: true,
        ..EntryQuery::with_limit(20)
    };
    assert_eq!(db.list_entries(&query).unwrap().entries.len(), 1);

    let query = EntryQuery {
        favorites_only: true,
        ..EntryQuery::with_limit(20)
    };
    assert_eq!(db.list_entries(&query).unwrap().entries[0].id, favorite);

    let query = EntryQuery {
        category: Some(Category::Url),
        ..EntryQuery::with_limit(20)
    };
    assert_eq!(db.list_entries(&query).unwrap().entries.len(), 1);

    let query = EntryQuery {
        include_sensitive: false,
        ..EntryQuery::with_limit(20)
    };
    let ids: Vec<i64> = db
        .list_entries(&query)
        .unwrap()
        .entries
        .iter()
        .map(|entry| entry.id)
        .collect();
    assert!(!ids.contains(&secret));
    assert!(ids.contains(&plain));
    assert!(db.get_entry(secret).unwrap().is_sensitive);
}

#[test]
fn deleted_content_can_be_captured_again() {
    let mut db = database();
    let first = capture(&mut db, "temporary", 1_000);
    db.delete_entry(first).unwrap();
    assert!(matches!(
        db.get_entry(first),
        Err(CoreError::EntryNotFound(_))
    ));

    let second = capture(&mut db, "temporary", 2_000);
    assert_ne!(first, second);
    assert_eq!(db.count_entries().unwrap(), 1);
}

#[test]
fn clear_history_keeps_protected_entries() {
    let mut db = database();
    let keep = capture(&mut db, "keep me", 1_000);
    capture(&mut db, "drop me", 2_000);
    db.set_pinned(keep, true).unwrap();

    assert_eq!(db.clear_history(false).unwrap(), 1);
    assert_eq!(db.count_entries().unwrap(), 1);

    capture(&mut db, "another", 3_000);
    // Two live entries remain (the pinned one plus "another").
    assert_eq!(db.clear_history(true).unwrap(), 2);
    assert_eq!(db.count_entries().unwrap(), 0);
}

#[test]
fn retention_purge_removes_expired_entries_only() {
    let mut db = database();
    let settings = Settings {
        retention_days: Some(1),
        ..Default::default()
    };
    let service = CaptureService::new(&settings, ExclusionMatcher::default());
    service
        .handle(
            &mut db,
            ClipboardPayload::Text { text: "old".into() },
            SourceApplication::default(),
            0,
        )
        .unwrap();
    service
        .handle(
            &mut db,
            ClipboardPayload::Text { text: "new".into() },
            SourceApplication::default(),
            86_400_000,
        )
        .unwrap();

    // "old" expires at the 1-day mark, "new" one day later.
    assert_eq!(db.purge_expired(1).unwrap(), 0);
    assert_eq!(db.purge_expired(86_400_000).unwrap(), 1);
    assert_eq!(db.count_entries().unwrap(), 1);
    assert_eq!(db.purge_expired(200_000_000).unwrap(), 1);
    assert_eq!(db.count_entries().unwrap(), 0);
}

#[test]
fn trimming_respects_pins_and_favorites() {
    let mut db = database();
    let pinned = capture(&mut db, "old but pinned", 1_000);
    let favorite = capture(&mut db, "old but favorite", 2_000);
    capture(&mut db, "old plain", 3_000);
    capture(&mut db, "recent plain", 4_000);
    capture(&mut db, "newest", 5_000);
    db.set_pinned(pinned, true).unwrap();
    db.set_favorite(favorite, true).unwrap();

    // Only unprotected entries count towards the capacity: one of the three
    // plain entries is dropped, pins and favorites are always kept.
    assert_eq!(db.trim_to_limit(2).unwrap(), 1);
    let page = db.list_entries(&EntryQuery::with_limit(20)).unwrap();
    let ids: Vec<i64> = page.entries.iter().map(|entry| entry.id).collect();
    assert!(ids.contains(&pinned));
    assert!(ids.contains(&favorite));
    assert_eq!(ids.len(), 4);
}

#[test]
fn images_are_stored_out_of_band() {
    let mut db = database();
    let service = CaptureService::new(&Settings::default(), ExclusionMatcher::default());
    let result = service
        .handle(
            &mut db,
            ClipboardPayload::Image {
                mime: "image/png".into(),
                bytes: vec![9, 8, 7, 6],
            },
            SourceApplication {
                name: Some("Preview".into()),
                id: Some("com.apple.Preview".into()),
            },
            1_000,
        )
        .unwrap();
    let CaptureResult::Stored(outcome) = result else {
        panic!("image should be stored");
    };
    let blob = db.get_blob(outcome.entry_id).unwrap().unwrap();
    assert_eq!(blob.mime, "image/png");
    assert_eq!(blob.data, vec![9, 8, 7, 6]);

    let entry = db.get_entry(outcome.entry_id).unwrap();
    assert_eq!(entry.category, Category::Image);
    assert_eq!(entry.source_app_name.as_deref(), Some("Preview"));
}

#[test]
fn collections_group_entries_and_cascade() {
    let mut db = database();
    let entry = capture(&mut db, "collect me", 1_000);
    let other = capture(&mut db, "other", 2_000);

    let collection = db
        .create_collection("Snippets", Some("reusable bits"))
        .unwrap();
    assert!(matches!(
        db.create_collection("snippets", None),
        Err(CoreError::DuplicateCollection(_))
    ));

    assert!(db.add_to_collection(collection.id, entry).unwrap());
    assert!(!db.add_to_collection(collection.id, entry).unwrap());
    assert_eq!(db.list_collections().unwrap()[0].entry_count, 1);

    let entries = db.collection_entries(collection.id).unwrap();
    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0].id, entry);
    assert_eq!(db.collection_ids_for_entry(entry).unwrap(), [collection.id]);

    assert!(db.remove_from_collection(collection.id, entry).unwrap());
    assert!(db.add_to_collection(collection.id, other).unwrap());
    db.delete_collection(collection.id).unwrap();
    assert!(db.list_collections().unwrap().is_empty());
    assert!(db.collection_entries(collection.id).is_err());
}

#[test]
fn settings_reject_invalid_values_and_unknown_entries_fail_cleanly() {
    let mut db = database();
    assert!(matches!(
        db.set_pinned(404, true),
        Err(CoreError::EntryNotFound(404))
    ));
    assert!(matches!(
        db.delete_entry(404),
        Err(CoreError::EntryNotFound(404))
    ));
    assert!(db
        .add_excluded_app(clipforge_core::AppMatchKind::ExeName, "   ")
        .is_err());
}

#[test]
fn collection_filter_pages_only_members() {
    let mut db = database();
    let first = capture(&mut db, "first snippet", 1_000);
    let second = capture(&mut db, "second snippet", 2_000);
    capture(&mut db, "unrelated", 3_000);

    let collection = db.create_collection("Snippets", None).unwrap();
    db.add_to_collection(collection.id, first).unwrap();
    db.add_to_collection(collection.id, second).unwrap();

    let query = EntryQuery {
        collection_id: Some(collection.id),
        ..EntryQuery::with_limit(10)
    };
    let page = db.list_entries(&query).unwrap();
    assert_eq!(page.entries.len(), 2);
    assert_eq!(page.entries[0].id, second);
    assert_eq!(page.entries[1].id, first);

    // Paging inside a collection keeps the filter.
    let query = EntryQuery {
        collection_id: Some(collection.id),
        limit: 1,
        ..EntryQuery::with_limit(1)
    };
    let page = db.list_entries(&query).unwrap();
    assert_eq!(page.entries.len(), 1);
    let next = db
        .list_entries(&EntryQuery {
            collection_id: Some(collection.id),
            cursor: page.next_cursor,
            ..EntryQuery::with_limit(1)
        })
        .unwrap();
    assert_eq!(next.entries.len(), 1);
    assert_ne!(next.entries[0].id, page.entries[0].id);
}

#[test]
fn history_stats_match_the_visible_entries() {
    let mut db = database();
    let pinned = capture(&mut db, "pinned", 1_000);
    let favorite = capture(&mut db, "favorite", 2_000);
    capture(&mut db, "password=hunter2", 3_000);
    capture(&mut db, "https://example.com", 4_000);
    db.set_pinned(pinned, true).unwrap();
    db.set_favorite(favorite, true).unwrap();

    let stats = db.history_stats().unwrap();
    assert_eq!(stats.total, 4);
    assert_eq!(stats.pinned, 1);
    assert_eq!(stats.favorites, 1);
    assert_eq!(stats.sensitive, 1);
    let url = stats
        .by_category
        .iter()
        .find(|entry| entry.category == Category::Url)
        .unwrap();
    assert_eq!(url.count, 1);
    assert_eq!(
        stats
            .by_category
            .iter()
            .map(|entry| entry.count)
            .sum::<u64>(),
        4
    );

    // Deleted rows leave the statistics.
    db.delete_entry(favorite).unwrap();
    let stats = db.history_stats().unwrap();
    assert_eq!(stats.total, 3);
    assert_eq!(stats.favorites, 0);
}

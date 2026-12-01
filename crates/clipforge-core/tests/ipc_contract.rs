//! Locks the JSON contract between the React frontend (`src/lib/types.ts`) and
//! the Rust IPC layer.
//!
//! The frontend builds these payloads by hand, so a serde rename on the Rust
//! side would silently drop filters (for example an ignored `pinned_only` flag
//! would show every entry in the Pinned view). These tests fail loudly instead.

use clipforge_core::settings::Theme;
use clipforge_core::{
    Category, ClipboardEntry, EntryQuery, Page, PayloadKind, SensitivePolicy, Settings,
};

#[test]
fn entry_query_accepts_the_payload_the_frontend_sends() {
    let json = r#"{
        "limit": 50,
        "include_sensitive": true,
        "pinned_only": true,
        "favorites_only": false,
        "text": "ownership",
        "category": "url",
        "cursor": { "last_copied_at": 1700000000000, "id": 42 }
    }"#;

    let query: EntryQuery = serde_json::from_str(json).unwrap();
    assert_eq!(query.limit, 50);
    assert!(query.include_sensitive);
    assert!(query.pinned_only);
    assert!(!query.favorites_only);
    assert_eq!(query.text.as_deref(), Some("ownership"));
    assert_eq!(query.category, Some(Category::Url));
    let cursor = query.cursor.expect("cursor must deserialize");
    assert_eq!(cursor.last_copied_at, 1_700_000_000_000);
    assert_eq!(cursor.id, 42);
}

#[test]
fn entry_query_defaults_are_safe_for_partial_payloads() {
    let query: EntryQuery = serde_json::from_str(r#"{"limit": 20}"#).unwrap();
    assert_eq!(query.limit, 20);
    assert!(query.include_sensitive);
    assert!(!query.pinned_only);
    assert!(!query.favorites_only);
    assert!(query.cursor.is_none());
}

#[test]
fn entry_query_serializes_with_snake_case_keys() {
    let query = EntryQuery {
        pinned_only: true,
        category: Some(Category::Code),
        ..EntryQuery::with_limit(10)
    };
    let value = serde_json::to_value(&query).unwrap();
    assert_eq!(value["pinned_only"], true);
    assert_eq!(value["include_sensitive"], true);
    assert_eq!(value["category"], "code");
    assert!(value.get("pinnedOnly").is_none());
}

#[test]
fn clipboard_entry_and_page_keys_match_the_typescript_types() {
    let entry = ClipboardEntry {
        id: 7,
        payload_kind: PayloadKind::Text,
        category: Category::Text,
        content: Some("hello".into()),
        content_html: None,
        preview: "hello".into(),
        size_bytes: 5,
        is_pinned: true,
        is_favorite: false,
        is_sensitive: false,
        source_app_name: Some("Terminal".into()),
        source_app_id: None,
        created_at: 1,
        last_copied_at: 2,
        expires_at: None,
    };
    let page = Page {
        entries: vec![entry],
        next_cursor: None,
    };

    let value = serde_json::to_value(&page).unwrap();
    let entry = &value["entries"][0];
    for key in [
        "payload_kind",
        "content_html",
        "size_bytes",
        "is_pinned",
        "is_favorite",
        "is_sensitive",
        "source_app_name",
        "created_at",
        "last_copied_at",
        "expires_at",
    ] {
        assert!(entry.get(key).is_some(), "missing key {key} in {entry}");
    }
    assert_eq!(entry["payload_kind"], "text");
    assert!(value.get("next_cursor").is_some());

    // And it must round-trip back, which is what `get_entry` relies on.
    let decoded: Page = serde_json::from_value(value).unwrap();
    assert_eq!(decoded.entries.len(), 1);
    assert!(decoded.entries[0].is_pinned);
    assert_eq!(decoded.entries[0].payload_kind, PayloadKind::Text);
}

#[test]
fn settings_use_snake_case_keys_and_roundtrip() {
    let settings = Settings {
        history_limit: 250,
        theme: Theme::Dark,
        sensitive_policy: SensitivePolicy::Ignore,
        retention_days: Some(14),
        ..Default::default()
    };

    let value = serde_json::to_value(&settings).unwrap();
    for key in [
        "monitoring_enabled",
        "history_limit",
        "retention_days",
        "store_images",
        "capture_html",
        "start_at_login",
        "minimize_to_tray",
        "sensitive_policy",
        "poll_interval_ms",
        "max_image_bytes",
        "max_text_bytes",
        "global_shortcut",
    ] {
        assert!(value.get(key).is_some(), "missing settings key {key}");
    }
    assert_eq!(value["theme"], "dark");
    assert_eq!(value["sensitive_policy"], "ignore");

    let decoded: Settings = serde_json::from_value(value).unwrap();
    assert_eq!(decoded, settings);

    // Partial payloads fall back to defaults instead of failing.
    let partial: Settings = serde_json::from_str(r#"{"history_limit": 300}"#).unwrap();
    assert_eq!(partial.history_limit, 300);
    assert!(partial.monitoring_enabled);
}

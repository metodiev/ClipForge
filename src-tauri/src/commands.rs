use std::sync::Arc;

use clipforge_core::{
    ClipboardEntry, ClipboardPayload, Collection, Database, EntryQuery, Page, Settings,
};
use tauri::State;

use crate::monitor::{MonitorHandle, MonitorStatus};
use crate::state::AppState;
use crate::storage::now_ms;

type CommandResult<T> = std::result::Result<T, String>;

fn with_db<T>(
    state: &State<'_, Arc<AppState>>,
    action: impl FnOnce(&mut Database) -> clipforge_core::Result<T>,
) -> CommandResult<T> {
    state.with_db(action).map_err(|error| error.to_string())
}

#[tauri::command]
pub fn list_entries(state: State<'_, Arc<AppState>>, query: EntryQuery) -> CommandResult<Page> {
    with_db(&state, |db| db.list_entries(&query))
}

#[tauri::command]
pub fn get_entry(state: State<'_, Arc<AppState>>, id: i64) -> CommandResult<ClipboardEntry> {
    with_db(&state, |db| db.get_entry(id))
}

/// Copies an entry back to the system clipboard and promotes it in history.
///
/// The write is performed by the monitor thread so the clipboard has a single
/// owner and the resulting clipboard change is recognised as ClipForge's own
/// write (and therefore not captured as a new entry).
#[tauri::command]
pub fn copy_entry(
    state: State<'_, Arc<AppState>>,
    monitor: State<'_, MonitorHandle>,
    id: i64,
) -> CommandResult<()> {
    let payload = with_db(&state, |db| payload_for(db, id))?;
    monitor.write(payload)?;
    with_db(&state, |db| db.touch_entry(id, now_ms()))
}

/// Rebuilds the stored payload for an entry, including blob-backed images.
fn payload_for(db: &Database, id: i64) -> clipforge_core::Result<ClipboardPayload> {
    use clipforge_core::PayloadKind;

    let entry = db.get_entry(id)?;
    match entry.payload_kind {
        PayloadKind::Text => entry
            .content
            .map(|text| ClipboardPayload::Text { text })
            .ok_or_else(|| missing_payload(id, "text")),
        PayloadKind::Html => {
            let html = entry
                .content_html
                .ok_or_else(|| missing_payload(id, "HTML"))?;
            Ok(ClipboardPayload::Html {
                html,
                text: entry.content,
            })
        }
        PayloadKind::Image => {
            let blob = db
                .get_blob(id)?
                .ok_or_else(|| missing_payload(id, "image"))?;
            Ok(ClipboardPayload::Image {
                mime: blob.mime,
                bytes: blob.data,
            })
        }
        PayloadKind::Files => Ok(ClipboardPayload::Files {
            paths: entry
                .content
                .unwrap_or_default()
                .lines()
                .filter(|line| !line.trim().is_empty())
                .map(str::to_owned)
                .collect(),
        }),
    }
}

fn missing_payload(id: i64, kind: &str) -> clipforge_core::CoreError {
    clipforge_core::CoreError::InvalidSetting {
        key: "entry",
        reason: format!("entry {id} has no stored {kind} payload"),
    }
}

#[tauri::command]
pub fn delete_entry(state: State<'_, Arc<AppState>>, id: i64) -> CommandResult<()> {
    with_db(&state, |db| db.delete_entry(id))
}

#[tauri::command]
pub fn clear_history(
    state: State<'_, Arc<AppState>>,
    include_protected: bool,
) -> CommandResult<u64> {
    with_db(&state, |db| db.clear_history(include_protected))
}

#[tauri::command]
pub fn set_pinned(state: State<'_, Arc<AppState>>, id: i64, pinned: bool) -> CommandResult<()> {
    with_db(&state, |db| db.set_pinned(id, pinned))
}

#[tauri::command]
pub fn set_favorite(state: State<'_, Arc<AppState>>, id: i64, favorite: bool) -> CommandResult<()> {
    with_db(&state, |db| db.set_favorite(id, favorite))
}

#[tauri::command]
pub fn list_collections(state: State<'_, Arc<AppState>>) -> CommandResult<Vec<Collection>> {
    with_db(&state, |db| db.list_collections())
}

#[tauri::command]
pub fn get_settings(state: State<'_, Arc<AppState>>) -> CommandResult<Settings> {
    with_db(&state, |db| db.load_settings())
}

/// Warnings produced while applying settings to the operating system.
///
/// The settings are always persisted first; a shortcut the OS refuses or a login
/// item that cannot be written must not discard the user's other changes, but it
/// must be reported.
#[derive(Debug, Clone, Default, serde::Serialize)]
pub struct SaveOutcome {
    pub warnings: Vec<String>,
}

/// Persists settings and applies them to the running monitor, the global
/// shortcut, the tray menu and the login item.
#[tauri::command]
pub fn save_settings(
    app: tauri::AppHandle,
    state: State<'_, Arc<AppState>>,
    monitor: State<'_, MonitorHandle>,
    settings: Settings,
) -> CommandResult<SaveOutcome> {
    with_db(&state, |db| db.save_settings(&settings))?;
    monitor.reload_settings();

    let mut warnings = Vec::new();
    if let Err(message) = crate::shortcut::apply(&app, &settings.global_shortcut) {
        warnings.push(message);
    }
    if let Err(message) = crate::autostart::apply(&app, settings.start_at_login) {
        warnings.push(message);
    }
    crate::tray::sync(&app);
    Ok(SaveOutcome { warnings })
}

/// Reveals the window (used after a tray action or from the frontend).
#[tauri::command]
pub fn show_main_window(app: tauri::AppHandle) {
    crate::window::show_main(&app);
}

#[tauri::command]
pub fn monitor_status(monitor: State<'_, MonitorHandle>) -> CommandResult<MonitorStatus> {
    Ok(monitor.status())
}

/// Pauses or resumes clipboard capture. The choice is persisted, so it survives
/// a restart, and it applies to the monitor thread immediately.
#[tauri::command]
pub fn set_monitoring(
    app: tauri::AppHandle,
    state: State<'_, Arc<AppState>>,
    monitor: State<'_, MonitorHandle>,
    enabled: bool,
) -> CommandResult<MonitorStatus> {
    let mut settings = with_db(&state, |db| db.load_settings())?;
    settings.monitoring_enabled = enabled;
    with_db(&state, |db| db.save_settings(&settings))?;
    monitor.reload_settings();
    crate::tray::sync(&app);
    Ok(monitor.status())
}

#[tauri::command]
pub fn list_excluded_apps(
    state: State<'_, Arc<AppState>>,
) -> CommandResult<Vec<clipforge_core::ExcludedApp>> {
    with_db(&state, |db| db.list_excluded_apps())
}

#[tauri::command]
pub fn add_excluded_app(
    state: State<'_, Arc<AppState>>,
    monitor: State<'_, MonitorHandle>,
    match_kind: clipforge_core::AppMatchKind,
    pattern: String,
) -> CommandResult<bool> {
    let added = with_db(&state, |db| db.add_excluded_app(match_kind, &pattern))?;
    if added {
        monitor.reload_settings();
    }
    Ok(added)
}

#[tauri::command]
pub fn remove_excluded_app(
    state: State<'_, Arc<AppState>>,
    monitor: State<'_, MonitorHandle>,
    id: i64,
) -> CommandResult<bool> {
    let removed = with_db(&state, |db| db.remove_excluded_app(id))?;
    if removed {
        monitor.reload_settings();
    }
    Ok(removed)
}

/// Sidebar statistics: total, pinned, favorites, sensitive and per-category.
#[tauri::command]
pub fn history_stats(
    state: State<'_, Arc<AppState>>,
) -> CommandResult<clipforge_core::storage::entries::HistoryStats> {
    with_db(&state, |db| db.history_stats())
}

#[tauri::command]
pub fn create_collection(
    state: State<'_, Arc<AppState>>,
    name: String,
    description: Option<String>,
) -> CommandResult<Collection> {
    with_db(&state, |db| {
        db.create_collection(&name, description.as_deref())
    })
}

#[tauri::command]
pub fn update_collection(
    state: State<'_, Arc<AppState>>,
    id: i64,
    name: String,
    description: Option<String>,
) -> CommandResult<()> {
    with_db(&state, |db| {
        db.update_collection(id, &name, description.as_deref())
    })
}

#[tauri::command]
pub fn delete_collection(state: State<'_, Arc<AppState>>, id: i64) -> CommandResult<()> {
    with_db(&state, |db| db.delete_collection(id))
}

#[tauri::command]
pub fn add_to_collection(
    state: State<'_, Arc<AppState>>,
    collection_id: i64,
    entry_id: i64,
) -> CommandResult<bool> {
    with_db(&state, |db| db.add_to_collection(collection_id, entry_id))
}

#[tauri::command]
pub fn remove_from_collection(
    state: State<'_, Arc<AppState>>,
    collection_id: i64,
    entry_id: i64,
) -> CommandResult<bool> {
    with_db(&state, |db| {
        db.remove_from_collection(collection_id, entry_id)
    })
}

/// Collections that contain an entry, used to render the preview panel's
/// assignment state.
#[tauri::command]
pub fn collections_for_entry(
    state: State<'_, Arc<AppState>>,
    entry_id: i64,
) -> CommandResult<Vec<i64>> {
    with_db(&state, |db| db.collection_ids_for_entry(entry_id))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn database_with(payload: ClipboardPayload) -> (Database, i64) {
        let mut db = Database::open_in_memory().unwrap();
        let entry = clipforge_core::NewEntry {
            category: clipforge_core::classify::classify(&payload),
            preview: clipforge_core::preview::build_preview(&payload),
            content_hash: clipforge_core::hash::content_hash(&payload),
            is_sensitive: false,
            source_app: Default::default(),
            now: 1_000,
            expires_at: None,
            payload,
        };
        let outcome = db.insert_or_promote(&entry).unwrap();
        (db, outcome.entry_id)
    }

    #[test]
    fn rebuilds_text_entries() {
        let (db, id) = database_with(ClipboardPayload::Text {
            text: "hello".into(),
        });
        assert_eq!(
            payload_for(&db, id).unwrap(),
            ClipboardPayload::Text {
                text: "hello".into()
            }
        );
    }

    #[test]
    fn rebuilds_html_entries_with_their_plain_text() {
        let (db, id) = database_with(ClipboardPayload::Html {
            html: "<b>rich</b>".into(),
            text: Some("rich".into()),
        });
        let payload = payload_for(&db, id).unwrap();
        assert_eq!(
            payload,
            ClipboardPayload::Html {
                html: "<b>rich</b>".into(),
                text: Some("rich".into()),
            }
        );
        assert_eq!(payload.html(), Some("<b>rich</b>"));
    }

    #[test]
    fn rebuilds_image_entries_from_the_blob_table() {
        let (db, id) = database_with(ClipboardPayload::Image {
            mime: "image/png".into(),
            bytes: vec![1, 2, 3, 4],
        });
        let payload = payload_for(&db, id).unwrap();
        assert_eq!(payload.image(), Some(("image/png", &[1u8, 2, 3, 4][..])));
    }

    #[test]
    fn rebuilds_file_entries_as_path_lists() {
        let (db, id) = database_with(ClipboardPayload::Files {
            paths: vec!["/tmp/a.txt".into(), "/tmp/b.txt".into()],
        });
        assert_eq!(
            payload_for(&db, id).unwrap(),
            ClipboardPayload::Files {
                paths: vec!["/tmp/a.txt".into(), "/tmp/b.txt".into()]
            }
        );
    }

    #[test]
    fn unknown_entry_reports_not_found() {
        let db = Database::open_in_memory().unwrap();
        let error = payload_for(&db, 4242).unwrap_err().to_string();
        assert!(error.contains("4242"), "{error}");
    }
}

use clipforge_core::{
    ClipboardEntry, Collection, Database, EntryQuery, Page, Settings, SourceApplication,
};
use tauri::{AppHandle, State};
use tauri_plugin_clipboard_manager::ClipboardExt;

use crate::state::AppState;
use crate::storage::now_ms;

type CommandResult<T> = std::result::Result<T, String>;

fn describe(error: impl std::fmt::Display) -> String {
    error.to_string()
}

fn with_db<T>(
    state: &State<'_, AppState>,
    action: impl FnOnce(&mut Database) -> clipforge_core::Result<T>,
) -> CommandResult<T> {
    state.with_db(action).map_err(describe)
}

#[tauri::command]
pub fn list_entries(state: State<'_, AppState>, query: EntryQuery) -> CommandResult<Page> {
    with_db(&state, |db| db.list_entries(&query))
}

#[tauri::command]
pub fn get_entry(state: State<'_, AppState>, id: i64) -> CommandResult<ClipboardEntry> {
    with_db(&state, |db| db.get_entry(id))
}

/// Copies a text/HTML entry back to the system clipboard and promotes it.
///
/// Image and file payloads are rejected instead of silently writing something
/// different from what the user selected; native copy-back for them lands in
/// Phase 2 alongside the platform modules.
#[tauri::command]
pub fn copy_entry(app: AppHandle, state: State<'_, AppState>, id: i64) -> CommandResult<()> {
    let (text, kind) = with_db(&state, |db| {
        let entry = db.get_entry(id)?;
        Ok((
            entry
                .content
                .clone()
                .unwrap_or_else(|| entry.preview.clone()),
            entry.payload_kind,
        ))
    })?;

    match kind {
        clipforge_core::PayloadKind::Text | clipforge_core::PayloadKind::Html => {
            app.clipboard()
                .write_text(text)
                .map_err(|error| format!("could not write to the clipboard: {error}"))?;
            with_db(&state, |db| db.touch_entry(id, now_ms()))?;
            Ok(())
        }
        clipforge_core::PayloadKind::Image | clipforge_core::PayloadKind::Files => Err(
            "Copying image and file entries back to the clipboard is not implemented yet.".into(),
        ),
    }
}

#[tauri::command]
pub fn delete_entry(state: State<'_, AppState>, id: i64) -> CommandResult<()> {
    with_db(&state, |db| db.delete_entry(id))
}

#[tauri::command]
pub fn clear_history(state: State<'_, AppState>, include_protected: bool) -> CommandResult<u64> {
    with_db(&state, |db| db.clear_history(include_protected))
}

#[tauri::command]
pub fn set_pinned(state: State<'_, AppState>, id: i64, pinned: bool) -> CommandResult<()> {
    with_db(&state, |db| db.set_pinned(id, pinned))
}

#[tauri::command]
pub fn set_favorite(state: State<'_, AppState>, id: i64, favorite: bool) -> CommandResult<()> {
    with_db(&state, |db| db.set_favorite(id, favorite))
}

#[tauri::command]
pub fn list_collections(state: State<'_, AppState>) -> CommandResult<Vec<Collection>> {
    with_db(&state, |db| db.list_collections())
}

#[tauri::command]
pub fn get_settings(state: State<'_, AppState>) -> CommandResult<Settings> {
    with_db(&state, |db| db.load_settings())
}

#[tauri::command]
pub fn save_settings(state: State<'_, AppState>, settings: Settings) -> CommandResult<()> {
    with_db(&state, |db| db.save_settings(&settings))
}

/// Foreground application of the last capture; empty until the platform
/// modules land in Phase 2. Kept as a command so the UI can show "unknown"
/// truthfully instead of guessing.
#[tauri::command]
pub fn capture_context() -> CommandResult<Option<SourceApplication>> {
    Ok(None)
}

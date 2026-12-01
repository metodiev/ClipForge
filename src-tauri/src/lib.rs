use clipforge_core::Database;
use std::sync::Arc;
use tauri::Manager;

mod commands;
mod monitor;
pub mod platform;
pub mod state;
mod storage;

use state::AppState;

/// Resolves the on-disk database location, creating the app-data directory.
fn database_path(app: &tauri::AppHandle) -> Result<std::path::PathBuf, String> {
    let directory = app
        .path()
        .app_data_dir()
        .map_err(|error| format!("could not resolve the app data directory: {error}"))?;
    std::fs::create_dir_all(&directory)
        .map_err(|error| format!("could not create {}: {error}", directory.display()))?;
    Ok(directory.join("clipforge.sqlite3"))
}

pub fn run() {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "clipforge=info".into()),
        )
        .init();

    tauri::Builder::default()
        .setup(|app| {
            let path = database_path(app.handle())?;
            let db = Database::open(&path).map_err(|error| error.to_string())?;
            // The monitor thread shares the same state, so it is managed as an
            // Arc instead of being owned by the Tauri state container.
            let state = Arc::new(AppState::new(db));
            app.manage(Arc::clone(&state));
            app.manage(monitor::spawn(app.handle().clone(), state));
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::list_entries,
            commands::get_entry,
            commands::copy_entry,
            commands::delete_entry,
            commands::clear_history,
            commands::set_pinned,
            commands::set_favorite,
            commands::list_collections,
            commands::get_settings,
            commands::save_settings,
            commands::monitor_status,
            commands::set_monitoring,
            commands::list_excluded_apps,
            commands::add_excluded_app,
            commands::remove_excluded_app,
            commands::history_stats,
            commands::create_collection,
            commands::update_collection,
            commands::delete_collection,
            commands::add_to_collection,
            commands::remove_from_collection,
            commands::collections_for_entry,
        ])
        .run(tauri::generate_context!())
        .expect("error while running ClipForge");
}

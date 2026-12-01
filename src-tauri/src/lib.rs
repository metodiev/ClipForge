use clipforge_core::Database;
use std::sync::Arc;
use tauri::Manager;

mod autostart;
mod commands;
mod monitor;
pub mod platform;
mod shortcut;
pub mod state;
mod storage;
mod tray;
pub mod window;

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

/// Hides the window instead of exiting when the user closes it and
/// "minimize to tray" is enabled.
fn handle_close_request(window: &tauri::Window, api: &tauri::CloseRequestApi) {
    let minimize = window
        .app_handle()
        .try_state::<Arc<AppState>>()
        .and_then(|state| state.with_db(|db| db.load_settings()).ok())
        .map(|settings| settings.minimize_to_tray)
        .unwrap_or(true);
    if minimize {
        api.prevent_close();
        if let Err(error) = window.hide() {
            tracing::warn!(%error, "could not hide the window");
        }
    }
}

pub fn run() {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "clipforge=info".into()),
        )
        .init();

    let app = tauri::Builder::default()
        .plugin(tauri_plugin_global_shortcut::Builder::new().build())
        .plugin(autostart::plugin())
        .setup(|app| {
            let handle = app.handle().clone();
            let path = database_path(&handle)?;
            let db = Database::open(&path).map_err(|error| error.to_string())?;

            // The monitor thread shares the same state, so it is managed as an
            // Arc instead of being owned by the Tauri state container.
            let state = Arc::new(AppState::new(db));
            app.manage(Arc::clone(&state));

            // The tray reads settings through AppState, so it is built after it.
            let tray = tray::build(&handle)?;
            app.manage(tray);
            tray::sync(&handle);

            app.manage(monitor::spawn(handle.clone(), state));

            if let Some(warning) = shortcut::apply_from_settings(&handle) {
                tracing::warn!(%warning, "starting without a global shortcut");
            }
            if let Some(warning) = autostart::apply_from_settings(&handle) {
                tracing::warn!(%warning, "starting without autostart");
            }
            if window::start_hidden() {
                window::hide_main(&handle);
            }
            Ok(())
        })
        .on_window_event(|window, event| {
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                handle_close_request(window, api);
            }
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
            commands::show_main_window,
        ])
        .build(tauri::generate_context!())
        .expect("error while building ClipForge");

    app.run(|app_handle, event| {
        // Clicking the Dock icon with no visible window should reveal it
        // (macOS); other platforms never emit Reopen.
        if let tauri::RunEvent::Reopen {
            has_visible_windows,
            ..
        } = event
        {
            if !has_visible_windows {
                window::show_main(app_handle);
            }
        }
    });
}

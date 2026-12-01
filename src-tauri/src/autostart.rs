//! Start at login.
//!
//! Uses the platform mechanism through `tauri-plugin-autostart`: a LaunchAgent on
//! macOS, a Run key on Windows and an XDG autostart entry on Linux. Failures are
//! reported as warnings because the setting is not critical to the app working.

use tauri::{AppHandle, Manager};
use tauri_plugin_autostart::ManagerExt;

/// Command-line flag appended to the login item so startup does not steal focus.
const MINIMIZED_FLAG: &str = "--minimized";

pub fn plugin<R: tauri::Runtime>() -> tauri::plugin::TauriPlugin<R> {
    tauri_plugin_autostart::init(
        tauri_plugin_autostart::MacosLauncher::LaunchAgent,
        Some(vec![MINIMIZED_FLAG]),
    )
}

/// Applies `enabled`, doing nothing when the OS already agrees.
pub fn apply(app: &AppHandle, enabled: bool) -> Result<(), String> {
    let manager = app.autolaunch();
    let current = manager
        .is_enabled()
        .map_err(|error| format!("could not read the login item state: {error}"))?;
    if current == enabled {
        return Ok(());
    }
    let result = if enabled {
        manager.enable()
    } else {
        manager.disable()
    };
    result.map_err(|error| {
        format!(
            "could not {} the login item: {error}",
            if enabled { "enable" } else { "disable" }
        )
    })
}

/// Re-applies the stored preference, returning a warning on failure.
pub fn apply_from_settings(app: &AppHandle) -> Option<String> {
    let state = app.try_state::<std::sync::Arc<crate::state::AppState>>()?;
    let settings = state.with_db(|db| db.load_settings()).ok()?;
    match apply(app, settings.start_at_login) {
        Ok(()) => None,
        Err(message) => {
            tracing::warn!(%message, "autostart could not be applied");
            Some(message)
        }
    }
}

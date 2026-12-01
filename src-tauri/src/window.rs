//! Show/hide/focus the main window.
//!
//! All window visibility changes go through this module so the tray, the global
//! shortcut and the frontend behave identically on every platform.

use tauri::{AppHandle, Manager};

pub const MAIN_WINDOW: &str = "main";

/// Brings the window to the front, restoring it from the tray or a minimised
/// state first.
pub fn show_main(app: &AppHandle) {
    if let Some(window) = app.get_webview_window(MAIN_WINDOW) {
        let _ = window.unminimize();
        let _ = window.show();
        let _ = window.set_focus();
    }
}

pub fn hide_main(app: &AppHandle) {
    if let Some(window) = app.get_webview_window(MAIN_WINDOW) {
        let _ = window.hide();
    }
}

/// Hides the window when it is visible, otherwise reveals it. This is what the
/// global shortcut does, so one key both summons and dismisses ClipForge.
pub fn toggle_main(app: &AppHandle) {
    match app.get_webview_window(MAIN_WINDOW) {
        Some(window) => {
            let visible = window.is_visible().unwrap_or(false);
            let focused = window.is_focused().unwrap_or(false);
            if visible && focused {
                let _ = window.hide();
            } else {
                show_main(app);
            }
        }
        None => tracing::warn!("the main window is missing; cannot toggle it"),
    }
}

/// Whether the main window should be shown at startup.
///
/// Autostart launches ClipForge with `--minimized`, because an application that
/// starts with the session should not steal focus from whatever the user is
/// doing.
pub fn start_hidden() -> bool {
    std::env::args().any(|argument| argument == "--minimized")
}

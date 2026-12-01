//! System tray icon and menu.
//!
//! The tray is additive: when the platform has no tray (plain GNOME without an
//! extension), the window and global shortcut remain the primary way in, and the
//! failure is logged rather than treated as fatal.

use std::sync::Arc;

use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::TrayIconBuilder;
use tauri::{AppHandle, Manager, Wry};

use crate::monitor::MonitorHandle;
use crate::state::AppState;
use crate::window;

pub const TRAY_ID: &str = "clipforge-tray";

const MENU_SHOW: &str = "show";
const MENU_TOGGLE_MONITOR: &str = "toggle-monitor";
const MENU_CLEAR: &str = "clear-history";
const MENU_QUIT: &str = "quit";

/// Menu items whose text or state is reflected from the database.
pub struct TrayHandles {
    pause: MenuItem<Wry>,
}

/// Creates the tray icon and menu.
///
/// Returns the handles so monitoring changes can relabel the pause item; the
/// tray itself is owned by Tauri for the lifetime of the app.
pub fn build(app: &AppHandle) -> tauri::Result<TrayHandles> {
    let show = MenuItem::with_id(app, MENU_SHOW, "Open ClipForge", true, None::<&str>)?;
    let pause = MenuItem::with_id(
        app,
        MENU_TOGGLE_MONITOR,
        "Pause capture",
        true,
        None::<&str>,
    )?;
    let clear = MenuItem::with_id(app, MENU_CLEAR, "Clear history…", true, None::<&str>)?;
    let quit = MenuItem::with_id(app, MENU_QUIT, "Quit ClipForge", true, Some("CmdOrCtrl+Q"))?;
    let separator = PredefinedMenuItem::separator(app)?;
    let menu = Menu::with_items(app, &[&show, &pause, &separator, &clear, &quit])?;

    TrayIconBuilder::with_id(TRAY_ID)
        .icon(
            app.default_window_icon()
                .expect("a window icon is bundled")
                .clone(),
        )
        .tooltip("ClipForge — clipboard history")
        .menu(&menu)
        .show_menu_on_left_click(true)
        .on_menu_event(|app, event| match event.id().as_ref() {
            MENU_SHOW => window::show_main(app),
            MENU_TOGGLE_MONITOR => toggle_monitoring(app),
            MENU_CLEAR => {
                if let Some(state) = app.try_state::<Arc<AppState>>() {
                    match state.with_db(|db| db.clear_history(false)) {
                        Ok(removed) => tracing::info!(removed, "cleared history from the tray"),
                        Err(error) => tracing::error!(%error, "could not clear history"),
                    }
                }
                window::show_main(app);
            }
            MENU_QUIT => app.exit(0),
            other => tracing::debug!(id = other, "unhandled tray menu item"),
        })
        .on_tray_icon_event(|tray, event| {
            // Left click opens the menu (handled by the OS); a double click
            // reveals the window, which is the common expectation on Windows.
            if let tauri::tray::TrayIconEvent::DoubleClick { .. } = event {
                window::show_main(tray.app_handle());
            }
        })
        .build(app)?;

    Ok(TrayHandles { pause })
}

/// Reads the persisted monitoring state and relabels the pause item.
pub fn sync(app: &AppHandle) {
    let Some(handles) = app.try_state::<TrayHandles>() else {
        return;
    };
    let paused = app
        .try_state::<Arc<AppState>>()
        .and_then(|state| state.with_db(|db| db.load_settings()).ok())
        .map(|settings| !settings.monitoring_enabled)
        .unwrap_or(false);
    let label = if paused {
        "Resume capture"
    } else {
        "Pause capture"
    };
    if let Err(error) = handles.pause.set_text(label) {
        tracing::warn!(%error, "could not update the tray menu item");
    }
}

/// Flips monitoring, persists it and notifies the monitor thread.
fn toggle_monitoring(app: &AppHandle) {
    let Some(state) = app.try_state::<Arc<AppState>>() else {
        return;
    };
    let result = state.with_db(|db| {
        let mut settings = db.load_settings()?;
        settings.monitoring_enabled = !settings.monitoring_enabled;
        db.save_settings(&settings)?;
        Ok(settings.monitoring_enabled)
    });
    match result {
        Ok(enabled) => {
            if let Some(monitor) = app.try_state::<MonitorHandle>() {
                monitor.reload_settings();
            }
            sync(app);
            tracing::info!(enabled, "clipboard monitoring toggled from the tray");
        }
        Err(error) => tracing::error!(%error, "could not toggle monitoring"),
    }
}

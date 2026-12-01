//! Global keyboard shortcut.
//!
//! Shortcut registration is best-effort by design: the OS may refuse a
//! combination because another application owns it. Failures are returned to the
//! caller so the settings UI can explain the problem instead of leaving the user
//! with a shortcut that silently does nothing.

use clipforge_core::settings::Shortcut as ParsedShortcut;
use tauri::{AppHandle, Manager};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, Shortcut, ShortcutState};

use crate::window;

/// Removes every shortcut registered by ClipForge.
pub fn unregister_all(app: &AppHandle) {
    if let Err(error) = app.global_shortcut().unregister_all() {
        tracing::warn!(%error, "could not clear global shortcuts");
    }
}

/// Registers the accelerator, replacing any previous one.
///
/// The accelerator must already be validated by `Settings::validate`; the parser
/// is run again here because the plugin has its own accepted grammar.
pub fn apply(app: &AppHandle, accelerator: &str) -> Result<(), String> {
    unregister_all(app);

    // The plugin has its own grammar; prefer the core parser's explanation when
    // both reject the accelerator so the UI shows one consistent message.
    let shortcut: Shortcut = accelerator.parse::<Shortcut>().map_err(|plugin_error| {
        let detail = validate(accelerator)
            .err()
            .map(|core_error| core_error.replace(&format!("shortcut \"{accelerator}\" "), ""))
            .unwrap_or_else(|| plugin_error.to_string());
        format!("\"{accelerator}\" is not a valid shortcut: {detail}")
    })?;

    app.global_shortcut()
        .on_shortcut(shortcut, |app, _shortcut, event| {
            if event.state() == ShortcutState::Pressed {
                window::toggle_main(app);
            }
        })
        .map_err(|error| format!("the system refused the shortcut \"{accelerator}\": {error}"))
}

/// Parses the accelerator with the core parser so the UI and the shell agree on
/// what is valid. Exposed for tests.
pub fn validate(accelerator: &str) -> Result<ParsedShortcut, String> {
    accelerator
        .parse::<ParsedShortcut>()
        .map_err(|error| error.to_string())
}

/// Re-applies the shortcut stored in settings, returning a warning instead of an
/// error because settings are already persisted by the time this runs.
pub fn apply_from_settings(app: &AppHandle) -> Option<String> {
    let state = app.try_state::<std::sync::Arc<crate::state::AppState>>()?;
    let settings = state.with_db(|db| db.load_settings()).ok()?;
    match apply(app, &settings.global_shortcut) {
        Ok(()) => {
            tracing::info!(shortcut = %settings.global_shortcut, "global shortcut registered");
            None
        }
        Err(message) => {
            tracing::warn!(%message, "global shortcut registration failed");
            Some(message)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_the_default_and_rejects_garbage() {
        assert!(validate("CmdOrCtrl+Shift+V").is_ok());
        assert!(validate("Super+Space").is_ok());
        assert!(validate("Ctrl+F12").is_ok());
        assert!(validate("").is_err());
        assert!(validate("no-modifier").is_err());
        assert!(validate("Ctrl+NotAKey").is_err());
    }

    #[test]
    fn the_plugin_and_the_core_agree_on_supported_forms() {
        for accelerator in ["CmdOrCtrl+Shift+V", "Super+Space", "Ctrl+Alt+K", "Ctrl+F5"] {
            assert!(validate(accelerator).is_ok(), "core rejected {accelerator}");
            assert!(
                accelerator.parse::<Shortcut>().is_ok(),
                "plugin rejected {accelerator}"
            );
        }
    }
}

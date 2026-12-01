use std::fmt;

use serde::{Deserialize, Serialize};

use crate::error::{CoreError, Result};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Theme {
    System,
    Light,
    Dark,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SensitivePolicy {
    /// Store the entry but mark it (masked in the UI).
    Flag,
    /// Never store payloads that look like credentials.
    Ignore,
}

/// User-facing application settings.
///
/// Every value is validated on write; invalid values are rejected instead of
/// being silently clamped so the UI can explain the problem.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub monitoring_enabled: bool,
    pub history_limit: u32,
    pub retention_days: Option<u32>,
    pub store_images: bool,
    /// Capture rich HTML (with its plain-text alternative) instead of plain text.
    pub capture_html: bool,
    /// Phase 4: registered with the OS login items. Stored but not yet applied.
    pub start_at_login: bool,
    /// Phase 4: closing the window hides it instead of exiting. Stored but not
    /// yet applied.
    pub minimize_to_tray: bool,
    pub theme: Theme,
    pub sensitive_policy: SensitivePolicy,
    pub poll_interval_ms: u64,
    pub max_image_bytes: u64,
    /// Largest text-like payload (text, HTML, file lists) that is stored.
    pub max_text_bytes: u64,
    pub global_shortcut: String,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            monitoring_enabled: true,
            history_limit: 500,
            retention_days: None,
            store_images: true,
            capture_html: true,
            start_at_login: false,
            minimize_to_tray: true,
            theme: Theme::System,
            sensitive_policy: SensitivePolicy::Flag,
            poll_interval_ms: 500,
            max_image_bytes: 8 * 1024 * 1024,
            max_text_bytes: 1024 * 1024,
            global_shortcut: "CmdOrCtrl+Shift+V".into(),
        }
    }
}

pub const HISTORY_LIMIT_MIN: u32 = 10;
pub const HISTORY_LIMIT_MAX: u32 = 1_000_000;
pub const RETENTION_DAYS_MIN: u32 = 1;
pub const RETENTION_DAYS_MAX: u32 = 3_650;
pub const POLL_INTERVAL_MIN_MS: u64 = 100;
pub const POLL_INTERVAL_MAX_MS: u64 = 10_000;
pub const MAX_IMAGE_BYTES_MIN: u64 = 64 * 1024;
pub const MAX_IMAGE_BYTES_MAX: u64 = 256 * 1024 * 1024;
pub const MAX_TEXT_BYTES_MIN: u64 = 1024;
pub const MAX_TEXT_BYTES_MAX: u64 = 64 * 1024 * 1024;

impl Settings {
    /// Rejects values that would break the capture pipeline or the UI.
    pub fn validate(&self) -> Result<()> {
        if !(HISTORY_LIMIT_MIN..=HISTORY_LIMIT_MAX).contains(&self.history_limit) {
            return Err(invalid(
                "historyLimit",
                format!("must be between {HISTORY_LIMIT_MIN} and {HISTORY_LIMIT_MAX}"),
            ));
        }
        if let Some(days) = self.retention_days {
            if !(RETENTION_DAYS_MIN..=RETENTION_DAYS_MAX).contains(&days) {
                return Err(invalid(
                    "retentionDays",
                    format!(
                        "must be between {RETENTION_DAYS_MIN} and {RETENTION_DAYS_MAX} or null"
                    ),
                ));
            }
        }
        if !(POLL_INTERVAL_MIN_MS..=POLL_INTERVAL_MAX_MS).contains(&self.poll_interval_ms) {
            return Err(invalid(
                "pollIntervalMs",
                format!("must be between {POLL_INTERVAL_MIN_MS} and {POLL_INTERVAL_MAX_MS}"),
            ));
        }
        if !(MAX_IMAGE_BYTES_MIN..=MAX_IMAGE_BYTES_MAX).contains(&self.max_image_bytes) {
            return Err(invalid(
                "maxImageBytes",
                format!("must be between {MAX_IMAGE_BYTES_MIN} and {MAX_IMAGE_BYTES_MAX}"),
            ));
        }
        if !(MAX_TEXT_BYTES_MIN..=MAX_TEXT_BYTES_MAX).contains(&self.max_text_bytes) {
            return Err(invalid(
                "maxTextBytes",
                format!("must be between {MAX_TEXT_BYTES_MIN} and {MAX_TEXT_BYTES_MAX}"),
            ));
        }
        if self.global_shortcut.len() > 64 {
            return Err(invalid("globalShortcut", "must be at most 64 characters"));
        }
        self.parsed_shortcut()?;
        Ok(())
    }

    /// Milliseconds after which a new entry expires, if retention is enabled.
    pub fn retention_millis(&self) -> Option<i64> {
        self.retention_days
            .map(|days| i64::from(days) * 24 * 60 * 60 * 1000)
    }

    /// Parses `self.global_shortcut`, reporting a typed error for bad input.
    pub fn parsed_shortcut(&self) -> Result<Shortcut> {
        self.global_shortcut.parse()
    }
}

/// A parsed global shortcut.
///
/// Kept platform-independent so the string format can be validated (and
/// explained to the user) without linking the OS shortcut APIs. The shell
/// converts this into its own accelerator type.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Shortcut {
    pub modifiers: Vec<ShortcutModifier>,
    pub key: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShortcutModifier {
    Control,
    Shift,
    Alt,
    /// Command on macOS, Windows key on Windows, Super on Linux.
    Meta,
}

impl ShortcutModifier {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Control => "Ctrl",
            Self::Shift => "Shift",
            Self::Alt => "Alt",
            Self::Meta => "Super",
        }
    }
}

pub const SHORTCUT_MIN_MODIFIERS: usize = 1;

impl std::str::FromStr for Shortcut {
    type Err = CoreError;

    /// Parses `Ctrl+Shift+V`, `CmdOrCtrl+Shift+V`, `Super+Space`, ...
    ///
    /// Aliases are accepted because users copy the format from other
    /// applications: `Cmd`/`Command`/`Meta`/`Super`/`Win` all mean Meta, and
    /// `CmdOrCtrl` is the cross-platform spelling handled by the shell.
    fn from_str(value: &str) -> Result<Self> {
        let trimmed = value.trim();
        if trimmed.is_empty() {
            return Err(invalid_shortcut("must not be empty"));
        }
        let mut parts: Vec<&str> = trimmed.split('+').map(str::trim).collect();
        if parts.iter().any(|part| part.is_empty()) {
            return Err(invalid_shortcut(
                "has an empty segment (check the '+' signs)",
            ));
        }
        let key = parts
            .pop()
            .ok_or_else(|| invalid_shortcut("is missing a key"))?;
        if key.is_empty() {
            return Err(invalid_shortcut("is missing a key"));
        }

        let mut modifiers = Vec::new();
        for part in parts {
            let modifier = match part.to_ascii_lowercase().as_str() {
                "ctrl" | "control" => ShortcutModifier::Control,
                "shift" => ShortcutModifier::Shift,
                "alt" | "option" | "opt" => ShortcutModifier::Alt,
                "meta" | "super" | "cmd" | "command" | "win" | "cmdorctrl" => {
                    ShortcutModifier::Meta
                }
                other => {
                    return Err(invalid_shortcut(format!(
                        "has an unknown modifier \"{other}\""
                    )))
                }
            };
            if !modifiers.contains(&modifier) {
                modifiers.push(modifier);
            }
        }

        if modifiers.len() < SHORTCUT_MIN_MODIFIERS {
            return Err(invalid_shortcut(
                "must include at least one modifier (Ctrl, Shift, Alt or Super)",
            ));
        }
        validate_key(key)?;
        // Normalise so equivalent spellings compare equal.
        let mut canonical = key.chars();
        let key = match canonical.next() {
            Some(first) => format!("{}{}", first.to_ascii_uppercase(), canonical.as_str()),
            None => return Err(invalid_shortcut("is missing a key")),
        };
        Ok(Self { modifiers, key })
    }
}

/// Accepted key names, mirroring the accelerators the shell's global-shortcut
/// plugin can parse so validation and registration never disagree.
const NAMED_KEYS: [&str; 25] = [
    "space",
    "tab",
    "enter",
    "escape",
    "esc",
    "backspace",
    "delete",
    "insert",
    "home",
    "end",
    "pageup",
    "pagedown",
    "left",
    "right",
    "up",
    "down",
    "arrowleft",
    "arrowright",
    "arrowup",
    "arrowdown",
    "printscreen",
    "scrolllock",
    "capslock",
    "numlock",
    "pause",
];

fn validate_key(key: &str) -> Result<()> {
    let single = key.chars().count() == 1
        && key
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "`-=[]\\;',./".contains(c));
    let lower = key.to_ascii_lowercase();
    if single || NAMED_KEYS.contains(&lower.as_str()) || is_function_key(&lower) {
        Ok(())
    } else {
        Err(invalid_shortcut(format!(
            "has an unsupported key \"{key}\""
        )))
    }
}

/// The shell's shortcut plugin supports F1–F12.
fn is_function_key(lower: &str) -> bool {
    let Some(number) = lower.strip_prefix('f') else {
        return false;
    };
    matches!(number.parse::<u8>(), Ok(1..=12))
}

fn invalid_shortcut(reason: impl std::fmt::Display) -> CoreError {
    CoreError::InvalidSetting {
        key: "globalShortcut",
        reason: format!("shortcut {reason}"),
    }
}

fn invalid(key: &'static str, reason: impl fmt::Display) -> CoreError {
    CoreError::InvalidSetting {
        key,
        reason: reason.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_are_valid() {
        Settings::default().validate().unwrap();
    }

    #[test]
    fn rejects_out_of_range_history_limit() {
        let settings = Settings {
            history_limit: 5,
            ..Default::default()
        };
        assert!(matches!(
            settings.validate(),
            Err(CoreError::InvalidSetting {
                key: "historyLimit",
                ..
            })
        ));
    }

    #[test]
    fn rejects_aggressive_polling() {
        let settings = Settings {
            poll_interval_ms: 10,
            ..Default::default()
        };
        assert!(settings.validate().is_err());
    }

    #[test]
    fn retention_millis_matches_days() {
        let settings = Settings {
            retention_days: Some(2),
            ..Default::default()
        };
        assert_eq!(settings.retention_millis(), Some(2 * 86_400_000));
    }

    #[test]
    fn settings_roundtrip_through_json() {
        let settings = Settings {
            history_limit: 1234,
            theme: Theme::Dark,
            retention_days: Some(7),
            ..Default::default()
        };
        let json = serde_json::to_string(&settings).unwrap();
        let decoded: Settings = serde_json::from_str(&json).unwrap();
        assert_eq!(settings, decoded);
    }
}

#[cfg(test)]
mod shortcut_tests {
    use super::*;

    fn parse(value: &str) -> Shortcut {
        value.parse().unwrap()
    }

    #[test]
    fn parses_the_default_shortcut() {
        let shortcut = parse("CmdOrCtrl+Shift+V");
        assert_eq!(
            shortcut.modifiers,
            vec![ShortcutModifier::Meta, ShortcutModifier::Shift]
        );
        assert_eq!(shortcut.key, "V");
    }

    #[test]
    fn accepts_modifier_aliases() {
        for value in [
            "Cmd+V",
            "Command+V",
            "Meta+V",
            "Super+V",
            "Win+V",
            "CmdOrCtrl+V",
        ] {
            assert_eq!(
                parse(value).modifiers,
                vec![ShortcutModifier::Meta],
                "{value}"
            );
        }
        assert_eq!(parse("Alt+V").modifiers, vec![ShortcutModifier::Alt]);
        assert_eq!(parse("Option+V").modifiers, vec![ShortcutModifier::Alt]);
        assert_eq!(
            parse("Control+V").modifiers,
            vec![ShortcutModifier::Control]
        );
    }

    #[test]
    fn accepts_named_and_function_keys() {
        assert_eq!(parse("Ctrl+Space").key, "Space");
        assert_eq!(parse("Ctrl+F12").key, "F12");
        assert_eq!(parse("Ctrl+PageUp").key, "PageUp");
        assert!("Ctrl+Shift+ArrowLeft".parse::<Shortcut>().is_ok());
        assert!("Ctrl+F13".parse::<Shortcut>().is_err());
        assert_eq!(parse("Ctrl+Left").key, "Left");
    }

    #[test]
    fn normalises_key_case() {
        assert_eq!(parse("ctrl+shift+v").key, "V");
        assert_eq!(
            parse("Ctrl+shift+v").modifiers,
            vec![ShortcutModifier::Control, ShortcutModifier::Shift]
        );
    }

    #[test]
    fn rejects_invalid_input_without_panicking() {
        for value in [
            "",
            "   ",
            "V",
            "Ctrl+",
            "Ctrl++V",
            "Whatever+V",
            "Ctrl+NonsenseKey",
        ] {
            assert!(
                value.parse::<Shortcut>().is_err(),
                "{value} should be rejected"
            );
        }
    }

    #[test]
    fn settings_validation_uses_the_parser() {
        let settings = Settings {
            global_shortcut: "Ctrl+Shift+K".into(),
            ..Default::default()
        };
        settings.validate().unwrap();

        let bad = Settings {
            global_shortcut: "no-modifier".into(),
            ..Default::default()
        };
        assert!(matches!(
            bad.validate(),
            Err(CoreError::InvalidSetting {
                key: "globalShortcut",
                ..
            })
        ));
    }
}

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
        if self.global_shortcut.trim().is_empty() || self.global_shortcut.len() > 64 {
            return Err(invalid(
                "globalShortcut",
                "must be a non-empty shortcut of at most 64 characters",
            ));
        }
        Ok(())
    }

    /// Milliseconds after which a new entry expires, if retention is enabled.
    pub fn retention_millis(&self) -> Option<i64> {
        self.retention_days
            .map(|days| i64::from(days) * 24 * 60 * 60 * 1000)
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

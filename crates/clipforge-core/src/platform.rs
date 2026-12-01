use serde::{Deserialize, Serialize};

use crate::model::SourceApplication;

/// How an exclusion pattern must be matched against the source application.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AppMatchKind {
    /// macOS bundle identifier, e.g. `com.1password.1password`.
    BundleId,
    /// Windows executable name, e.g. `KeePass.exe`.
    ExeName,
    /// Linux WM_CLASS, e.g. `keepassxc`.
    WmClass,
}

impl AppMatchKind {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::BundleId => "bundle_id",
            Self::ExeName => "exe_name",
            Self::WmClass => "wm_class",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "bundle_id" => Some(Self::BundleId),
            "exe_name" => Some(Self::ExeName),
            "wm_class" => Some(Self::WmClass),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExcludedApp {
    pub id: i64,
    pub match_kind: AppMatchKind,
    pub pattern: String,
}

/// Decides whether clipboard changes coming from an application must be
/// ignored. Patterns support a trailing/leading `*` wildcard and match
/// case-insensitively.
#[derive(Debug, Clone, Default)]
pub struct ExclusionMatcher {
    rules: Vec<ExcludedApp>,
}

impl ExclusionMatcher {
    pub fn new(rules: Vec<ExcludedApp>) -> Self {
        Self { rules }
    }

    pub fn is_empty(&self) -> bool {
        self.rules.is_empty()
    }

    pub fn is_excluded(&self, source: &SourceApplication) -> bool {
        self.rules.iter().any(|rule| {
            let candidate = match rule.match_kind {
                AppMatchKind::BundleId => source.id.as_deref(),
                AppMatchKind::ExeName | AppMatchKind::WmClass => source.id.as_deref(),
            };
            candidate.is_some_and(|value| glob_match(&rule.pattern, value))
                || source
                    .name
                    .as_deref()
                    .is_some_and(|name| glob_match(&rule.pattern, name))
        })
    }
}

/// Case-insensitive glob supporting `*` anywhere in the pattern.
fn glob_match(pattern: &str, value: &str) -> bool {
    let pattern = pattern.trim().to_ascii_lowercase();
    let value = value.trim().to_ascii_lowercase();
    if pattern.is_empty() {
        return false;
    }
    if !pattern.contains('*') {
        return pattern == value;
    }
    let parts: Vec<&str> = pattern.split('*').filter(|p| !p.is_empty()).collect();
    if parts.is_empty() {
        return true;
    }
    let mut cursor = 0;
    for (index, part) in parts.iter().enumerate() {
        let Some(found) = value[cursor..].find(part) else {
            return false;
        };
        if index == 0 && !pattern.starts_with('*') && found != 0 {
            return false;
        }
        cursor += found + part.len();
    }
    pattern.ends_with('*') || cursor == value.len()
}

/// Platform-specific information the capture pipeline needs.
///
/// Implementations live in the Tauri shell (one per operating system) so the
/// core crate stays free of OS APIs and remains unit-testable everywhere.
pub trait PlatformInfo: Send + Sync {
    /// Foreground application at the moment the clipboard changed.
    fn foreground_application(&self) -> Option<SourceApplication>;
}

/// No-op implementation used on unsupported platforms and in tests.
pub struct UnknownPlatform;

impl PlatformInfo for UnknownPlatform {
    fn foreground_application(&self) -> Option<SourceApplication> {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rule(kind: AppMatchKind, pattern: &str) -> ExcludedApp {
        ExcludedApp {
            id: 1,
            match_kind: kind,
            pattern: pattern.into(),
        }
    }

    fn source(name: &str, id: &str) -> SourceApplication {
        SourceApplication {
            name: Some(name.into()),
            id: Some(id.into()),
        }
    }

    #[test]
    fn matches_exact_patterns_case_insensitively() {
        let matcher = ExclusionMatcher::new(vec![rule(AppMatchKind::ExeName, "KeePass.exe")]);
        assert!(matcher.is_excluded(&source("KeePass", "keepass.exe")));
        assert!(!matcher.is_excluded(&source("Firefox", "firefox.exe")));
    }

    #[test]
    fn supports_wildcards() {
        let matcher = ExclusionMatcher::new(vec![rule(AppMatchKind::BundleId, "com.1password.*")]);
        assert!(matcher.is_excluded(&source("1Password", "com.1password.safari")));
        assert!(!matcher.is_excluded(&source("Safari", "com.apple.Safari")));
    }

    #[test]
    fn matches_application_name_too() {
        let matcher = ExclusionMatcher::new(vec![rule(AppMatchKind::WmClass, "keepassxc")]);
        assert!(matcher.is_excluded(&SourceApplication {
            name: Some("KeePassXC".into()),
            id: None,
        }));
    }

    #[test]
    fn empty_matcher_allows_everything() {
        assert!(!ExclusionMatcher::default().is_excluded(&source("A", "a")));
    }
}

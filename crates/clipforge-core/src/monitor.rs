use std::collections::VecDeque;

use crate::capture::{CaptureResult, CaptureService};
use crate::hash::content_hash;
use crate::model::{ClipboardPayload, SourceApplication};
use crate::platform::{ExclusionMatcher, PlatformInfo};
use crate::privacy::SkipReason;
use crate::settings::Settings;
use crate::storage::Database;

/// Number of self-writes remembered for suppression. A clipboard write can be
/// read back more than once on some platforms (for example while a poll and a
/// write race), so a small queue is used instead of a single slot.
const SUPPRESSION_CAPACITY: usize = 8;

/// What the monitor did with an observation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MonitorEvent {
    /// Persisted as a new entry.
    Captured { entry_id: i64 },
    /// Persisted by promoting the existing entry with the same content.
    Promoted { entry_id: i64 },
    /// Filtered out by the privacy/capture policy.
    Skipped(SkipReason),
    /// Clipboard has not changed since the previous observation.
    Unchanged,
    /// The payload was written by ClipForge itself (copy-back).
    SelfWrite,
    /// Monitoring is paused; the observation was recorded but not stored.
    Paused,
}

impl MonitorEvent {
    /// Whether the frontend should refresh its list.
    pub const fn is_capture(self) -> bool {
        matches!(self, Self::Captured { .. } | Self::Promoted { .. })
    }
}

/// Platform-independent clipboard monitor.
///
/// It owns the decisions that must be identical on every OS:
/// change detection, duplicate suppression, self-write suppression, the
/// pause/resume semantics and the hand-off to `CaptureService`. The OS layer
/// only has to supply the current payload and the foreground application.
///
/// Call [`ClipboardMonitor::observe`] from a single thread only; it keeps
/// ordering state that must not be shared.
pub struct ClipboardMonitor {
    settings: Settings,
    exclusions: ExclusionMatcher,
    last_observed: Option<[u8; 32]>,
    suppressed: VecDeque<[u8; 32]>,
}

impl ClipboardMonitor {
    pub fn new(settings: Settings, exclusions: ExclusionMatcher) -> Self {
        Self {
            settings,
            exclusions,
            last_observed: None,
            suppressed: VecDeque::with_capacity(SUPPRESSION_CAPACITY),
        }
    }

    pub fn settings(&self) -> &Settings {
        &self.settings
    }

    pub fn is_paused(&self) -> bool {
        !self.settings.monitoring_enabled
    }

    /// Applies new settings (and exclusion rules) without losing the observed
    /// clipboard state, so toggling a preference does not re-capture content.
    pub fn apply_settings(&mut self, settings: Settings, exclusions: ExclusionMatcher) {
        self.settings = settings;
        self.exclusions = exclusions;
    }

    /// Records the current clipboard content without storing it.
    ///
    /// Used when monitoring is resumed: content that was copied while paused is
    /// deliberately not captured, which is what users expect from "pause".
    pub fn prime(&mut self, payload: &ClipboardPayload) {
        self.last_observed = if payload.is_empty() {
            None
        } else {
            Some(content_hash(payload))
        };
    }

    /// Remembers content written by ClipForge so the echo is not captured.
    /// Returns the hash so a failed write can call [`Self::cancel_self_write`].
    pub fn note_self_write(&mut self, payload: &ClipboardPayload) -> [u8; 32] {
        let hash = content_hash(payload);
        if self.suppressed.len() == SUPPRESSION_CAPACITY {
            self.suppressed.pop_front();
        }
        self.suppressed.push_back(hash);
        // The write replaces the clipboard; make sure the next observation is
        // evaluated through the suppression path rather than as "unchanged".
        self.last_observed = None;
        hash
    }

    /// Forgets a self-write whose clipboard write failed.
    pub fn cancel_self_write(&mut self, hash: &[u8; 32]) {
        if let Some(index) = self
            .suppressed
            .iter()
            .position(|candidate| candidate == hash)
        {
            self.suppressed.remove(index);
        }
    }

    /// Classifies and, when appropriate, stores a clipboard observation.
    pub fn observe(
        &mut self,
        db: &mut Database,
        payload: ClipboardPayload,
        source: SourceApplication,
        now: i64,
    ) -> crate::Result<MonitorEvent> {
        if payload.is_empty() {
            self.last_observed = None;
            return Ok(MonitorEvent::Unchanged);
        }

        let hash = content_hash(&payload);
        if self.is_paused() {
            // Track what is on the clipboard so resuming does not capture it,
            // but never write to the database.
            self.last_observed = Some(hash);
            return Ok(MonitorEvent::Paused);
        }
        if self.last_observed == Some(hash) {
            return Ok(MonitorEvent::Unchanged);
        }
        self.last_observed = Some(hash);
        if let Some(index) = self
            .suppressed
            .iter()
            .position(|candidate| *candidate == hash)
        {
            self.suppressed.remove(index);
            return Ok(MonitorEvent::SelfWrite);
        }

        let service = CaptureService::new(&self.settings, self.exclusions.clone());
        match service.handle_hashed(db, payload, source, now, hash)? {
            CaptureResult::Stored(outcome) if outcome.promoted => Ok(MonitorEvent::Promoted {
                entry_id: outcome.entry_id,
            }),
            CaptureResult::Stored(outcome) => Ok(MonitorEvent::Captured {
                entry_id: outcome.entry_id,
            }),
            CaptureResult::Skipped(reason) => Ok(MonitorEvent::Skipped(reason)),
        }
    }

    /// Convenience wrapper that resolves the foreground application itself.
    pub fn observe_with_platform<P: PlatformInfo>(
        &mut self,
        db: &mut Database,
        payload: ClipboardPayload,
        platform: &P,
        now: i64,
    ) -> crate::Result<MonitorEvent> {
        let source = platform.foreground_application().unwrap_or_default();
        self.observe(db, payload, source, now)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Category;
    use crate::platform::AppMatchKind;
    use crate::storage::entries::EntryQuery;

    fn text(value: &str) -> ClipboardPayload {
        ClipboardPayload::Text { text: value.into() }
    }

    fn monitor() -> ClipboardMonitor {
        ClipboardMonitor::new(Settings::default(), ExclusionMatcher::default())
    }

    fn count(db: &Database) -> u64 {
        db.count_entries().unwrap()
    }

    #[test]
    fn captures_new_content_once() {
        let mut db = Database::open_in_memory().unwrap();
        let mut monitor = monitor();

        let first = monitor
            .observe(&mut db, text("hello"), SourceApplication::default(), 1_000)
            .unwrap();
        assert!(matches!(first, MonitorEvent::Captured { .. }));
        assert_eq!(count(&db), 1);

        // The clipboard still holds the same content on the next poll.
        let second = monitor
            .observe(&mut db, text("hello"), SourceApplication::default(), 2_000)
            .unwrap();
        assert_eq!(second, MonitorEvent::Unchanged);
        assert_eq!(count(&db), 1);
        let entry = db
            .list_entries(&EntryQuery::with_limit(10))
            .unwrap()
            .entries
            .remove(0);
        assert_eq!(entry.last_copied_at, 1_000);
    }

    #[test]
    fn repeated_content_after_other_content_is_promoted() {
        let mut db = Database::open_in_memory().unwrap();
        let mut monitor = monitor();
        monitor
            .observe(&mut db, text("a"), SourceApplication::default(), 1_000)
            .unwrap();
        monitor
            .observe(&mut db, text("b"), SourceApplication::default(), 2_000)
            .unwrap();
        let promoted = monitor
            .observe(&mut db, text("a"), SourceApplication::default(), 3_000)
            .unwrap();
        assert!(matches!(promoted, MonitorEvent::Promoted { .. }));
        assert_eq!(count(&db), 2);
    }

    #[test]
    fn self_writes_are_suppressed_exactly_once() {
        let mut db = Database::open_in_memory().unwrap();
        let mut monitor = monitor();
        let payload = text("copied back");
        let hash = monitor.note_self_write(&payload);

        let echo = monitor
            .observe(
                &mut db,
                payload.clone(),
                SourceApplication::default(),
                1_000,
            )
            .unwrap();
        assert_eq!(echo, MonitorEvent::SelfWrite);
        assert_eq!(count(&db), 0);

        // A later genuine copy of the same content must be captured.
        monitor
            .observe(&mut db, text("other"), SourceApplication::default(), 2_000)
            .unwrap();
        let genuine = monitor
            .observe(&mut db, payload, SourceApplication::default(), 3_000)
            .unwrap();
        assert!(matches!(genuine, MonitorEvent::Captured { .. }));
        assert_eq!(count(&db), 2);
        let _ = hash;
    }

    #[test]
    fn cancelled_self_write_is_captured_normally() {
        let mut db = Database::open_in_memory().unwrap();
        let mut monitor = monitor();
        let payload = text("write failed");
        let hash = monitor.note_self_write(&payload);
        monitor.cancel_self_write(&hash);
        let event = monitor
            .observe(&mut db, payload, SourceApplication::default(), 1_000)
            .unwrap();
        assert!(matches!(event, MonitorEvent::Captured { .. }));
    }

    #[test]
    fn suppression_queue_is_bounded() {
        let mut monitor = monitor();
        for index in 0..SUPPRESSION_CAPACITY + 5 {
            monitor.note_self_write(&text(&format!("write {index}")));
        }
        assert_eq!(monitor.suppressed.len(), SUPPRESSION_CAPACITY);
    }

    #[test]
    fn paused_monitor_never_writes_but_tracks_content() {
        let mut db = Database::open_in_memory().unwrap();
        let settings = Settings {
            monitoring_enabled: false,
            ..Default::default()
        };
        let mut monitor = ClipboardMonitor::new(settings, ExclusionMatcher::default());

        let event = monitor
            .observe(
                &mut db,
                text("while paused"),
                SourceApplication::default(),
                1_000,
            )
            .unwrap();
        assert_eq!(event, MonitorEvent::Paused);
        assert_eq!(count(&db), 0);

        // Resuming must not capture content that was copied while paused.
        let enabled = Settings {
            monitoring_enabled: true,
            ..Default::default()
        };
        monitor.apply_settings(enabled, ExclusionMatcher::default());
        assert_eq!(
            monitor
                .observe(
                    &mut db,
                    text("while paused"),
                    SourceApplication::default(),
                    2_000
                )
                .unwrap(),
            MonitorEvent::Unchanged
        );
        assert_eq!(count(&db), 0);

        // New content after resuming is captured.
        assert!(matches!(
            monitor
                .observe(
                    &mut db,
                    text("after resume"),
                    SourceApplication::default(),
                    3_000
                )
                .unwrap(),
            MonitorEvent::Captured { .. }
        ));
    }

    #[test]
    fn priming_skips_the_current_clipboard_content() {
        let mut db = Database::open_in_memory().unwrap();
        let mut monitor = monitor();
        monitor.prime(&text("already there"));
        assert_eq!(
            monitor
                .observe(
                    &mut db,
                    text("already there"),
                    SourceApplication::default(),
                    1_000
                )
                .unwrap(),
            MonitorEvent::Unchanged
        );
        assert_eq!(count(&db), 0);
    }

    #[test]
    fn empty_payload_clears_observed_state() {
        let mut db = Database::open_in_memory().unwrap();
        let mut monitor = monitor();
        monitor
            .observe(&mut db, text("a"), SourceApplication::default(), 1_000)
            .unwrap();
        monitor
            .observe(&mut db, text("   "), SourceApplication::default(), 2_000)
            .unwrap();
        // Re-copying "a" after the clipboard was cleared is a new capture.
        let event = monitor
            .observe(&mut db, text("a"), SourceApplication::default(), 3_000)
            .unwrap();
        assert!(matches!(event, MonitorEvent::Promoted { .. }));
    }

    #[test]
    fn excluded_applications_are_skipped() {
        let mut db = Database::open_in_memory().unwrap();
        let exclusions = ExclusionMatcher::new(vec![crate::platform::ExcludedApp {
            id: 1,
            match_kind: AppMatchKind::BundleId,
            pattern: "com.1password.1password".into(),
        }]);
        let mut monitor = ClipboardMonitor::new(Settings::default(), exclusions);

        let event = monitor
            .observe(
                &mut db,
                text("master password"),
                SourceApplication {
                    name: Some("1Password".into()),
                    id: Some("com.1password.1password".into()),
                },
                1_000,
            )
            .unwrap();
        assert_eq!(
            event,
            MonitorEvent::Skipped(SkipReason::ExcludedApplication)
        );
        assert_eq!(count(&db), 0);
    }

    #[test]
    fn settings_changes_take_effect_without_restarting() {
        let mut db = Database::open_in_memory().unwrap();
        let mut monitor = monitor();
        for index in 0..4 {
            monitor
                .observe(
                    &mut db,
                    text(&format!("entry {index}")),
                    SourceApplication::default(),
                    index as i64,
                )
                .unwrap();
        }
        assert_eq!(count(&db), 4);

        let limited = Settings {
            history_limit: 10,
            retention_days: Some(1),
            ..Default::default()
        };
        monitor.apply_settings(limited, ExclusionMatcher::default());
        monitor
            .observe(&mut db, text("new"), SourceApplication::default(), 10_000)
            .unwrap();
        let entry = db
            .list_entries(&EntryQuery::with_limit(1))
            .unwrap()
            .entries
            .remove(0);
        assert_eq!(entry.category, Category::Text);
        assert_eq!(entry.expires_at, Some(10_000 + 86_400_000));
    }

    #[test]
    fn oversize_text_is_skipped_before_storage() {
        let mut db = Database::open_in_memory().unwrap();
        let settings = Settings {
            max_text_bytes: 1024,
            ..Default::default()
        };
        let mut monitor = ClipboardMonitor::new(settings, ExclusionMatcher::default());
        let event = monitor
            .observe(
                &mut db,
                text(&"x".repeat(2048)),
                SourceApplication::default(),
                1_000,
            )
            .unwrap();
        assert_eq!(event, MonitorEvent::Skipped(SkipReason::TextTooLarge));
        assert_eq!(count(&db), 0);
    }
}

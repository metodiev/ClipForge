use crate::error::Result;
use crate::hash::content_hash;
use crate::model::{ClipboardPayload, InsertOutcome, NewEntry, SourceApplication};
use crate::platform::ExclusionMatcher;
use crate::privacy::{CaptureDecision, CapturePolicy, SkipReason};
use crate::settings::Settings;
use crate::storage::Database;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CaptureResult {
    Stored(InsertOutcome),
    Skipped(SkipReason),
}

/// End-to-end capture pipeline: privacy gate → hashing/classification →
/// persistence → capacity enforcement.
///
/// The Tauri shell only supplies the raw payload, the foreground application
/// and the current time, which keeps the interesting behaviour testable.
pub struct CaptureService {
    policy: CapturePolicy,
    retention_millis: Option<i64>,
    history_limit: u32,
}

impl CaptureService {
    pub fn new(settings: &Settings, exclusions: ExclusionMatcher) -> Self {
        Self {
            policy: CapturePolicy::new(settings, exclusions),
            retention_millis: settings.retention_millis(),
            history_limit: settings.history_limit,
        }
    }

    pub fn handle(
        &self,
        db: &mut Database,
        payload: ClipboardPayload,
        source: SourceApplication,
        now: i64,
    ) -> Result<CaptureResult> {
        let hash = content_hash(&payload);
        self.handle_hashed(db, payload, source, now, hash)
    }

    /// Same as [`Self::handle`] but reuses a hash the caller already computed.
    ///
    /// The monitor hashes every observation to detect clipboard changes, so
    /// accepting the hash here avoids hashing large images twice.
    pub fn handle_hashed(
        &self,
        db: &mut Database,
        payload: ClipboardPayload,
        source: SourceApplication,
        now: i64,
        content_hash: [u8; 32],
    ) -> Result<CaptureResult> {
        let (category, preview, is_sensitive) = match self.policy.evaluate(&payload, &source) {
            CaptureDecision::Skip(reason) => return Ok(CaptureResult::Skipped(reason)),
            CaptureDecision::Store {
                category,
                preview,
                sensitivity,
            } => (category, preview, sensitivity.is_some()),
        };

        let entry = NewEntry {
            content_hash,
            payload,
            category,
            preview,
            is_sensitive,
            source_app: source,
            now,
            expires_at: self.retention_millis.map(|millis| now + millis),
        };
        let outcome = db.insert_or_promote(&entry)?;
        db.trim_to_limit(self.history_limit)?;
        Ok(CaptureResult::Stored(outcome))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::SensitivePolicy;

    fn service(settings: &Settings) -> CaptureService {
        CaptureService::new(settings, ExclusionMatcher::default())
    }

    fn text(value: &str) -> ClipboardPayload {
        ClipboardPayload::Text { text: value.into() }
    }

    #[test]
    fn stores_then_promotes_duplicates() {
        let mut db = Database::open_in_memory().unwrap();
        let service = service(&Settings::default());

        let first = service
            .handle(&mut db, text("hello"), SourceApplication::default(), 1_000)
            .unwrap();
        let second = service
            .handle(&mut db, text("hello"), SourceApplication::default(), 2_000)
            .unwrap();

        assert!(matches!(
            first,
            CaptureResult::Stored(InsertOutcome {
                promoted: false,
                ..
            })
        ));
        assert!(matches!(
            second,
            CaptureResult::Stored(InsertOutcome { promoted: true, .. })
        ));
        assert_eq!(db.count_entries().unwrap(), 1);
        let page = db
            .list_entries(&crate::storage::entries::EntryQuery::with_limit(10))
            .unwrap();
        assert_eq!(page.entries[0].last_copied_at, 2_000);
    }

    #[test]
    fn ignores_sensitive_payload_when_configured() {
        let mut db = Database::open_in_memory().unwrap();
        let settings = Settings {
            sensitive_policy: SensitivePolicy::Ignore,
            ..Default::default()
        };
        let result = service(&settings)
            .handle(
                &mut db,
                text("password=hunter2"),
                SourceApplication::default(),
                1,
            )
            .unwrap();
        assert_eq!(result, CaptureResult::Skipped(SkipReason::SensitiveContent));
        assert_eq!(db.count_entries().unwrap(), 0);
    }

    #[test]
    fn enforces_history_capacity() {
        let mut db = Database::open_in_memory().unwrap();
        let settings = Settings {
            history_limit: 10,
            ..Default::default()
        };
        let service = service(&settings);
        for index in 0..15 {
            service
                .handle(
                    &mut db,
                    text(&format!("entry {index}")),
                    SourceApplication::default(),
                    index as i64 * 1_000,
                )
                .unwrap();
        }
        assert_eq!(db.count_entries().unwrap(), 10);
    }

    #[test]
    fn sets_retention_expiry() {
        let mut db = Database::open_in_memory().unwrap();
        let settings = Settings {
            retention_days: Some(1),
            ..Default::default()
        };
        service(&settings)
            .handle(&mut db, text("expiring"), SourceApplication::default(), 0)
            .unwrap();
        let page = db
            .list_entries(&crate::storage::entries::EntryQuery::with_limit(10))
            .unwrap();
        assert_eq!(page.entries[0].expires_at, Some(86_400_000));
    }
}

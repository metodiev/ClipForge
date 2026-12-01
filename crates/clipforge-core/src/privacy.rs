use crate::classify::classify;
use crate::model::{Category, ClipboardPayload, SourceApplication};
use crate::platform::ExclusionMatcher;
use crate::preview::build_preview;
use crate::sensitive::{self, SensitivityReason};
use crate::settings::{SensitivePolicy, Settings};

/// Why a clipboard change was not persisted.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SkipReason {
    Empty,
    ExcludedApplication,
    SensitiveContent,
    ImagesDisabled,
    ImageTooLarge,
    TextTooLarge,
}

/// What the capture pipeline should do with a clipboard change.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CaptureDecision {
    Store {
        category: Category,
        preview: String,
        sensitivity: Option<SensitivityReason>,
    },
    Skip(SkipReason),
}

/// Privacy gate evaluated before anything touches the database.
pub struct CapturePolicy {
    exclusions: ExclusionMatcher,
    sensitive_policy: SensitivePolicy,
    store_images: bool,
    max_image_bytes: u64,
    max_text_bytes: u64,
}

impl CapturePolicy {
    pub fn new(settings: &Settings, exclusions: ExclusionMatcher) -> Self {
        Self {
            exclusions,
            sensitive_policy: settings.sensitive_policy,
            store_images: settings.store_images,
            max_image_bytes: settings.max_image_bytes,
            max_text_bytes: settings.max_text_bytes,
        }
    }

    pub fn evaluate(
        &self,
        payload: &ClipboardPayload,
        source: &SourceApplication,
    ) -> CaptureDecision {
        if payload.is_empty() {
            return CaptureDecision::Skip(SkipReason::Empty);
        }
        if self.exclusions.is_excluded(source) {
            return CaptureDecision::Skip(SkipReason::ExcludedApplication);
        }
        if let ClipboardPayload::Image { bytes, .. } = payload {
            if !self.store_images {
                return CaptureDecision::Skip(SkipReason::ImagesDisabled);
            }
            if bytes.len() as u64 > self.max_image_bytes {
                return CaptureDecision::Skip(SkipReason::ImageTooLarge);
            }
        } else if payload.size_bytes() > self.max_text_bytes {
            return CaptureDecision::Skip(SkipReason::TextTooLarge);
        }

        let sensitivity = sensitive::detect(payload);
        if sensitivity.is_some() && self.sensitive_policy == SensitivePolicy::Ignore {
            return CaptureDecision::Skip(SkipReason::SensitiveContent);
        }

        CaptureDecision::Store {
            category: classify(payload),
            preview: build_preview(payload),
            sensitivity,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::platform::{AppMatchKind, ExcludedApp};
    use crate::settings::SensitivePolicy;

    fn settings() -> Settings {
        Settings::default()
    }

    fn text(value: &str) -> ClipboardPayload {
        ClipboardPayload::Text { text: value.into() }
    }

    #[test]
    fn stores_regular_text() {
        let decision = CapturePolicy::new(&settings(), Default::default())
            .evaluate(&text("hello world"), &SourceApplication::default());
        assert_eq!(
            decision,
            CaptureDecision::Store {
                category: Category::Text,
                preview: "hello world".into(),
                sensitivity: None,
            }
        );
    }

    #[test]
    fn skips_empty_payloads() {
        let decision = CapturePolicy::new(&settings(), Default::default())
            .evaluate(&text("   \n\t"), &SourceApplication::default());
        assert_eq!(decision, CaptureDecision::Skip(SkipReason::Empty));
    }

    #[test]
    fn skips_excluded_applications() {
        let matcher = ExclusionMatcher::new(vec![ExcludedApp {
            id: 1,
            match_kind: AppMatchKind::BundleId,
            pattern: "com.1password.1password".into(),
        }]);
        let source = SourceApplication {
            name: Some("1Password".into()),
            id: Some("com.1password.1password".into()),
        };
        let decision = CapturePolicy::new(&settings(), matcher).evaluate(&text("secret"), &source);
        assert_eq!(
            decision,
            CaptureDecision::Skip(SkipReason::ExcludedApplication)
        );
    }

    #[test]
    fn flags_sensitive_content_by_default() {
        let decision = CapturePolicy::new(&settings(), Default::default())
            .evaluate(&text("password=hunter2"), &SourceApplication::default());
        assert!(matches!(
            decision,
            CaptureDecision::Store {
                sensitivity: Some(SensitivityReason::CredentialAssignment),
                ..
            }
        ));
    }

    #[test]
    fn ignore_policy_drops_sensitive_content() {
        let settings = Settings {
            sensitive_policy: SensitivePolicy::Ignore,
            ..settings()
        };
        let decision = CapturePolicy::new(&settings, Default::default())
            .evaluate(&text("password=hunter2"), &SourceApplication::default());
        assert_eq!(
            decision,
            CaptureDecision::Skip(SkipReason::SensitiveContent)
        );
    }

    #[test]
    fn enforces_image_settings() {
        let disabled = Settings {
            store_images: false,
            ..settings()
        };
        let image = ClipboardPayload::Image {
            mime: "image/png".into(),
            bytes: vec![1, 2, 3],
        };
        assert_eq!(
            CapturePolicy::new(&disabled, Default::default())
                .evaluate(&image, &SourceApplication::default()),
            CaptureDecision::Skip(SkipReason::ImagesDisabled)
        );

        let small_limit = Settings {
            max_image_bytes: 64 * 1024,
            ..settings()
        };
        let big = ClipboardPayload::Image {
            mime: "image/png".into(),
            bytes: vec![0; 64 * 1024 + 1],
        };
        assert_eq!(
            CapturePolicy::new(&small_limit, Default::default())
                .evaluate(&big, &SourceApplication::default()),
            CaptureDecision::Skip(SkipReason::ImageTooLarge)
        );
    }
}

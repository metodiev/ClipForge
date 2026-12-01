//! Platform-independent core of ClipForge.
//!
//! Everything in this crate is OS-agnostic and unit-testable without a GUI:
//! classification, secret detection, capture policy, SQLite persistence and
//! search. Operating-system integration lives in the `clipforge` Tauri shell.

pub mod capture;
pub mod classify;
pub mod error;
pub mod hash;
pub mod model;
pub mod monitor;
pub mod platform;
pub mod preview;
pub mod privacy;
pub mod sensitive;
pub mod settings;
pub mod storage;

pub use capture::{CaptureResult, CaptureService};
pub use error::{CoreError, Result};
pub use model::{
    Category, ClipboardEntry, ClipboardPayload, InsertOutcome, NewEntry, PayloadKind,
    SourceApplication, StoredBlob,
};
pub use monitor::{ClipboardMonitor, MonitorEvent};
pub use platform::{AppMatchKind, ExcludedApp, ExclusionMatcher, PlatformInfo};
pub use privacy::{CaptureDecision, CapturePolicy, SkipReason};
pub use settings::{SensitivePolicy, Settings, Shortcut, ShortcutModifier, Theme};
pub use storage::collections::Collection;
pub use storage::entries::{EntryCursor, EntryQuery, Page};
pub use storage::Database;

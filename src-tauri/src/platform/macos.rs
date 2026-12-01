//! macOS-specific integration.
//!
//! Clipboard reads use `arboard`, which talks to `NSPasteboard`. `NSPasteboard`
//! has no change notification, so change detection is polling-based by design
//! (see `crate::monitor`). Source attribution uses `NSWorkspace`, which is
//! thread-safe for querying.

use clipforge_core::SourceApplication;
use objc2_app_kit::NSWorkspace;

use super::PlatformCapabilities;

pub fn capabilities() -> PlatformCapabilities {
    PlatformCapabilities {
        background_monitoring: true,
        source_attribution: true,
        notes: "Apple Silicon and Intel are supported. ClipForge must run outside the App Sandbox to read the pasteboard.",
    }
}

pub fn foreground_application() -> Option<SourceApplication> {
    let workspace = NSWorkspace::sharedWorkspace();
    let application = workspace.frontmostApplication()?;
    let name = application.localizedName().map(|value| value.to_string());
    let id = application
        .bundleIdentifier()
        .map(|value| value.to_string());
    if name.is_none() && id.is_none() {
        return None;
    }
    Some(SourceApplication { name, id })
}

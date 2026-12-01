//! Linux-specific integration.
//!
//! Clipboard access uses `arboard`:
//! - **X11**: the clipboard is owner-based; `arboard` reads it eagerly on every
//!   poll, which is why the monitor keeps the payload hashes instead of holding
//!   a reference to the source application's selection.
//! - **Wayland**: background reads are only possible where the compositor
//!   implements `wlr-data-control` (Sway, Hyprland, and other wlroots
//!   compositors). GNOME and KDE restrict this by design. `arboard` tries
//!   Wayland first and falls back to X11 without telling us which it got, so
//!   ClipForge always attempts the read and reports any failure through the
//!   monitor status instead of claiming background capture works.
//!
//! ## Source attribution limitation
//!
//! Identifying the source application on Linux requires X11 (`_NET_ACTIVE_WINDOW`
//! plus `WM_CLASS`) and has no Wayland equivalent by design. Because ClipForge
//! cannot verify that implementation across the supported desktop environments
//! yet, attribution is reported as unsupported here rather than shipped as a
//! guess. Consequences, surfaced in the UI:
//!
//! - `source_application` is empty for captured entries.
//! - Per-application exclusions cannot take effect on Linux yet (they remain
//!   configured and apply on macOS and Windows).
//!
//! The remaining privacy controls (sensitive-content detection, size limits,
//! pause) are platform-independent and still apply. Phase 4 adds attribution on
//! X11 with a test matrix; it is tracked in `docs/architecture.md`.

use clipforge_core::SourceApplication;

use super::PlatformCapabilities;

fn is_wayland_session() -> bool {
    std::env::var_os("WAYLAND_DISPLAY").is_some()
        || std::env::var("XDG_SESSION_TYPE")
            .map(|value| value.eq_ignore_ascii_case("wayland"))
            .unwrap_or(false)
}

pub fn capabilities() -> PlatformCapabilities {
    PlatformCapabilities {
        background_monitoring: true,
        source_attribution: false,
        notes: if is_wayland_session() {
            "Wayland session detected: background clipboard access requires a compositor with wlr-data-control (Sway, Hyprland). Source application detection is unavailable on Linux."
        } else {
            "X11 session detected. Source application detection is unavailable on Linux, so per-application exclusions do not apply yet."
        },
    }
}

pub fn foreground_application() -> Option<SourceApplication> {
    None
}

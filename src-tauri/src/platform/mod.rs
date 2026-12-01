//! Operating-system clipboard access and source-application attribution.
//!
//! Everything in this module runs on a single dedicated monitor thread (see
//! `crate::monitor`). That is deliberate: `arboard` must own the clipboard from
//! one thread on Linux/X11, and Windows serialises clipboard access per thread.
//! No other part of the app touches the OS clipboard directly.

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "macos")]
mod macos;
#[cfg(target_os = "windows")]
mod windows;

use std::borrow::Cow;

use clipforge_core::{ClipboardPayload, PayloadKind, SourceApplication};

/// Size limits applied while reading, so oversize payloads are never encoded or
/// copied into the database just to be rejected afterwards.
#[derive(Debug, Clone, Copy)]
pub struct ReadLimits {
    pub max_text_bytes: u64,
    pub max_image_bytes: u64,
    /// When false, rich HTML is not read at all; the plain-text alternative is
    /// captured instead.
    pub capture_html: bool,
}

impl ReadLimits {
    pub fn from_settings(settings: &clipforge_core::Settings) -> Self {
        Self {
            max_text_bytes: settings.max_text_bytes,
            max_image_bytes: settings.max_image_bytes,
            capture_html: settings.capture_html,
        }
    }
}

/// Result of inspecting the system clipboard.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReadOutcome {
    /// Clipboard holds nothing usable (empty, or only unsupported formats).
    Empty,
    Payload(ClipboardPayload),
    /// Content exists but exceeds the configured limit; reported to the user
    /// instead of being stored.
    TooLarge {
        kind: PayloadKind,
        size_bytes: u64,
        limit_bytes: u64,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ClipboardError {
    /// The clipboard cannot be accessed at all (headless session, sandbox,
    /// missing display server).
    Unavailable(String),
    /// Reading or writing failed for a specific operation.
    Io(String),
}

impl std::fmt::Display for ClipboardError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Unavailable(message) => write!(formatter, "clipboard unavailable: {message}"),
            Self::Io(message) => write!(formatter, "clipboard error: {message}"),
        }
    }
}

/// What the platform can actually do, so the UI never over-promises.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
pub struct PlatformCapabilities {
    /// Background reading of the clipboard is possible at all.
    pub background_monitoring: bool,
    /// The originating application can be identified, which is required for
    /// per-application exclusions to take effect.
    pub source_attribution: bool,
    /// Platform notes shown in the UI (Wayland limits, permissions, ...).
    pub notes: &'static str,
}

pub struct SystemClipboard {
    clipboard: arboard::Clipboard,
}

impl SystemClipboard {
    pub fn new() -> Result<Self, ClipboardError> {
        let clipboard = arboard::Clipboard::new().map_err(|error| match error {
            arboard::Error::ClipboardNotSupported => ClipboardError::Unavailable(
                "no display server or clipboard service is reachable".into(),
            ),
            other => ClipboardError::Unavailable(other.to_string()),
        })?;
        Ok(Self { clipboard })
    }

    pub fn capabilities(&self) -> PlatformCapabilities {
        platform_capabilities()
    }

    /// Reads the clipboard, preferring richer formats.
    ///
    /// Order matters: copying files also exposes their paths as text, and many
    /// apps put an image and a filename on the pasteboard at the same time, so
    /// files and images are checked before text.
    pub fn read(&mut self, limits: ReadLimits) -> Result<ReadOutcome, ClipboardError> {
        if let Ok(paths) = self.clipboard.get().file_list() {
            let paths: Vec<String> = paths
                .into_iter()
                .map(|path| path.to_string_lossy().into_owned())
                .collect();
            if !paths.is_empty() {
                let size = paths.iter().map(|path| path.len() as u64).sum::<u64>();
                if size > limits.max_text_bytes {
                    return Ok(ReadOutcome::TooLarge {
                        kind: PayloadKind::Files,
                        size_bytes: size,
                        limit_bytes: limits.max_text_bytes,
                    });
                }
                return Ok(ReadOutcome::Payload(ClipboardPayload::Files { paths }));
            }
        }

        if let Ok(image) = self.clipboard.get_image() {
            let width = image.width;
            let height = image.height;
            let raw_len = image.bytes.len() as u64;
            if width > 0 && height > 0 && raw_len > 0 {
                if raw_len > limits.max_image_bytes {
                    return Ok(ReadOutcome::TooLarge {
                        kind: PayloadKind::Image,
                        size_bytes: raw_len,
                        limit_bytes: limits.max_image_bytes,
                    });
                }
                let bytes = encode_png(width, height, image.bytes.as_ref())?;
                return Ok(ReadOutcome::Payload(ClipboardPayload::Image {
                    mime: "image/png".into(),
                    bytes,
                }));
            }
        }

        if limits.capture_html {
            if let Ok(html) = self.clipboard.get().html() {
                if !html.trim().is_empty() {
                    let text = self
                        .clipboard
                        .get_text()
                        .ok()
                        .filter(|text| !text.trim().is_empty());
                    let size = html.len() as u64 + text.as_deref().map_or(0, str::len) as u64;
                    if size > limits.max_text_bytes {
                        return Ok(ReadOutcome::TooLarge {
                            kind: PayloadKind::Html,
                            size_bytes: size,
                            limit_bytes: limits.max_text_bytes,
                        });
                    }
                    return Ok(ReadOutcome::Payload(ClipboardPayload::Html { html, text }));
                }
            }
        }

        if let Ok(text) = self.clipboard.get_text() {
            if !text.trim().is_empty() {
                if text.len() as u64 > limits.max_text_bytes {
                    return Ok(ReadOutcome::TooLarge {
                        kind: PayloadKind::Text,
                        size_bytes: text.len() as u64,
                        limit_bytes: limits.max_text_bytes,
                    });
                }
                return Ok(ReadOutcome::Payload(ClipboardPayload::Text { text }));
            }
        }

        Ok(ReadOutcome::Empty)
    }

    /// Writes a stored payload back to the clipboard.
    pub fn write(&mut self, payload: &ClipboardPayload) -> Result<(), ClipboardError> {
        let result = match payload {
            ClipboardPayload::Text { text } => self.clipboard.set_text(text.clone()),
            ClipboardPayload::Html { html, text } => {
                self.clipboard.set_html(html.clone(), text.clone())
            }
            ClipboardPayload::Image { mime, bytes } => {
                let image = decode_image(mime, bytes)?;
                self.clipboard.set_image(image)
            }
            ClipboardPayload::Files { paths } => self.clipboard.set().file_list(paths),
        };
        result.map_err(|error| ClipboardError::Io(error.to_string()))
    }

    /// Best-effort identification of the application that owns the clipboard
    /// content. Returns `None` when the platform cannot tell.
    pub fn foreground_application(&self) -> Option<SourceApplication> {
        foreground_application()
    }
}

fn encode_png(width: usize, height: usize, rgba: &[u8]) -> Result<Vec<u8>, ClipboardError> {
    use image::ImageEncoder as _;

    let expected = width
        .checked_mul(height)
        .and_then(|pixels| pixels.checked_mul(4))
        .ok_or_else(|| ClipboardError::Io("image dimensions overflow".into()))?;
    if rgba.len() < expected {
        return Err(ClipboardError::Io(format!(
            "clipboard image is truncated: expected {expected} bytes for {width}x{height} RGBA, got {}",
            rgba.len()
        )));
    }

    let mut encoded = Vec::new();
    image::codecs::png::PngEncoder::new(&mut encoded)
        .write_image(
            &rgba[..expected],
            width as u32,
            height as u32,
            image::ExtendedColorType::Rgba8,
        )
        .map_err(|error| ClipboardError::Io(format!("could not encode image as PNG: {error}")))?;
    Ok(encoded)
}

fn decode_image(mime: &str, bytes: &[u8]) -> Result<arboard::ImageData<'static>, ClipboardError> {
    if mime != "image/png" {
        return Err(ClipboardError::Io(format!(
            "unsupported stored image format: {mime}"
        )));
    }
    let image = image::load_from_memory_with_format(bytes, image::ImageFormat::Png)
        .map_err(|error| ClipboardError::Io(format!("could not decode stored PNG: {error}")))?;
    let rgba = image.to_rgba8();
    let (width, height) = rgba.dimensions();
    Ok(arboard::ImageData {
        width: width as usize,
        height: height as usize,
        bytes: Cow::Owned(rgba.into_raw()),
    })
}

#[cfg(target_os = "macos")]
fn foreground_application() -> Option<SourceApplication> {
    macos::foreground_application()
}

#[cfg(target_os = "macos")]
fn platform_capabilities() -> PlatformCapabilities {
    macos::capabilities()
}

#[cfg(target_os = "windows")]
fn foreground_application() -> Option<SourceApplication> {
    windows::foreground_application()
}

#[cfg(target_os = "windows")]
fn platform_capabilities() -> PlatformCapabilities {
    windows::capabilities()
}

#[cfg(target_os = "linux")]
fn foreground_application() -> Option<SourceApplication> {
    linux::foreground_application()
}

#[cfg(target_os = "linux")]
fn platform_capabilities() -> PlatformCapabilities {
    linux::capabilities()
}

#[cfg(not(any(target_os = "macos", target_os = "windows", target_os = "linux")))]
fn foreground_application() -> Option<SourceApplication> {
    None
}

#[cfg(not(any(target_os = "macos", target_os = "windows", target_os = "linux")))]
fn platform_capabilities() -> PlatformCapabilities {
    PlatformCapabilities {
        background_monitoring: true,
        source_attribution: false,
        notes: "This platform is not officially supported.",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn png_round_trip_preserves_pixels() {
        // 2x2 RGBA image with distinct pixels.
        let rgba: Vec<u8> = vec![
            255, 0, 0, 255, // red
            0, 255, 0, 255, // green
            0, 0, 255, 255, // blue
            255, 255, 255, 255, // white
        ];
        let png = encode_png(2, 2, &rgba).unwrap();
        assert_eq!(&png[..8], b"\x89PNG\r\n\x1a\n");

        let decoded = decode_image("image/png", &png).unwrap();
        assert_eq!(decoded.width, 2);
        assert_eq!(decoded.height, 2);
        assert_eq!(decoded.bytes.as_ref(), rgba.as_slice());
    }

    #[test]
    fn rejects_truncated_images_instead_of_panicking() {
        assert!(encode_png(10, 10, &[0; 8]).is_err());
    }

    #[test]
    fn rejects_unknown_stored_formats() {
        assert!(decode_image("image/jpeg", &[0xff, 0xd8]).is_err());
    }
}

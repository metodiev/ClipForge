//! Manual checks against the real operating-system clipboard.
//!
//! They are `#[ignore]`d because they need an interactive desktop session and
//! they overwrite the user's clipboard. Run them explicitly on each platform:
//!
//! ```bash
//! cargo test -p clipforge --test clipboard -- --ignored --nocapture
//! ```
//!
//! Results are reported in `docs/platform-matrix.md`.

use clipforge_core::ClipboardPayload;
use clipforge_lib::platform::{ReadLimits, ReadOutcome, SystemClipboard};

fn limits() -> ReadLimits {
    ReadLimits {
        max_text_bytes: 1024 * 1024,
        max_image_bytes: 8 * 1024 * 1024,
        capture_html: true,
    }
}

#[test]
#[ignore = "requires a desktop session and overwrites the clipboard"]
fn text_round_trips_through_the_real_clipboard() {
    let mut clipboard = SystemClipboard::new().expect("clipboard should be available");
    let marker = format!("clipforge-roundtrip-{}", std::process::id());

    clipboard
        .write(&ClipboardPayload::Text {
            text: marker.clone(),
        })
        .expect("write should succeed");

    match clipboard.read(limits()).expect("read should succeed") {
        ReadOutcome::Payload(ClipboardPayload::Text { text }) => {
            assert_eq!(text, marker, "clipboard returned different text");
        }
        other => panic!("expected text payload, got {other:?}"),
    }
    println!("text round-trip OK");
}

#[test]
#[ignore = "requires a desktop session; only reports what it sees"]
fn reports_what_the_clipboard_contains_right_now() {
    let mut clipboard = SystemClipboard::new().expect("clipboard should be available");
    println!("capabilities: {:?}", clipboard.capabilities());
    println!("foreground: {:?}", clipboard.foreground_application());
    match clipboard.read(limits()) {
        Ok(ReadOutcome::Payload(payload)) => {
            println!("kind: {:?}", payload.kind());
            println!("size: {} bytes", payload.size_bytes());
            println!(
                "preview: {:?}",
                clipforge_core::preview::build_preview(&payload)
            );
        }
        Ok(other) => println!("outcome: {other:?}"),
        Err(error) => println!("error: {error}"),
    }
}

#[test]
#[ignore = "requires a desktop session and overwrites the clipboard"]
fn image_round_trips_through_the_real_clipboard() {
    // 4x4 opaque red PNG produced by the same encoder the capture path uses.
    let rgba = [255u8, 0, 0, 255].repeat(16);
    let png = {
        use image::ImageEncoder as _;
        let mut bytes = Vec::new();
        image::codecs::png::PngEncoder::new(&mut bytes)
            .write_image(&rgba, 4, 4, image::ExtendedColorType::Rgba8)
            .expect("encode");
        bytes
    };

    let mut clipboard = SystemClipboard::new().expect("clipboard should be available");
    clipboard
        .write(&ClipboardPayload::Image {
            mime: "image/png".into(),
            bytes: png,
        })
        .expect("image write should succeed");

    match clipboard.read(limits()).expect("read should succeed") {
        ReadOutcome::Payload(ClipboardPayload::Image { mime, bytes }) => {
            assert_eq!(mime, "image/png");
            let decoded = image::load_from_memory_with_format(&bytes, image::ImageFormat::Png)
                .expect("stored bytes must be a valid PNG");
            assert_eq!(decoded.width(), 4);
            assert_eq!(decoded.height(), 4);
            println!("image round-trip OK ({} bytes)", bytes.len());
        }
        other => panic!("expected image payload, got {other:?}"),
    }
}

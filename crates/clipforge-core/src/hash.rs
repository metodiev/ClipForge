use sha2::{Digest, Sha256};

use crate::model::ClipboardPayload;

/// Stable identity of a clipboard payload, used for duplicate suppression.
///
/// The payload kind is mixed in so that identical bytes captured as text and
/// as HTML do not collapse into one entry.
pub fn content_hash(payload: &ClipboardPayload) -> [u8; 32] {
    let mut hasher = Sha256::new();
    hasher.update(payload.kind().as_str().as_bytes());
    hasher.update([0u8]);
    match payload {
        ClipboardPayload::Text { text } => hasher.update(text.as_bytes()),
        ClipboardPayload::Html { html, .. } => hasher.update(html.as_bytes()),
        ClipboardPayload::Image { mime, bytes } => {
            hasher.update(mime.as_bytes());
            hasher.update([0u8]);
            hasher.update(bytes);
        }
        ClipboardPayload::Files { paths } => hasher.update(paths.join("\u{0}").as_bytes()),
    };
    hasher.finalize().into()
}

/// Short, human-readable digest for logs. Never derived from payload content
/// in a way that could leak secrets.
pub fn short_hash(hash: &[u8; 32]) -> String {
    hash.iter().take(4).map(|b| format!("{b:02x}")).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn identical_payloads_hash_equally() {
        let a = ClipboardPayload::Text {
            text: "hello".into(),
        };
        let b = ClipboardPayload::Text {
            text: "hello".into(),
        };
        assert_eq!(content_hash(&a), content_hash(&b));
    }

    #[test]
    fn same_bytes_different_kind_hash_differently() {
        let text = ClipboardPayload::Text {
            text: "<b>x</b>".into(),
        };
        let html = ClipboardPayload::Html {
            html: "<b>x</b>".into(),
            text: None,
        };
        assert_ne!(content_hash(&text), content_hash(&html));
    }

    #[test]
    fn image_hash_includes_mime_type() {
        let png = ClipboardPayload::Image {
            mime: "image/png".into(),
            bytes: vec![1, 2, 3],
        };
        let jpeg = ClipboardPayload::Image {
            mime: "image/jpeg".into(),
            bytes: vec![1, 2, 3],
        };
        assert_ne!(content_hash(&png), content_hash(&jpeg));
    }
}

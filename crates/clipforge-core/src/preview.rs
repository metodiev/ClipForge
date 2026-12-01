use crate::model::ClipboardPayload;

const PREVIEW_CHARS: usize = 280;

/// Builds the one-line preview stored next to an entry.
///
/// Previews are what the history list renders, so they are kept short and free
/// of control characters regardless of payload size.
pub fn build_preview(payload: &ClipboardPayload) -> String {
    match payload {
        ClipboardPayload::Text { text } => truncate(collapse_whitespace(text)),
        ClipboardPayload::Html { html, text } => match text.as_deref() {
            Some(text) if !text.trim().is_empty() => truncate(collapse_whitespace(text)),
            _ => truncate(collapse_whitespace(&strip_tags(html))),
        },
        ClipboardPayload::Image { mime, bytes } => {
            format!(
                "Image · {} · {}",
                short_mime(mime),
                human_bytes(bytes.len())
            )
        }
        ClipboardPayload::Files { paths } => {
            let names: Vec<&str> = paths
                .iter()
                .map(|path| path.rsplit(['/', '\\']).next().unwrap_or(path))
                .collect();
            truncate(names.join(", "))
        }
    }
}

fn collapse_whitespace(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn truncate(text: String) -> String {
    if text.chars().count() <= PREVIEW_CHARS {
        return text;
    }
    let mut preview: String = text.chars().take(PREVIEW_CHARS).collect();
    preview.push('…');
    preview
}

/// Minimal tag stripper used only to produce a preview for HTML payloads that
/// carry no plain-text fallback; never used for rendering.
fn strip_tags(html: &str) -> String {
    let mut out = String::with_capacity(html.len());
    let mut in_tag = false;
    for c in html.chars() {
        match c {
            '<' => in_tag = true,
            '>' => {
                in_tag = false;
                out.push(' ');
            }
            _ if !in_tag => out.push(c),
            _ => {}
        }
    }
    out
}

fn short_mime(mime: &str) -> &str {
    mime.strip_prefix("image/").unwrap_or(mime)
}

fn human_bytes(bytes: usize) -> String {
    const UNITS: [&str; 4] = ["B", "KB", "MB", "GB"];
    let mut value = bytes as f64;
    let mut unit = 0;
    while value >= 1024.0 && unit < UNITS.len() - 1 {
        value /= 1024.0;
        unit += 1;
    }
    if unit == 0 {
        format!("{bytes} B")
    } else {
        format!("{value:.1} {}", UNITS[unit])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn collapses_multiline_text() {
        let payload = ClipboardPayload::Text {
            text: "  first line\n\n\tsecond   line  ".into(),
        };
        assert_eq!(build_preview(&payload), "first line second line");
    }

    #[test]
    fn truncates_long_text() {
        let payload = ClipboardPayload::Text {
            text: "a".repeat(PREVIEW_CHARS + 50),
        };
        let preview = build_preview(&payload);
        assert_eq!(preview.chars().count(), PREVIEW_CHARS + 1);
        assert!(preview.ends_with('…'));
    }

    #[test]
    fn prefers_plain_text_for_html() {
        let payload = ClipboardPayload::Html {
            html: "<p>markup</p>".into(),
            text: Some("plain".into()),
        };
        assert_eq!(build_preview(&payload), "plain");
    }

    #[test]
    fn describes_images_and_files() {
        let image = ClipboardPayload::Image {
            mime: "image/png".into(),
            bytes: vec![0; 2048],
        };
        assert_eq!(build_preview(&image), "Image · png · 2.0 KB");

        let files = ClipboardPayload::Files {
            paths: vec!["/Users/me/report.pdf".into(), "/tmp/a.txt".into()],
        };
        assert_eq!(build_preview(&files), "report.pdf, a.txt");
    }
}

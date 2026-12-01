use crate::model::{Category, ClipboardPayload};

/// Assigns a category to a captured payload.
///
/// Classification is intentionally heuristic and cheap: it runs on every
/// clipboard change and must never block the capture pipeline.
pub fn classify(payload: &ClipboardPayload) -> Category {
    match payload {
        ClipboardPayload::Image { .. } => Category::Image,
        ClipboardPayload::Files { .. } => Category::Files,
        ClipboardPayload::Text { text } => classify_text(text),
        ClipboardPayload::Html { html, text } => match text.as_deref() {
            Some(text) if !text.trim().is_empty() => classify_text(text),
            _ if html.trim().is_empty() => Category::Other,
            _ => Category::Text,
        },
    }
}

pub fn classify_text(text: &str) -> Category {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return Category::Other;
    }
    if is_url(trimmed) {
        return Category::Url;
    }
    if is_email(trimmed) {
        return Category::Email;
    }
    if looks_like_code(text) {
        return Category::Code;
    }
    Category::Text
}

fn is_url(text: &str) -> bool {
    if text.chars().any(char::is_whitespace) || text.contains('@') {
        return false;
    }
    let lower = text.to_ascii_lowercase();
    const SCHEMES: [&str; 7] = [
        "http://", "https://", "ftp://", "ftps://", "file://", "mailto:", "www.",
    ];
    if SCHEMES.iter().any(|s| lower.starts_with(s)) {
        return true;
    }
    // Bare domains such as example.com/path are treated as URLs.
    lower
        .split('/')
        .next()
        .filter(|host| host.contains('.') && host.len() > 3)
        .map(|host| {
            host.rsplit('.')
                .next()
                .is_some_and(|tld| tld.len() >= 2 && tld.chars().all(|c| c.is_ascii_alphabetic()))
        })
        .unwrap_or(false)
}

fn is_email(text: &str) -> bool {
    if text.chars().any(char::is_whitespace) || text.len() > 254 {
        return false;
    }
    let Some((local, domain)) = text.split_once('@') else {
        return false;
    };
    if local.is_empty() || domain.is_empty() || domain.contains('@') {
        return false;
    }
    let local_ok = local
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || ".!#$%&'*+/=?^_`{|}~-".contains(c));
    let domain_ok = domain.contains('.')
        && domain
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '-');
    local_ok && domain_ok
}

fn looks_like_code(text: &str) -> bool {
    let trimmed = text.trim_start();
    if trimmed.starts_with("```") || trimmed.starts_with("~~~") {
        return true;
    }

    let mut score = 0u32;
    for line in text.lines().take(400) {
        let line = line.trim_start();
        if line.is_empty() {
            continue;
        }
        const LINE_PREFIXES: [&str; 22] = [
            "fn ",
            "def ",
            "class ",
            "function ",
            "import ",
            "from ",
            "#include",
            "#define",
            "package ",
            "use ",
            "public ",
            "private ",
            "protected ",
            "const ",
            "let ",
            "var ",
            "impl ",
            "SELECT ",
            "INSERT ",
            "UPDATE ",
            "DELETE ",
            "<?php",
        ];
        if LINE_PREFIXES.iter().any(|p| line.starts_with(p)) {
            score += 2;
        }
    }

    const SYMBOLS: [&str; 12] = [
        "=>", "->", "::", "==", "!=", "&&", "||", ");", "};", "}\n", "</", "/>",
    ];
    score += SYMBOLS.iter().filter(|s| text.contains(**s)).count() as u32;

    score >= 3
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::ClipboardPayload;

    fn text(value: &str) -> ClipboardPayload {
        ClipboardPayload::Text { text: value.into() }
    }

    #[test]
    fn classifies_urls() {
        assert_eq!(classify_text("https://example.com/docs?a=1"), Category::Url);
        assert_eq!(classify_text("www.example.org"), Category::Url);
        assert_eq!(classify_text("example.com"), Category::Url);
    }

    #[test]
    fn classifies_emails() {
        assert_eq!(classify_text("dev@example.com"), Category::Email);
        assert_eq!(classify_text("not an email"), Category::Text);
    }

    #[test]
    fn classifies_code() {
        assert_eq!(classify_text("const answer = compute();"), Category::Code);
        assert_eq!(
            classify_text("fn main() {\n    println!(\"hi\");\n}"),
            Category::Code
        );
        assert_eq!(classify_text("```ts\nlet a = 1\n```"), Category::Code);
    }

    #[test]
    fn prose_is_not_code() {
        assert_eq!(
            classify_text("I will import the file tomorrow."),
            Category::Text
        );
        assert_eq!(
            classify_text("Remember to delete the old notes"),
            Category::Text
        );
    }

    #[test]
    fn payload_kinds_map_to_categories() {
        assert_eq!(
            classify(&ClipboardPayload::Image {
                mime: "image/png".into(),
                bytes: vec![1]
            }),
            Category::Image
        );
        assert_eq!(
            classify(&ClipboardPayload::Files {
                paths: vec!["/tmp/a".into()]
            }),
            Category::Files
        );
        assert_eq!(classify(&text("   ")), Category::Other);
    }

    #[test]
    fn html_uses_plain_text_fallback() {
        let payload = ClipboardPayload::Html {
            html: "<a href=\"https://example.com\">x</a>".into(),
            text: Some("https://example.com".into()),
        };
        assert_eq!(classify(&payload), Category::Url);
    }
}

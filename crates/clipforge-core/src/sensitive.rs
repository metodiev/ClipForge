use crate::model::ClipboardPayload;

/// Why a payload was flagged as containing credentials.
///
/// Reasons are safe to log; payload content never is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SensitivityReason {
    PrivateKeyBlock,
    CredentialAssignment,
    AuthorizationHeader,
    ProviderToken,
}

/// Heuristic secret detection.
///
/// This is a defence-in-depth signal, not a guarantee: it flags the common
/// shapes of secrets so the UI can mask them and the privacy policy can skip
/// capturing them. It deliberately errs towards flagging, and the result is
/// always user-visible (`ClipboardEntry::is_sensitive`).
pub fn detect(payload: &ClipboardPayload) -> Option<SensitivityReason> {
    let text = match payload {
        ClipboardPayload::Text { text } => text.as_str(),
        ClipboardPayload::Html { text, .. } => text.as_deref()?,
        _ => return None,
    };
    detect_in_text(text)
}

pub fn detect_in_text(text: &str) -> Option<SensitivityReason> {
    if text.len() > 1_000_000 {
        // Refuse to scan pathological payloads; treat them as sensitive so
        // they are not silently stored without analysis.
        return Some(SensitivityReason::ProviderToken);
    }
    if contains_private_key_block(text) {
        return Some(SensitivityReason::PrivateKeyBlock);
    }
    if contains_authorization_header(text) {
        return Some(SensitivityReason::AuthorizationHeader);
    }
    if contains_provider_token(text) {
        return Some(SensitivityReason::ProviderToken);
    }
    if contains_credential_assignment(text) {
        return Some(SensitivityReason::CredentialAssignment);
    }
    None
}

fn contains_private_key_block(text: &str) -> bool {
    text.contains("-----BEGIN ") && text.contains("PRIVATE KEY-----")
}

fn contains_authorization_header(text: &str) -> bool {
    let lower = text.to_ascii_lowercase();
    match lower.find("bearer ") {
        Some(index) => {
            let token: String = lower[index + "bearer ".len()..]
                .chars()
                .take_while(|c| c.is_ascii_alphanumeric() || "-._~+/=".contains(*c))
                .collect();
            token.len() >= 20
        }
        None => false,
    }
}

fn contains_provider_token(text: &str) -> bool {
    text.split(|c: char| c.is_whitespace() || "\"'`,;()[]{}<>".contains(c))
        .any(|token| {
            (token.starts_with("AKIA") && token.len() == 20)
                || (token.starts_with("ghp_") && token.len() >= 36)
                || (token.starts_with("gho_") && token.len() >= 36)
                || (token.starts_with("ghs_") && token.len() >= 36)
                || (token.starts_with("github_pat_") && token.len() >= 30)
                || (token.starts_with("sk-") && token.len() >= 20)
                || (token.starts_with("xoxb-") && token.len() >= 20)
        })
}

const SENSITIVE_KEYS: [&str; 14] = [
    "password",
    "passwd",
    "pwd",
    "secret",
    "client_secret",
    "token",
    "auth_token",
    "access_token",
    "refresh_token",
    "api_key",
    "apikey",
    "private_key",
    "authorization",
    "credentials",
];

fn contains_credential_assignment(text: &str) -> bool {
    let lower = text.to_ascii_lowercase();
    SENSITIVE_KEYS.iter().any(|key| {
        lower.match_indices(key).any(|(index, _)| {
            let before_ok = lower[..index]
                .chars()
                .next_back()
                .is_none_or(|c| !c.is_alphanumeric());
            if !before_ok {
                return false;
            }
            assignment_value(&lower[index + key.len()..])
        })
    })
}

/// Reads `[ws] [=|:] [ws] ["|'] value` and reports whether the value looks
/// like an actual secret rather than an empty placeholder.
fn assignment_value(rest: &str) -> bool {
    let rest = rest.trim_start();
    // `"password": "..."` has a closing quote between the key and the colon.
    let rest = rest.strip_prefix(['"', '\'']).unwrap_or(rest);
    let rest = rest.trim_start();
    let Some(rest) = rest.strip_prefix(['=', ':']) else {
        return false;
    };
    let rest = rest.trim_start();
    let rest = rest.strip_prefix(['"', '\'']).unwrap_or(rest);
    let value: String = rest
        .chars()
        .take_while(|c| !c.is_whitespace() && !"\"',;&}".contains(*c))
        .collect();
    if value.len() < 4 {
        return false;
    }
    let placeholder = [
        "null", "none", "true", "false", "changeme", "xxx", "***", "...", "your_", "<", "${",
    ];
    let lower = value.to_ascii_lowercase();
    !placeholder
        .iter()
        .any(|p| lower.starts_with(p) || lower == *p)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_private_keys() {
        let pem = "-----BEGIN RSA PRIVATE KEY-----\nMIIEow...\n-----END RSA PRIVATE KEY-----";
        assert_eq!(
            detect_in_text(pem),
            Some(SensitivityReason::PrivateKeyBlock)
        );
    }

    #[test]
    fn detects_json_credentials() {
        assert_eq!(
            detect_in_text(r#"{"user":"a","password":"hunter2"}"#),
            Some(SensitivityReason::CredentialAssignment)
        );
        assert_eq!(
            detect_in_text("db_password = s3cr3t-value"),
            Some(SensitivityReason::CredentialAssignment)
        );
        assert!(detect_in_text("API_KEY = sk-live-1234567890abcdef").is_some());
    }

    #[test]
    fn detects_provider_tokens_and_bearer() {
        assert_eq!(
            detect_in_text("ghp_abcdefghijklmnopqrstuvwxyz0123456789"),
            Some(SensitivityReason::ProviderToken)
        );
        assert_eq!(
            detect_in_text("Authorization: Bearer abcdefghijklmnopqrstuvwxyz123456"),
            Some(SensitivityReason::AuthorizationHeader)
        );
    }

    #[test]
    fn ignores_placeholders_and_prose() {
        assert_eq!(detect_in_text("password = changeme"), None);
        assert_eq!(detect_in_text("password: ****"), None);
        assert_eq!(detect_in_text("The password reset link expired."), None);
        assert_eq!(detect_in_text("my_tokenizer is fast"), None);
    }

    #[test]
    fn does_not_flag_images_or_files() {
        assert_eq!(
            detect(&ClipboardPayload::Image {
                mime: "image/png".into(),
                bytes: vec![1]
            }),
            None
        );
        assert_eq!(
            detect(&ClipboardPayload::Files {
                paths: vec!["password.txt".into()]
            }),
            None
        );
    }
}

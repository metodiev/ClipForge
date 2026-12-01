use serde::{Deserialize, Serialize};

/// How the payload was captured from the operating system clipboard.
///
/// `Html` keeps both the rich markup and its plain-text fallback so that a
/// paste can preserve formatting while search still works on readable text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ClipboardPayload {
    Text { text: String },
    Html { html: String, text: Option<String> },
    Image { mime: String, bytes: Vec<u8> },
    Files { paths: Vec<String> },
}

impl ClipboardPayload {
    pub fn kind(&self) -> PayloadKind {
        match self {
            Self::Text { .. } => PayloadKind::Text,
            Self::Html { .. } => PayloadKind::Html,
            Self::Image { .. } => PayloadKind::Image,
            Self::Files { .. } => PayloadKind::Files,
        }
    }

    /// Size of the stored payload in bytes, used for quotas and UI hints.
    pub fn size_bytes(&self) -> u64 {
        match self {
            Self::Text { text } => text.len() as u64,
            Self::Html { html, text } => (html.len() + text.as_deref().map_or(0, str::len)) as u64,
            Self::Image { bytes, .. } => bytes.len() as u64,
            Self::Files { paths } => paths.iter().map(|p| p.len() as u64).sum(),
        }
    }

    /// Text the search index and previews are built from.
    pub fn searchable_text(&self) -> Option<&str> {
        match self {
            Self::Text { text } => Some(text),
            Self::Html { text, .. } => text.as_deref(),
            Self::Image { .. } | Self::Files { .. } => None,
        }
    }

    pub fn html(&self) -> Option<&str> {
        match self {
            Self::Html { html, .. } => Some(html),
            _ => None,
        }
    }

    pub fn image(&self) -> Option<(&str, &[u8])> {
        match self {
            Self::Image { mime, bytes } => Some((mime, bytes)),
            _ => None,
        }
    }

    pub fn is_empty(&self) -> bool {
        match self {
            Self::Text { text } => text.trim().is_empty(),
            Self::Html { html, text } => {
                html.trim().is_empty() && text.as_deref().is_none_or(|t| t.trim().is_empty())
            }
            Self::Image { bytes, .. } => bytes.is_empty(),
            Self::Files { paths } => paths.is_empty(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PayloadKind {
    Text,
    Html,
    Image,
    Files,
}

impl PayloadKind {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Text => "text",
            Self::Html => "html",
            Self::Image => "image",
            Self::Files => "files",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "text" => Some(Self::Text),
            "html" => Some(Self::Html),
            "image" => Some(Self::Image),
            "files" => Some(Self::Files),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Category {
    Text,
    Code,
    Image,
    Url,
    Files,
    Email,
    Other,
}

impl Category {
    pub const ALL: [Category; 7] = [
        Category::Text,
        Category::Code,
        Category::Image,
        Category::Url,
        Category::Files,
        Category::Email,
        Category::Other,
    ];

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Text => "text",
            Self::Code => "code",
            Self::Image => "image",
            Self::Url => "url",
            Self::Files => "files",
            Self::Email => "email",
            Self::Other => "other",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|c| c.as_str() == value)
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SourceApplication {
    pub name: Option<String>,
    /// Bundle identifier on macOS, executable name on Windows, WM_CLASS on X11.
    pub id: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ClipboardEntry {
    pub id: i64,
    pub payload_kind: PayloadKind,
    pub category: Category,
    pub content: Option<String>,
    pub content_html: Option<String>,
    pub preview: String,
    pub size_bytes: u64,
    pub is_pinned: bool,
    pub is_favorite: bool,
    pub is_sensitive: bool,
    pub source_app_name: Option<String>,
    pub source_app_id: Option<String>,
    pub created_at: i64,
    pub last_copied_at: i64,
    pub expires_at: Option<i64>,
}

impl ClipboardEntry {
    /// Whether this entry must survive history trimming and "clear history".
    pub fn is_protected(&self) -> bool {
        self.is_pinned || self.is_favorite
    }
}

#[derive(Debug, Clone)]
pub struct NewEntry {
    pub payload: ClipboardPayload,
    pub category: Category,
    pub preview: String,
    pub content_hash: [u8; 32],
    pub is_sensitive: bool,
    pub source_app: SourceApplication,
    pub now: i64,
    pub expires_at: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoredBlob {
    pub mime: String,
    pub data: Vec<u8>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InsertOutcome {
    pub entry_id: i64,
    /// True when an existing live entry was promoted instead of inserting.
    pub promoted: bool,
}

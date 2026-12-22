use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(from = "String", into = "String")]
pub enum NoticeSeverity {
    Info,
    Warning,
    Error,
    Other(String),
}

impl From<String> for NoticeSeverity {
    fn from(value: String) -> Self {
        match value.as_str() {
            "info" => Self::Info,
            "warning" => Self::Warning,
            "error" => Self::Error,
            _ => Self::Other(value),
        }
    }
}

impl From<NoticeSeverity> for String {
    fn from(severity: NoticeSeverity) -> Self {
        match severity {
            NoticeSeverity::Info => "info".to_owned(),
            NoticeSeverity::Warning => "warning".to_owned(),
            NoticeSeverity::Error => "error".to_owned(),
            NoticeSeverity::Other(other) => other,
        }
    }
}

impl NoticeSeverity {
    #[must_use]
    pub const fn word(&self) -> &'static str {
        match self {
            Self::Warning => "Warning",
            Self::Error => "Error",
            Self::Info | Self::Other(_) => "",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Notice {
    pub severity: NoticeSeverity,
    pub title: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
}

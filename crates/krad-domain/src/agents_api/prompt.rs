use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::fmt;
use std::time::Duration;

use crate::PromptAsker;

pub const DEFAULT_PROMPT_TIMEOUT: Duration = Duration::from_mins(5);
pub const MAX_PROMPT_TIMEOUT: Duration = Duration::from_hours(24);
pub const MAX_PROMPT_ITEMS: usize = 2000;
const REDACTED: &str = "[REDACTED]";

const fn default_timeout_secs() -> u64 {
    DEFAULT_PROMPT_TIMEOUT.as_secs()
}

#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct PromptItem {
    pub id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub detail: Option<String>,
}

impl PromptItem {
    #[must_use]
    pub fn new(id: &str, title: &str) -> Self {
        Self {
            id: id.to_owned(),
            title: Some(title.to_owned()),
            detail: None,
        }
    }
}

#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(tag = "form", rename_all = "snake_case")]
pub enum PromptForm {
    Text {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        placeholder: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        value: Option<String>,
        #[serde(default)]
        secret: bool,
    },
    Choice {
        items: Vec<PromptItem>,
        #[serde(default)]
        allow_other: bool,
    },
    Multi {
        items: Vec<PromptItem>,
    },
}

impl PromptForm {
    #[must_use]
    pub const fn is_secret(&self) -> bool {
        matches!(self, Self::Text { secret: true, .. })
    }

    fn items(&self) -> &[PromptItem] {
        match self {
            Self::Text { .. } => &[],
            Self::Choice { items, .. } | Self::Multi { items } => items,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "snake_case")]
pub enum WhenNobody {
    #[default]
    Wait,
    Fail,
}

#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct PromptSpec {
    pub title: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub detail: Option<String>,
    #[serde(flatten)]
    pub form: PromptForm,
    #[serde(default = "default_timeout_secs")]
    pub timeout_secs: u64,
    #[serde(default)]
    pub when_nobody: WhenNobody,
    #[serde(flatten)]
    pub asker: PromptAsker,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum PromptRefusal {
    NoTitle,
    TooLong,
    TooManyItems,
    RepeatedItem,
    NoItems,
    SecretFromOutside,
}

impl fmt::Display for PromptRefusal {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::NoTitle => "a prompt needs a title",
            Self::TooLong => "a prompt waits at most 24 hours",
            Self::TooManyItems => "a prompt offers at most 2000 items",
            Self::RepeatedItem => "two items of the prompt share an id",
            Self::NoItems => "a choice needs at least one item",
            Self::SecretFromOutside => "only the app itself may ask for a secret",
        })
    }
}

impl std::error::Error for PromptRefusal {}

impl PromptSpec {
    #[must_use]
    pub fn timeout(&self) -> Duration {
        Duration::from_secs(self.timeout_secs).min(MAX_PROMPT_TIMEOUT)
    }

    /// # Errors
    ///
    /// Returns why the prompt cannot be shown.
    pub fn check(&self) -> Result<(), PromptRefusal> {
        if self.title.trim().is_empty() {
            return Err(PromptRefusal::NoTitle);
        }
        if Duration::from_secs(self.timeout_secs) > MAX_PROMPT_TIMEOUT {
            return Err(PromptRefusal::TooLong);
        }
        let items = self.form.items();
        if items.len() > MAX_PROMPT_ITEMS {
            return Err(PromptRefusal::TooManyItems);
        }
        if matches!(
            self.form,
            PromptForm::Choice {
                allow_other: false,
                ..
            }
        ) && items.is_empty()
        {
            return Err(PromptRefusal::NoItems);
        }
        let mut ids = HashSet::new();
        if !items.iter().all(|item| ids.insert(item.id.as_str())) {
            return Err(PromptRefusal::RepeatedItem);
        }
        if self.form.is_secret() && !self.asker.is_the_app() {
            return Err(PromptRefusal::SecretFromOutside);
        }
        Ok(())
    }

    #[must_use]
    pub fn accepts(&self, reply: &PromptReply) -> bool {
        let offered = |id: &str| self.form.items().iter().any(|item| item.id == id);
        match (&self.form, reply) {
            (PromptForm::Text { .. }, PromptReply::Text { .. }) => true,
            (PromptForm::Choice { .. }, PromptReply::Chosen { id }) => offered(id),
            (PromptForm::Choice { allow_other, .. }, PromptReply::Other { .. }) => *allow_other,
            (PromptForm::Multi { .. }, PromptReply::Picked { ids }) => {
                ids.iter().all(|id| offered(id))
            }
            _ => false,
        }
    }
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(transparent)]
pub struct PromptText(String);

impl PromptText {
    #[must_use]
    pub const fn new(text: String) -> Self {
        Self(text)
    }

    #[must_use]
    pub fn expose(&self) -> &str {
        &self.0
    }

    #[must_use]
    pub fn into_text(self) -> String {
        self.0
    }
}

impl fmt::Debug for PromptText {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(REDACTED)
    }
}

#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(tag = "reply", rename_all = "snake_case")]
pub enum PromptReply {
    Text { text: PromptText },
    Chosen { id: String },
    Other { text: String },
    Picked { ids: Vec<String> },
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "snake_case")]
pub enum PromptEnding {
    Answered,
    Cancelled,
    Timeout,
    NoClient,
    Unsupported,
    Busy,
    Failed,
    #[cfg_attr(feature = "ts", ts(skip))]
    #[serde(other)]
    Unknown,
}

impl PromptEnding {
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Answered => "answered",
            Self::Cancelled => "cancelled",
            Self::Timeout => "timeout",
            Self::NoClient => "no_client",
            Self::Unsupported => "unsupported",
            Self::Busy => "busy",
            Self::Failed => "failed",
            Self::Unknown => "unknown",
        }
    }
}

#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(tag = "outcome", rename_all = "snake_case")]
pub enum PromptOutcome {
    Answered { reply: PromptReply },
    Ended { ending: PromptEnding },
}

#[cfg(test)]
mod tests;

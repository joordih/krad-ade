use agent_client_protocol_schema::v1::StopReason;
use krad_domain::TokenUsage;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PromptResponse {
    pub stop_reason: StopReason,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub usage: Option<TurnUsage>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct TurnUsage {
    #[serde(default, rename = "inputTokens")]
    pub input: u64,
    #[serde(default, rename = "outputTokens")]
    pub output: u64,
    #[serde(default, rename = "cachedReadTokens")]
    pub cached_read: u64,
    #[serde(default, rename = "cachedWriteTokens")]
    pub cached_write: u64,
}

impl From<TurnUsage> for TokenUsage {
    fn from(usage: TurnUsage) -> Self {
        Self {
            input: usage.input,
            output: usage.output,
            cache_read: usage.cached_read,
            cache_write: usage.cached_write,
        }
    }
}

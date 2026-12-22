use serde::{Deserialize, Serialize};

use super::patch::{readable_patch, Patch};
use crate::acp::content::ContentBlock;
use crate::acp::ids::CompactionId;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(from = "String", into = "String")]
pub enum CompactionStatus {
    InProgress,
    Completed,
    Failed,
    Cancelled,
    Other(String),
}

impl From<String> for CompactionStatus {
    fn from(value: String) -> Self {
        match value.as_str() {
            "in_progress" => Self::InProgress,
            "completed" => Self::Completed,
            "failed" => Self::Failed,
            "cancelled" => Self::Cancelled,
            _ => Self::Other(value),
        }
    }
}

impl From<CompactionStatus> for String {
    fn from(status: CompactionStatus) -> Self {
        match status {
            CompactionStatus::InProgress => "in_progress".to_owned(),
            CompactionStatus::Completed => "completed".to_owned(),
            CompactionStatus::Failed => "failed".to_owned(),
            CompactionStatus::Cancelled => "cancelled".to_owned(),
            CompactionStatus::Other(other) => other,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CompactionUpdate {
    pub compaction_id: CompactionId,
    pub status: CompactionStatus,
    #[serde(
        default,
        skip_serializing_if = "Patch::is_unchanged",
        deserialize_with = "readable_patch"
    )]
    pub summary: Patch<Vec<ContentBlock>>,
    #[serde(default, skip_serializing_if = "Patch::is_unchanged")]
    pub error: Patch<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CompactionSummaryChunk {
    pub compaction_id: CompactionId,
    pub content: ContentBlock,
}

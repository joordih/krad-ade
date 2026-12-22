use serde::{Deserialize, Serialize};

use super::patch::{readable_patch, Patch};
use crate::acp::content::ContentBlock;
use crate::acp::ids::{MessageId, SessionId};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionMessage {
    pub message_id: MessageId,
    #[serde(default, skip_serializing_if = "Patch::is_unchanged")]
    pub sender_session_id: Patch<SessionId>,
    #[serde(default, skip_serializing_if = "Patch::is_unchanged")]
    pub recipient_session_id: Patch<SessionId>,
    #[serde(default, skip_serializing_if = "Patch::is_unchanged")]
    pub sender_message_id: Patch<MessageId>,
    #[serde(default, skip_serializing_if = "Patch::is_unchanged")]
    pub recipient_message_id: Patch<MessageId>,
    #[serde(
        default,
        skip_serializing_if = "Patch::is_unchanged",
        deserialize_with = "readable_patch"
    )]
    pub content: Patch<Vec<ContentBlock>>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionMessageChunk {
    pub message_id: MessageId,
    pub content: ContentBlock,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionReference {
    pub session_id: SessionId,
}

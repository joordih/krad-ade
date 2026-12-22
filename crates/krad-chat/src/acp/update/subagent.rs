use serde::{Deserialize, Serialize};
use std::path::PathBuf;

use super::patch::Patch;
use crate::acp::ids::SessionId;
use crate::acp::lenient::offered;
use crate::acp::rpc::RpcError;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct SubagentSessionCapabilities {
    #[serde(deserialize_with = "offered")]
    pub cancel: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(from = "String", into = "String")]
pub enum SubagentState {
    Running,
    RequiresAction,
    Idle,
    Unknown,
    Other(String),
}

impl From<String> for SubagentState {
    fn from(value: String) -> Self {
        match value.as_str() {
            "running" => Self::Running,
            "requires_action" => Self::RequiresAction,
            "idle" => Self::Idle,
            "unknown" => Self::Unknown,
            _ => Self::Other(value),
        }
    }
}

impl From<SubagentState> for String {
    fn from(state: SubagentState) -> Self {
        match state {
            SubagentState::Running => "running".to_owned(),
            SubagentState::RequiresAction => "requires_action".to_owned(),
            SubagentState::Idle => "idle".to_owned(),
            SubagentState::Unknown => "unknown".to_owned(),
            SubagentState::Other(other) => other,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(from = "String", into = "String")]
pub enum SubagentStopReason {
    EndTurn,
    MaxTokens,
    MaxTurnRequests,
    Refusal,
    Cancelled,
    Error,
    Other(String),
}

impl From<String> for SubagentStopReason {
    fn from(value: String) -> Self {
        match value.as_str() {
            "end_turn" => Self::EndTurn,
            "max_tokens" => Self::MaxTokens,
            "max_turn_requests" => Self::MaxTurnRequests,
            "refusal" => Self::Refusal,
            "cancelled" => Self::Cancelled,
            "error" => Self::Error,
            _ => Self::Other(value),
        }
    }
}

impl From<SubagentStopReason> for String {
    fn from(reason: SubagentStopReason) -> Self {
        match reason {
            SubagentStopReason::EndTurn => "end_turn".to_owned(),
            SubagentStopReason::MaxTokens => "max_tokens".to_owned(),
            SubagentStopReason::MaxTurnRequests => "max_turn_requests".to_owned(),
            SubagentStopReason::Refusal => "refusal".to_owned(),
            SubagentStopReason::Cancelled => "cancelled".to_owned(),
            SubagentStopReason::Error => "error".to_owned(),
            SubagentStopReason::Other(other) => other,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StateUpdate {
    pub state: SubagentState,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stop_reason: Option<SubagentStopReason>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<RpcError>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SubagentUpdate {
    pub session_id: SessionId,
    #[serde(default, skip_serializing_if = "Patch::is_unchanged")]
    pub title: Patch<String>,
    #[serde(default, skip_serializing_if = "Patch::is_unchanged")]
    pub description: Patch<String>,
    #[serde(default, skip_serializing_if = "Patch::is_unchanged")]
    pub capabilities: Patch<SubagentSessionCapabilities>,
    #[serde(default, skip_serializing_if = "Patch::is_unchanged")]
    pub state: Patch<StateUpdate>,
    #[serde(default, skip_serializing_if = "Patch::is_unchanged")]
    pub cwd: Patch<PathBuf>,
    #[serde(default, skip_serializing_if = "Patch::is_unchanged")]
    pub additional_directories: Patch<Vec<String>>,
}

use serde::{Deserialize, Serialize};

use crate::agent::AgentPreset;

#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(transparent)]
pub struct RewindId(String);

impl RewindId {
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl From<&str> for RewindId {
    fn from(id: &str) -> Self {
        Self(id.to_owned())
    }
}

impl From<String> for RewindId {
    fn from(id: String) -> Self {
        Self(id)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub enum RewindPoint {
    Message(RewindId),
    Turn(RewindId),
    Prompt(usize),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "snake_case")]
pub enum RewindScope {
    Conversation,
    ConversationAndFiles,
}

impl RewindScope {
    #[must_use]
    pub const fn restores_files(self) -> bool {
        matches!(self, Self::ConversationAndFiles)
    }
}

impl AgentPreset {
    #[must_use]
    pub const fn restores_files(self) -> bool {
        match self {
            Self::ClaudeCode | Self::Opencode | Self::Gateway => true,
            Self::Shell | Self::Codex | Self::Antigravity | Self::CommandCode | Self::Acp(_) => {
                false
            }
        }
    }

    #[must_use]
    pub fn rewinds(self) -> bool {
        match self {
            Self::ClaudeCode | Self::Codex | Self::Opencode | Self::Gateway => true,
            Self::Acp(_) => self.adapted_harness() == Self::Antigravity,
            Self::Shell | Self::Antigravity | Self::CommandCode => false,
        }
    }

    #[must_use]
    pub const fn rewinds_from_home(self) -> bool {
        match self {
            Self::ClaudeCode => true,
            Self::Shell
            | Self::Codex
            | Self::Opencode
            | Self::Antigravity
            | Self::CommandCode
            | Self::Gateway
            | Self::Acp(_) => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::acp::built_in_acp_agents;

    #[test]
    fn codex_and_antigravity_chats_rewind_without_their_files_and_other_acp_agents_do_not() {
        for preset in AgentPreset::listed(&built_in_acp_agents()) {
            let (rewinds, restores, from_home) = match preset {
                AgentPreset::ClaudeCode => (true, true, true),
                AgentPreset::Opencode | AgentPreset::Gateway => (true, true, false),
                AgentPreset::Codex => (true, false, false),
                AgentPreset::Acp(id) if id.as_str() == "antigravity" => (true, false, false),
                AgentPreset::Shell
                | AgentPreset::Antigravity
                | AgentPreset::CommandCode
                | AgentPreset::Acp(_) => (false, false, false),
            };
            assert_eq!(preset.rewinds(), rewinds, "{preset:?}");
            assert_eq!(preset.restores_files(), restores, "{preset:?}");
            assert_eq!(preset.rewinds_from_home(), from_home, "{preset:?}");
        }
    }

    #[test]
    fn rewind_points_persist_as_tagged_ids() {
        for (point, persisted) in [
            (
                RewindPoint::Message(RewindId::from("msg_1")),
                r#"{"Message":"msg_1"}"#,
            ),
            (
                RewindPoint::Turn(RewindId::from("turn-2")),
                r#"{"Turn":"turn-2"}"#,
            ),
            (RewindPoint::Prompt(3), r#"{"Prompt":3}"#),
        ] {
            assert_eq!(
                serde_json::to_string(&point).ok().as_deref(),
                Some(persisted)
            );
            assert_eq!(
                serde_json::from_str::<RewindPoint>(persisted).ok(),
                Some(point)
            );
        }
    }
}

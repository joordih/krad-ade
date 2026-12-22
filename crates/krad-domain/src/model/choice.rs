use serde::de::value::{Error as ValueError, StrDeserializer};
use serde::de::IntoDeserializer;
use serde::{Deserialize, Deserializer, Serialize};

use super::{lenient_effort, lenient_model, Effort, ModelId};
use crate::acp::AcpModeId;
use crate::permission_mode::PermissionMode;

fn lenient_mode<'de, D: Deserializer<'de>>(
    deserializer: D,
) -> Result<Option<PermissionMode>, D::Error> {
    let mode = Option::<String>::deserialize(deserializer)?;
    Ok(mode.and_then(|mode| {
        let named: StrDeserializer<'_, ValueError> = mode.as_str().into_deserializer();
        PermissionMode::deserialize(named).ok()
    }))
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct ChatChoice {
    #[serde(
        default,
        deserialize_with = "lenient_model",
        skip_serializing_if = "Option::is_none"
    )]
    pub model: Option<ModelId>,
    #[serde(
        default,
        deserialize_with = "lenient_effort",
        skip_serializing_if = "Option::is_none"
    )]
    pub effort: Option<Effort>,
    #[serde(
        default,
        deserialize_with = "lenient_mode",
        skip_serializing_if = "Option::is_none"
    )]
    pub mode: Option<PermissionMode>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub agent_mode: Option<AcpModeId>,
}

impl ChatChoice {
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.model.is_none()
            && self.effort.is_none()
            && self.mode.is_none()
            && self.agent_mode.is_none()
    }

    #[must_use]
    pub fn or(self, fallback: &Self) -> Self {
        Self {
            model: self.model.or_else(|| fallback.model.clone()),
            effort: self.effort.or(fallback.effort),
            mode: self.mode.or(fallback.mode),
            agent_mode: match (&self.agent_mode, self.mode) {
                (None, None) => fallback.agent_mode.clone(),
                _ => self.agent_mode,
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn model(name: &str) -> Option<ModelId> {
        ModelId::parse(name)
    }

    #[test]
    fn a_choice_writes_only_what_was_chosen_and_reads_back() -> serde_json::Result<()> {
        let choice = ChatChoice {
            model: model("claude-fable-5-1[1m]"),
            effort: Some(Effort::ExtraHigh),
            mode: Some(PermissionMode::Auto),
            agent_mode: Some(AcpModeId("accept-edits".to_owned())),
        };
        let text = serde_json::to_string(&choice)?;
        assert_eq!(
            text,
            r#"{"model":"claude-fable-5-1[1m]","effort":"xhigh","mode":"auto","agent_mode":"accept-edits"}"#
        );
        assert_eq!(serde_json::from_str::<ChatChoice>(&text)?, choice);
        assert_eq!(serde_json::to_string(&ChatChoice::default())?, "{}");
        Ok(())
    }

    #[test]
    fn unknown_levels_and_broken_models_read_as_unset() -> serde_json::Result<()> {
        let read: ChatChoice =
            serde_json::from_str(r#"{"model":"two words","effort":"turbo","mode":"yolo"}"#)?;
        assert!(read.is_empty());
        assert!(serde_json::from_str::<ChatChoice>("{}")?.is_empty());
        Ok(())
    }

    #[test]
    fn what_the_chat_chose_wins_over_the_remembered_default() {
        let remembered = ChatChoice {
            model: model("opus"),
            effort: Some(Effort::High),
            mode: Some(PermissionMode::Auto),
            agent_mode: None,
        };
        let chosen = ChatChoice {
            model: model("haiku"),
            effort: None,
            mode: Some(PermissionMode::Plan),
            agent_mode: None,
        };
        assert_eq!(
            chosen.or(&remembered),
            ChatChoice {
                model: model("haiku"),
                effort: Some(Effort::High),
                mode: Some(PermissionMode::Plan),
                agent_mode: None,
            }
        );
    }
}

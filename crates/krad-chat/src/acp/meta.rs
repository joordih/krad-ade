use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct AgentMeta {
    pub antigravity: AntigravityOffers,
}

impl AgentMeta {
    #[must_use]
    pub const fn appends_system_prompt(self) -> bool {
        self.antigravity.system_prompt.append
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct AntigravityOffers {
    pub system_prompt: SystemPromptOffer,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct SystemPromptOffer {
    pub append: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SessionMeta {
    pub antigravity: AntigravitySession,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AntigravitySession {
    pub system_prompt: SystemPromptAppend,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SystemPromptAppend {
    pub append: String,
}

impl SessionMeta {
    #[must_use]
    pub fn appending(instructions: &str) -> Self {
        Self {
            antigravity: AntigravitySession {
                system_prompt: SystemPromptAppend {
                    append: instructions.to_owned(),
                },
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn the_offer_to_append_to_the_system_prompt_is_read_from_the_agent_meta() {
        let offered: Result<AgentMeta, _> = serde_json::from_value(json!({
            "antigravity": {"tier": true, "systemPrompt": {"append": true}}
        }));
        assert!(offered.is_ok_and(AgentMeta::appends_system_prompt));
        let silent: Result<AgentMeta, _> = serde_json::from_value(json!({"other": {}}));
        assert!(silent.is_ok_and(|meta| !meta.appends_system_prompt()));
    }

    #[test]
    fn the_appended_instructions_ride_in_the_shape_antigravity_reads() {
        assert_eq!(
            serde_json::to_value(SessionMeta::appending("You lead this session.")).ok(),
            Some(json!({"antigravity": {"systemPrompt": {"append": "You lead this session."}}}))
        );
    }
}

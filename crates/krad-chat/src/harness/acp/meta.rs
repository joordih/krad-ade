use agent_client_protocol_schema::v1::Meta;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct AgentMeta {
    pub antigravity: Option<AntigravityOffers>,
}

impl AgentMeta {
    #[must_use]
    pub fn from_meta(meta: &Meta) -> Self {
        let antigravity = meta
            .get("antigravity")
            .and_then(Value::as_object)
            .map(|offers| {
                let append = offers
                    .get("systemPrompt")
                    .and_then(Value::as_object)
                    .and_then(|prompt| prompt.get("append"))
                    .and_then(Value::as_bool)
                    .unwrap_or(false);
                AntigravityOffers {
                    system_prompt: SystemPromptOffer { append },
                }
            });
        Self { antigravity }
    }

    #[must_use]
    pub const fn appends_system_prompt(self) -> bool {
        matches!(self.antigravity, Some(offers) if offers.system_prompt.append)
    }

    #[must_use]
    pub const fn is_antigravity(self) -> bool {
        self.antigravity.is_some()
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

    #[must_use]
    pub fn into_meta(self) -> Meta {
        let mut system_prompt = Map::new();
        system_prompt.insert(
            "append".to_owned(),
            Value::String(self.antigravity.system_prompt.append),
        );
        let mut antigravity = Map::new();
        antigravity.insert("systemPrompt".to_owned(), Value::Object(system_prompt));
        let mut meta = Map::new();
        meta.insert("antigravity".to_owned(), Value::Object(antigravity));
        meta
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ForkMeta {
    pub jetbrains: JetbrainsMeta,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct JetbrainsMeta {
    pub air: AirMeta,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AirMeta {
    pub fork: ForkPoint,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ForkPoint {
    pub message_id: String,
}

impl ForkMeta {
    #[must_use]
    pub fn after(message: &str) -> Self {
        Self {
            jetbrains: JetbrainsMeta {
                air: AirMeta {
                    fork: ForkPoint {
                        message_id: message.to_owned(),
                    },
                },
            },
        }
    }

    #[must_use]
    pub fn into_meta(self) -> Meta {
        let mut fork = Map::new();
        fork.insert(
            "messageId".to_owned(),
            Value::String(self.jetbrains.air.fork.message_id),
        );
        let mut air = Map::new();
        air.insert("fork".to_owned(), Value::Object(fork));
        let mut jetbrains = Map::new();
        jetbrains.insert("air".to_owned(), Value::Object(air));
        let mut meta = Map::new();
        meta.insert("jetbrains".to_owned(), Value::Object(jetbrains));
        meta
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn meta(value: &Value) -> Meta {
        value.as_object().cloned().unwrap_or_default()
    }

    #[test]
    fn the_offer_to_append_to_the_system_prompt_is_read_from_the_agent_meta() {
        let offered = AgentMeta::from_meta(&meta(&json!({
            "antigravity": {"tier": true, "systemPrompt": {"append": true}}
        })));
        assert!(offered.appends_system_prompt());
        let silent = AgentMeta::from_meta(&meta(&json!({"other": {}})));
        assert!(!silent.appends_system_prompt());
    }

    #[test]
    fn the_appended_instructions_ride_in_the_shape_antigravity_reads() {
        assert_eq!(
            Value::Object(SessionMeta::appending("You lead this session.").into_meta()),
            json!({"antigravity": {"systemPrompt": {"append": "You lead this session."}}})
        );
    }

    #[test]
    fn the_fork_point_rides_in_the_shape_jetbrains_reads() {
        assert_eq!(
            Value::Object(ForkMeta::after("step-5").into_meta()),
            json!({"jetbrains": {"air": {"fork": {"messageId": "step-5"}}}})
        );
    }
}

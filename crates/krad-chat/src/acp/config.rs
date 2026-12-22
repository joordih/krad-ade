use krad_domain::AcpConfigCategory;
use serde::{Deserialize, Serialize};

use super::ids::{ConfigOptionId, SessionId};
use super::lenient::readable_items;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionConfigSelect {
    pub id: ConfigOptionId,
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub category: Option<AcpConfigCategory>,
    pub current_value: String,
    #[serde(default, deserialize_with = "readable_items")]
    pub options: Vec<ConfigSelectEntry>,
}

impl SessionConfigSelect {
    pub fn choices(&self) -> impl Iterator<Item = &ConfigSelectOption> {
        self.options.iter().flat_map(|entry| match entry {
            ConfigSelectEntry::Option(option) => std::slice::from_ref(option),
            ConfigSelectEntry::Group(group) => group.options.as_slice(),
        })
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionConfigBoolean {
    pub id: ConfigOptionId,
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub category: Option<AcpConfigCategory>,
    pub current_value: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum SessionConfigOption {
    Select(SessionConfigSelect),
    Boolean(SessionConfigBoolean),
}

impl SessionConfigOption {
    #[must_use]
    pub fn id(&self) -> &ConfigOptionId {
        match self {
            Self::Select(option) => &option.id,
            Self::Boolean(option) => &option.id,
        }
    }

    #[must_use]
    pub fn name(&self) -> &str {
        match self {
            Self::Select(option) => &option.name,
            Self::Boolean(option) => &option.name,
        }
    }

    #[must_use]
    pub fn description(&self) -> Option<&str> {
        match self {
            Self::Select(option) => option.description.as_deref(),
            Self::Boolean(option) => option.description.as_deref(),
        }
    }

    #[must_use]
    pub const fn category(&self) -> Option<AcpConfigCategory> {
        match self {
            Self::Select(option) => option.category,
            Self::Boolean(option) => option.category,
        }
    }

    #[must_use]
    pub const fn select(&self) -> Option<&SessionConfigSelect> {
        match self {
            Self::Select(option) => Some(option),
            Self::Boolean(_) => None,
        }
    }

    #[must_use]
    pub const fn boolean(&self) -> Option<&SessionConfigBoolean> {
        match self {
            Self::Select(_) => None,
            Self::Boolean(option) => Some(option),
        }
    }

    pub fn choices(&self) -> impl Iterator<Item = &ConfigSelectOption> {
        self.select()
            .into_iter()
            .flat_map(SessionConfigSelect::choices)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum ConfigSelectEntry {
    Group(ConfigSelectGroup),
    Option(ConfigSelectOption),
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConfigSelectOption {
    pub value: String,
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConfigSelectGroup {
    pub group: String,
    pub name: String,
    #[serde(deserialize_with = "readable_items")]
    pub options: Vec<ConfigSelectOption>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BooleanConfigType {
    Boolean,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum SetSessionConfigValue {
    Select {
        value: String,
    },
    Boolean {
        #[serde(rename = "type")]
        kind: BooleanConfigType,
        value: bool,
    },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SetSessionConfigOptionRequest {
    pub session_id: SessionId,
    pub config_id: ConfigOptionId,
    #[serde(flatten)]
    pub value: SetSessionConfigValue,
}

impl SetSessionConfigOptionRequest {
    #[must_use]
    pub fn select(session_id: SessionId, config_id: ConfigOptionId, value: String) -> Self {
        Self {
            session_id,
            config_id,
            value: SetSessionConfigValue::Select { value },
        }
    }

    #[must_use]
    pub fn boolean(session_id: SessionId, config_id: ConfigOptionId, value: bool) -> Self {
        Self {
            session_id,
            config_id,
            value: SetSessionConfigValue::Boolean {
                kind: BooleanConfigType::Boolean,
                value,
            },
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SetSessionConfigOptionResponse {
    #[serde(default, deserialize_with = "readable_items")]
    pub config_options: Vec<SessionConfigOption>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InitialSessionConfigOption {
    pub config_id: ConfigOptionId,
    #[serde(flatten)]
    pub value: SetSessionConfigValue,
}

impl InitialSessionConfigOption {
    #[must_use]
    pub fn select(config_id: ConfigOptionId, value: String) -> Self {
        Self {
            config_id,
            value: SetSessionConfigValue::Select { value },
        }
    }

    #[must_use]
    pub fn boolean(config_id: ConfigOptionId, value: bool) -> Self {
        Self {
            config_id,
            value: SetSessionConfigValue::Boolean {
                kind: BooleanConfigType::Boolean,
                value,
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn opencode_selects_read_with_their_category_and_grouped_options_flatten() {
        let options: Result<SetSessionConfigOptionResponse, _> = serde_json::from_value(json!({
            "configOptions": [
                {"id": "model", "name": "Model", "category": "model", "type": "select",
                 "currentValue": "opencode/big-pickle",
                 "options": [{"value": "opencode/big-pickle", "name": "opencode/Big Pickle"}]},
                {"id": "mode", "name": "Session Mode", "category": "mode", "type": "select",
                 "currentValue": "build",
                 "options": [{"group": "agents", "name": "Agents", "options": [
                     {"value": "build", "name": "Build"}, {"value": "plan", "name": "Plan"}]}]},
                {"id": "fast", "name": "Fast", "type": "boolean", "currentValue": true},
                {"id": "future", "name": "Future", "type": "colour", "currentValue": "red"}
            ]
        }));
        let options = options.map_or_default(|response| response.config_options);
        assert_eq!(options.len(), 3);
        assert_eq!(options[0].category(), Some(AcpConfigCategory::Model));
        let modes: Vec<&str> = options[1]
            .choices()
            .map(|choice| choice.value.as_str())
            .collect();
        assert_eq!(modes, ["build", "plan"]);
        assert_eq!(
            options[2].boolean().map(|option| option.current_value),
            Some(true)
        );
    }

    #[test]
    fn setting_a_select_or_a_boolean_sends_the_wire_shape_the_agent_expects() {
        let session = SessionId("sess_1".to_owned());
        let config = ConfigOptionId("effort".to_owned());
        let select = SetSessionConfigOptionRequest::select(
            session.clone(),
            config.clone(),
            "high".to_owned(),
        );
        assert_eq!(
            serde_json::to_value(&select).ok(),
            Some(json!({"sessionId": "sess_1", "configId": "effort", "value": "high"}))
        );
        let boolean = SetSessionConfigOptionRequest::boolean(session, config, true);
        assert_eq!(
            serde_json::to_value(&boolean).ok(),
            Some(
                json!({"sessionId": "sess_1", "configId": "effort", "type": "boolean", "value": true})
            )
        );
    }

    #[test]
    fn initial_config_values_have_the_set_config_option_shape_without_a_session() {
        let select = InitialSessionConfigOption::select(
            ConfigOptionId("model".to_owned()),
            "opus".to_owned(),
        );
        assert_eq!(
            serde_json::to_value(&select).ok(),
            Some(json!({"configId": "model", "value": "opus"}))
        );
        let boolean = InitialSessionConfigOption::boolean(ConfigOptionId("fast".to_owned()), true);
        assert_eq!(
            serde_json::to_value(&boolean).ok(),
            Some(json!({"configId": "fast", "type": "boolean", "value": true}))
        );
    }
}

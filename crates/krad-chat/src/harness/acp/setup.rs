use agent_client_protocol_schema::v1::{
    self, AuthMethod, ContentBlock, Implementation, McpCapabilities, Meta, PromptCapabilities,
    SystemPrompt, SystemPromptMode, TextContent,
};
use krad_domain::AcpModelId;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

use super::lenient::{readable_items, readable_modes};
use super::meta::{AgentMeta, SessionMeta};
use super::secrets::Redacted;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(transparent)]
pub struct Capability(bool);

impl Capability {
    #[must_use]
    pub const fn is_offered(self) -> bool {
        self.0
    }
}

impl<'de> Deserialize<'de> for Capability {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        super::lenient::offered(deserializer).map(Self)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct SessionCapabilities {
    pub resume: Capability,
    pub fork: Capability,
    pub close: Capability,
    pub list: Capability,
    pub delete: Capability,
    pub title: Capability,
    pub options: Capability,
    pub system_prompt: Capability,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AuthCapabilities {
    pub status: Capability,
    pub logout: Capability,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct RawAuthCapabilities {
    status: Capability,
    logout: Capability,
}

impl<'de> Deserialize<'de> for AuthCapabilities {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        let value = serde_json::Value::deserialize(deserializer)?;
        let serde_json::Value::Object(map) = value else {
            return Ok(Self::default());
        };
        let raw: RawAuthCapabilities = serde_json::from_value(serde_json::Value::Object(map))
            .map_err(serde::de::Error::custom)?;
        Ok(Self {
            status: raw.status,
            logout: raw.logout,
        })
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct AgentCapabilities {
    pub load_session: bool,
    pub prompt_capabilities: PromptCapabilities,
    pub mcp_capabilities: McpCapabilities,
    pub session_capabilities: SessionCapabilities,
    pub auth: AuthCapabilities,
    #[serde(rename = "_meta", default, skip_serializing_if = "Option::is_none")]
    pub meta: Option<Meta>,
}

impl AgentCapabilities {
    #[must_use]
    pub fn agent_meta(&self) -> AgentMeta {
        self.meta.as_ref().map_or_default(AgentMeta::from_meta)
    }

    #[must_use]
    pub fn cuts_sessions(&self) -> bool {
        self.load_session
            && self.session_capabilities.fork.is_offered()
            && self.agent_meta().is_antigravity()
    }

    #[must_use]
    pub fn hears_mid_turn(&self) -> bool {
        self.cuts_sessions()
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InitializeResponse {
    pub protocol_version: agent_client_protocol_schema::ProtocolVersion,
    #[serde(default)]
    pub agent_capabilities: AgentCapabilities,
    #[serde(default, deserialize_with = "readable_items")]
    pub auth_methods: Vec<Redacted<AuthMethod>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub agent_info: Option<Implementation>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionModelState {
    pub current_model_id: AcpModelId,
    #[serde(default, deserialize_with = "readable_items")]
    pub available_models: Vec<ModelInfo>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ModelInfo {
    pub model_id: AcpModelId,
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SetSessionModelRequest {
    pub session_id: v1::SessionId,
    pub model_id: AcpModelId,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NewSessionResponse {
    pub session_id: v1::SessionId,
    #[serde(default, deserialize_with = "readable_modes")]
    pub modes: Option<v1::SessionModeState>,
    #[serde(default)]
    pub models: Option<SessionModelState>,
    #[serde(default, deserialize_with = "readable_items")]
    pub config_options: Vec<v1::SessionConfigOption>,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LoadSessionResponse {
    #[serde(default, deserialize_with = "readable_modes")]
    pub modes: Option<v1::SessionModeState>,
    #[serde(default)]
    pub models: Option<SessionModelState>,
    #[serde(default, deserialize_with = "readable_items")]
    pub config_options: Vec<v1::SessionConfigOption>,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct SetConfigOptionResponse {
    #[serde(deserialize_with = "readable_items")]
    pub config_options: Vec<v1::SessionConfigOption>,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ListSessionsResponse {
    #[serde(deserialize_with = "readable_items")]
    pub sessions: Vec<v1::SessionInfo>,
    pub next_cursor: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ForkSessionRequest {
    pub session_id: v1::SessionId,
    pub cwd: PathBuf,
    pub mcp_servers: Redacted<Vec<v1::McpServer>>,
    #[serde(rename = "_meta", skip_serializing_if = "Option::is_none")]
    pub meta: Option<Meta>,
}

pub fn standard_system_prompt(
    capabilities: &AgentCapabilities,
    instructions: Option<&str>,
) -> Option<SystemPrompt> {
    let kept = instructions
        .map(str::trim)
        .filter(|kept| !kept.is_empty())?;
    capabilities
        .session_capabilities
        .system_prompt
        .is_offered()
        .then(|| {
            SystemPrompt::new(vec![ContentBlock::Text(TextContent::new(kept))])
                .mode(SystemPromptMode::Append)
        })
}

pub fn appended_instructions(
    capabilities: &AgentCapabilities,
    instructions: Option<&str>,
) -> Option<Meta> {
    let kept = instructions
        .map(str::trim)
        .filter(|kept| !kept.is_empty())?;
    capabilities
        .agent_meta()
        .appends_system_prompt()
        .then(|| SessionMeta::appending(kept).into_meta())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_session_capability_is_offered_by_naming_it_or_setting_it_true() {
        let read = |offered, pick: &dyn Fn(&SessionCapabilities) -> bool| {
            serde_json::from_value::<AgentCapabilities>(json!({"sessionCapabilities": offered}))
                .map(|capabilities| pick(&capabilities.session_capabilities))
                .ok()
        };
        let resumes = |capabilities: &SessionCapabilities| capabilities.resume.is_offered();
        let closes = |capabilities: &SessionCapabilities| capabilities.close.is_offered();
        assert_eq!(
            read(json!({"resume": {}, "close": {}}), &resumes),
            Some(true)
        );
        assert_eq!(
            read(json!({"resume": {}, "close": {}}), &closes),
            Some(true)
        );
        assert_eq!(
            read(json!({"resume": true, "close": true}), &resumes),
            Some(true)
        );
        assert_eq!(
            read(json!({"resume": true, "close": true}), &closes),
            Some(true)
        );
        assert_eq!(read(json!({}), &resumes), Some(false));
        assert_eq!(read(json!({"resume": false}), &resumes), Some(false));
        assert_eq!(read(json!({"resume": null}), &resumes), Some(false));
        assert_eq!(read(json!({"close": null}), &closes), Some(false));
        assert_eq!(read(json!({"list": {}}), &closes), Some(false));
    }

    #[test]
    fn system_prompt_and_auth_capabilities_are_read_leniently() {
        let read =
            |value: serde_json::Value| serde_json::from_value::<AgentCapabilities>(value).ok();
        let full = read(json!({
            "sessionCapabilities": {"systemPrompt": {}},
            "auth": {"status": {}, "logout": {}}
        }))
        .unwrap_or_else(|| unreachable!("the capabilities read"));
        assert!(full.session_capabilities.system_prompt.is_offered());
        assert!(full.auth.status.is_offered());
        assert!(full.auth.logout.is_offered());
        let none = read(json!({"sessionCapabilities": {"systemPrompt": null}, "auth": null}))
            .unwrap_or_else(|| unreachable!("the capabilities read"));
        assert!(!none.session_capabilities.system_prompt.is_offered());
        assert!(!none.auth.status.is_offered());
        assert!(!none.auth.logout.is_offered());
        let partial = read(json!({"auth": {"status": {}}}))
            .unwrap_or_else(|| unreachable!("the capabilities read"));
        assert!(partial.auth.status.is_offered());
        assert!(!partial.auth.logout.is_offered());
        let standard = standard_system_prompt(&full, Some("  Lead this session.  "));
        assert!(matches!(
            &standard,
            Some(prompt)
                if prompt.mode == SystemPromptMode::Append
                    && matches!(prompt.content.as_slice(), [ContentBlock::Text(text)] if text.text == "Lead this session.")
        ));
        assert!(standard_system_prompt(&full, Some("   ")).is_none());
        assert!(standard_system_prompt(&none, Some("Lead")).is_none());
        assert!(appended_instructions(&full, Some("Lead")).is_none());
    }

    #[test]
    fn auth_methods_without_a_type_are_handled_by_the_agent_and_broken_ones_are_skipped() {
        let response: Result<InitializeResponse, _> = serde_json::from_value(json!({
            "protocolVersion": 1,
            "authMethods": [
                {"id": "oauth", "name": "Sign in"},
                {"type": "terminal", "id": "cli", "name": "Log in in a terminal", "args": ["login"], "env": {"TOKEN": "hidden-token"}},
                {"name": "no id"}
            ]
        }));
        let methods = response.map_or_default(|response| response.auth_methods);
        assert_eq!(methods.len(), 2);
        assert!(matches!(&*methods[0], AuthMethod::Agent(_)));
        assert!(matches!(
            &*methods[1],
            AuthMethod::Terminal(terminal) if terminal.args == ["login"]
        ));
        assert!(!format!("{methods:?}").contains("hidden-token"));
    }

    #[test]
    fn modes_and_models_of_a_new_session_are_read() {
        let response: Result<NewSessionResponse, _> = serde_json::from_value(json!({
            "sessionId": "sess_abc123def456",
            "modes": {
                "currentModeId": "ask",
                "availableModes": [
                    {"id": "ask", "name": "Ask", "description": "Request permission before making any changes"},
                    {"id": "code", "name": "Code"}
                ]
            },
            "models": {
                "currentModelId": "sonnet",
                "availableModels": [{"modelId": "sonnet", "name": "Sonnet"}]
            },
            "configOptions": []
        }));
        let response = response.ok();
        assert_eq!(
            response
                .as_ref()
                .and_then(|response| response.modes.as_ref())
                .map(|modes| modes.available_modes.len()),
            Some(2)
        );
        assert_eq!(
            response
                .and_then(|response| response.models)
                .map(|models| models.current_model_id),
            Some(AcpModelId("sonnet".to_owned()))
        );
    }

    #[test]
    fn lists_an_agent_leaves_out_read_as_empty() {
        let opened: Option<NewSessionResponse> = serde_json::from_value(json!({
            "sessionId": "s", "modes": {"currentModeId": "ask"}
        }))
        .ok();
        let modes = opened.and_then(|opened| opened.modes);
        assert_eq!(modes.map(|modes| modes.available_modes.len()), Some(0));
        assert_eq!(
            serde_json::from_value(json!({})).ok(),
            Some(SetConfigOptionResponse::default())
        );
        assert_eq!(
            serde_json::from_value(json!({})).ok(),
            Some(ListSessionsResponse::default())
        );
    }

    #[test]
    fn a_fork_request_keeps_its_mcp_servers_even_when_empty() {
        let request = ForkSessionRequest {
            session_id: v1::SessionId::new("sess_1"),
            cwd: PathBuf::from("/work"),
            mcp_servers: Redacted::new(Vec::new()),
            meta: None,
        };
        assert_eq!(
            serde_json::to_value(&request).ok(),
            Some(json!({"sessionId": "sess_1", "cwd": "/work", "mcpServers": []}))
        );
    }
}

use agent_client_protocol_schema::v1::{
    AuthCapabilities, AuthMethod, BooleanConfigOptionCapabilities, ClientCapabilities,
    ClientSessionCapabilities, CompactionCapabilities, ElicitationCapabilities,
    ElicitationFormCapabilities, ElicitationUrlCapabilities, FileSystemCapabilities,
    Implementation, InitializeRequest, NoticeCapabilities, SessionConfigOptionsCapabilities,
    SessionId, SubagentCapabilities,
};
use agent_client_protocol_schema::ProtocolVersion;
use krad_domain::{AcpAuthMethod, AcpSignIn, RewindId};
use std::time::Duration;

use super::choices::Choices;
use crate::harness::acp::connection::AcpError;
use crate::harness::acp::ids::domain_auth_method_id;
use crate::harness::acp::rpc::ErrorCode;
use crate::harness::acp::secrets::Redacted;
use crate::harness::acp::setup::{AgentCapabilities, NewSessionResponse};
use crate::live::refused::ResumeRefused;
use crate::live::LiveSession;

pub(super) const SETUP_TIMEOUT: Duration = Duration::from_mins(2);
const CLIENT_NAME: &str = "krad-ade";
const CLIENT_TITLE: &str = "Krad ADE";
const CANNOT_LOAD_TEXT: &str =
    "cannot reopen its saved sessions, so this message starts a new one; the earlier messages stay above";
const FORK_REFUSED_TEXT: &str = "could not fork the saved session";
const CANNOT_FORK_TEXT: &str = "cannot fork or cut its sessions, so this message starts a new one";
const LOAD_REFUSED_TEXT: &str = "could not reopen the saved session";

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Opening {
    New,
    Load(SessionId),
    Resume(SessionId),
    Fork {
        from: SessionId,
        after: Option<RewindId>,
    },
}

#[derive(Debug)]
pub(super) struct Opened {
    pub(super) id: SessionId,
    pub(super) choices: Choices,
    pub(super) replays: bool,
    pub(super) instructed: bool,
    pub(super) skipped_servers: Vec<String>,
}

impl From<NewSessionResponse> for Opened {
    fn from(started: NewSessionResponse) -> Self {
        Self {
            choices: Choices::reported(started.modes, started.models, &started.config_options),
            id: started.session_id,
            replays: false,
            instructed: false,
            skipped_servers: Vec::new(),
        }
    }
}

#[derive(Debug)]
pub(super) enum OpenFailure {
    SignIn,
    Refused(ResumeRefused),
    Failed(AcpError),
    Stopped,
}

pub(super) fn initialize_request() -> InitializeRequest {
    let capabilities = ClientCapabilities::default()
        .fs(FileSystemCapabilities::default()
            .read_text_file(true)
            .write_text_file(true))
        .terminal(true)
        .auth(AuthCapabilities::default().terminal(true))
        .session(
            ClientSessionCapabilities::default()
                .config_options(
                    SessionConfigOptionsCapabilities::default()
                        .boolean(BooleanConfigOptionCapabilities::default()),
                )
                .notices(NoticeCapabilities::default())
                .compaction(CompactionCapabilities::default()),
        )
        .elicitation(
            ElicitationCapabilities::default()
                .form(ElicitationFormCapabilities::default())
                .url(ElicitationUrlCapabilities::default()),
        )
        .subagents(SubagentCapabilities::default())
        .plan(agent_client_protocol_schema::v1::PlanCapabilities::default());
    InitializeRequest::new(ProtocolVersion::V1)
        .client_capabilities(capabilities)
        .client_info(
            Implementation::new(CLIENT_NAME, env!("CARGO_PKG_VERSION")).title(CLIENT_TITLE),
        )
}

pub(super) fn opening_for(
    session: &LiveSession,
    agent: &str,
    capabilities: &AgentCapabilities,
    import_history: bool,
) -> Result<Opening, ResumeRefused> {
    match session {
        LiveSession::Start(_) => Ok(Opening::New),
        LiveSession::Resume(id) if import_history && capabilities.load_session => {
            Ok(Opening::Load(SessionId::new(id.as_str())))
        }
        LiveSession::Resume(id)
            if capabilities.session_capabilities.resume.is_offered()
                && !capabilities.cuts_sessions() =>
        {
            Ok(Opening::Resume(SessionId::new(id.as_str())))
        }
        LiveSession::Resume(id) if capabilities.load_session => {
            Ok(Opening::Load(SessionId::new(id.as_str())))
        }
        LiveSession::Resume(_) => Err(ResumeRefused::MissingConversation(format!(
            "{agent} {CANNOT_LOAD_TEXT}"
        ))),
        LiveSession::Fork(id) if capabilities.session_capabilities.fork.is_offered() => {
            Ok(Opening::Fork {
                from: SessionId::new(id.as_str()),
                after: None,
            })
        }
        LiveSession::Fork(_) | LiveSession::Cut(_) => Err(ResumeRefused::MissingConversation(
            format!("{agent} {CANNOT_FORK_TEXT}"),
        )),
    }
}

pub(super) fn failure(error: AcpError, opening: &Opening, agent: &str) -> OpenFailure {
    match error {
        AcpError::Refused(refusal) if refusal.code == ErrorCode::AUTH_REQUIRED => {
            OpenFailure::SignIn
        }
        AcpError::Refused(refusal) if matches!(opening, Opening::Load(_) | Opening::Resume(_)) => {
            OpenFailure::Refused(ResumeRefused::MissingConversation(format!(
                "{agent} {LOAD_REFUSED_TEXT}: {refusal}"
            )))
        }
        AcpError::Refused(refusal) if matches!(opening, Opening::Fork { .. }) => {
            OpenFailure::Refused(ResumeRefused::MissingConversation(format!(
                "{agent} {FORK_REFUSED_TEXT}: {refusal}"
            )))
        }
        error => OpenFailure::Failed(error),
    }
}

pub(super) fn auth_methods(methods: &[Redacted<AuthMethod>]) -> Vec<AcpAuthMethod> {
    methods
        .iter()
        .filter_map(|method| {
            Some(match &**method {
                AuthMethod::Agent(method) => AcpAuthMethod {
                    id: domain_auth_method_id(&method.id),
                    name: method.name.clone(),
                    description: method.description.clone(),
                    sign_in: AcpSignIn::ByAgent,
                },
                AuthMethod::Terminal(method) => AcpAuthMethod {
                    id: domain_auth_method_id(&method.id),
                    name: method.name.clone(),
                    description: method.description.clone(),
                    sign_in: AcpSignIn::InTerminal {
                        args: method.args.clone(),
                        env: method.env.clone().into_iter().collect(),
                    },
                },
                _ => return None,
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn the_client_advertises_form_and_url_elicitation_and_boolean_config_options() {
        let value = serde_json::to_value(initialize_request()).ok();
        assert_eq!(
            value,
            Some(json!({
                "protocolVersion": 1,
                "clientCapabilities": {
                    "fs": {"readTextFile": true, "writeTextFile": true},
                    "terminal": true,
                    "auth": {"terminal": true},
                    "session": {
                        "configOptions": {"boolean": {}},
                        "notices": {},
                        "compaction": {}
                    },
                    "elicitation": {"form": {}, "url": {}},
                    "subagents": {},
                    "plan": {}
                },
                "clientInfo": {
                    "name": "krad-ade",
                    "title": "Krad ADE",
                    "version": env!("CARGO_PKG_VERSION")
                }
            }))
        );
    }
}

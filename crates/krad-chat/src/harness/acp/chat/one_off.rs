use agent_client_protocol_schema::v1::{
    AuthStatusUpdateNotification, CancelRequestNotification, CompleteElicitationNotification,
    DeleteSessionRequest, ListSessionsRequest, NewSessionRequest, SessionId, SessionNotification,
    SessionOptionsRequest,
};
use agent_client_protocol_schema::ProtocolVersion;
use krad_domain::{AcpAgentStart, AcpOffered, AcpSession, AcpSessionList, ResumeId};
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use super::choices::offered;
use super::opening::initialize_request;
use super::process::AgentProcess;
use super::servers::Variables;
use super::AcpConnection;
use crate::harness::acp::connection::{AcpClient, AcpError, AgentRequest, SessionState};
use crate::harness::acp::elicitation::{declined, ElicitationMode};
use crate::harness::acp::paths::AgentPaths;
use crate::harness::acp::rpc::ErrorCode;
use crate::harness::acp::setup::{AgentCapabilities, NewSessionResponse};
use crate::transport::process::Runner;

const ACP_LISTING_DEADLINE: Duration = Duration::from_mins(2);
const MAX_LIST_PAGES: usize = 100;
const CANNOT_LIST_TEXT: &str = "this agent cannot list its earlier sessions";
const CANNOT_DELETE_TEXT: &str = "this agent cannot delete its earlier sessions";
const CANNOT_LOGOUT_TEXT: &str = "this agent cannot sign out";
const STOPPED_TEXT: &str = "the agent stopped";
const TIMED_OUT_TEXT: &str = "the agent did not answer in time";
const UNSUPPORTED_VERSION_TEXT: &str = "the agent speaks an ACP version the app does not know:";

#[derive(Debug)]
pub(crate) enum OneOffError {
    SignIn,
    Message(String),
    Acp(AcpError),
}

impl OneOffError {
    pub(crate) fn into_text(self, sign_in: &str) -> String {
        match self {
            Self::SignIn => sign_in.to_owned(),
            Self::Message(message) => message,
            Self::Acp(error) => error.to_string(),
        }
    }
}

fn refused(error: AcpError) -> OneOffError {
    match error {
        AcpError::Refused(refusal) if refusal.code == ErrorCode::AUTH_REQUIRED => {
            OneOffError::SignIn
        }
        other => OneOffError::Acp(other),
    }
}

pub(crate) struct OneOff;

impl AcpClient for OneOff {
    fn session_update(&mut self, _: SessionNotification) {}

    fn request(&mut self, request: AgentRequest, _: SessionState) {
        if let AgentRequest::Elicitation(asked, responder) = request {
            if asked.mode == ElicitationMode::Url {
                responder.reply(&declined());
            }
        }
    }

    fn cancel_request(&mut self, _: CancelRequestNotification) {}

    fn auth_status_update(&mut self, _: AuthStatusUpdateNotification) {}

    fn elicitation_completed(&mut self, _: CompleteElicitationNotification) {}

    fn replay_ended(&mut self) {}

    fn closed(&mut self) {}
}

fn left(deadline: Instant) -> Result<Duration, OneOffError> {
    let left = deadline.saturating_duration_since(Instant::now());
    if left.is_zero() {
        return Err(OneOffError::Message(TIMED_OUT_TEXT.to_owned()));
    }
    Ok(left)
}

pub(super) fn request_cwd(runner: &Runner, cwd: &Path) -> PathBuf {
    AgentPaths::of(runner, cwd).agent_cwd().to_path_buf()
}

pub(crate) fn with_agent<T>(
    runner: &Runner,
    cwd: &Path,
    agent: AcpAgentStart,
    work: impl FnOnce(&AcpConnection, AgentCapabilities, &Path, Instant) -> Result<T, OneOffError>,
) -> Result<T, OneOffError> {
    let AcpAgentStart { agent, secrets } = agent;
    let start = AcpAgentStart { agent, secrets };
    let deadline = Instant::now() + ACP_LISTING_DEADLINE;
    let agent_cwd = request_cwd(runner, cwd);
    let env = super::acp_agent_env(&start, Variables::from(runner))
        .map_err(|error| OneOffError::Message(error.to_string()))?;
    let process = Arc::new(AgentProcess::default());
    let result = (|| {
        let pipes = process
            .launch(runner, cwd, &start.agent.args, &env)
            .map_err(|error| {
                OneOffError::Message(format!(
                    "cannot run {}: {error}",
                    start.agent.display_name()
                ))
            })?;
        let connection = AcpConnection::start_lines(pipes.stdout, pipes.stdin, OneOff);
        let wait = left(deadline)?;
        let initialized = connection
            .initialize(&initialize_request())
            .wait_timeout(wait)
            .map_err(refused)?;
        if initialized.protocol_version != ProtocolVersion::V1 {
            return Err(OneOffError::Message(format!(
                "{UNSUPPORTED_VERSION_TEXT} {}",
                initialized.protocol_version.as_u16()
            )));
        }
        work(
            &connection,
            initialized.agent_capabilities,
            &agent_cwd,
            deadline,
        )
    })();
    process.stop();
    match result {
        Err(OneOffError::Acp(AcpError::Gone)) => {
            let detail = process.stderr();
            let text = if detail.is_empty() {
                STOPPED_TEXT.to_owned()
            } else {
                format!("{STOPPED_TEXT}: {detail}")
            };
            Err(OneOffError::Message(text))
        }
        Err(OneOffError::Acp(error)) => Err(OneOffError::Message(error.to_string())),
        other => other,
    }
}

pub(crate) fn offers_with(
    connection: &AcpConnection,
    capabilities: &AgentCapabilities,
    cwd: &Path,
    deadline: Instant,
) -> Result<AcpOffered, OneOffError> {
    if capabilities.session_capabilities.options.is_offered() {
        let wait = left(deadline)?;
        let options = connection
            .options(&SessionOptionsRequest::new(cwd.to_path_buf()))
            .wait_timeout(wait)
            .map_err(refused)?;
        let config_options = options.config_options.unwrap_or_default();
        return Ok(offered(options.modes, None, &config_options));
    }
    let wait = left(deadline)?;
    let started = connection
        .new_session(&NewSessionRequest::new(cwd.to_path_buf()))
        .wait_timeout(wait)
        .map_err(refused)?;
    let started: NewSessionResponse = started;
    Ok(offered(
        started.modes,
        started.models,
        &started.config_options,
    ))
}

pub(crate) fn list_with(
    connection: &AcpConnection,
    capabilities: &AgentCapabilities,
    cwd: &Path,
    deadline: Instant,
) -> Result<AcpSessionList, OneOffError> {
    if !capabilities.session_capabilities.list.is_offered() {
        return Err(OneOffError::Message(CANNOT_LIST_TEXT.to_owned()));
    }
    let mut sessions = Vec::new();
    let mut cursor: Option<String> = None;
    let mut seen: HashSet<String> = HashSet::new();
    for _ in 0..MAX_LIST_PAGES {
        let wait = left(deadline)?;
        let mut request = ListSessionsRequest::new();
        request.cwd = Some(cwd.to_path_buf());
        request.cursor.clone_from(&cursor);
        let response = connection
            .list_sessions(&request)
            .wait_timeout(wait)
            .map_err(refused)?;
        for info in response.sessions {
            if info.cwd != cwd {
                continue;
            }
            let Ok(id) = ResumeId::try_from(info.session_id.0.to_string()) else {
                tracing::debug!("skipped an ACP session whose id is not a resume id");
                continue;
            };
            sessions.push(AcpSession {
                id,
                title: info.title,
                updated_at: info.updated_at,
            });
        }
        let Some(next) = response.next_cursor.filter(|next| !next.is_empty()) else {
            break;
        };
        if cursor.as_deref() == Some(next.as_str()) || !seen.insert(next.clone()) {
            break;
        }
        cursor = Some(next);
    }
    Ok(AcpSessionList {
        sessions,
        can_delete: capabilities.session_capabilities.delete.is_offered(),
        can_open: capabilities.load_session
            || capabilities.session_capabilities.resume.is_offered(),
    })
}

pub(crate) fn status_with(
    connection: &AcpConnection,
    capabilities: &AgentCapabilities,
    deadline: Instant,
) -> Result<crate::harness::acp::AcpAuthInfo, OneOffError> {
    let can_logout = capabilities.auth.logout.is_offered();
    if !capabilities.auth.status.is_offered() {
        return Ok(crate::harness::acp::AcpAuthInfo {
            status: None,
            can_logout,
        });
    }
    let wait = left(deadline)?;
    let response = connection
        .auth_status()
        .wait_timeout(wait)
        .map_err(refused)?;
    Ok(crate::harness::acp::AcpAuthInfo {
        status: Some(crate::harness::acp::auth::response(&response)),
        can_logout,
    })
}

pub(crate) fn logout_with(
    connection: &AcpConnection,
    capabilities: &AgentCapabilities,
    deadline: Instant,
) -> Result<(), OneOffError> {
    if !capabilities.auth.logout.is_offered() {
        return Err(OneOffError::Message(CANNOT_LOGOUT_TEXT.to_owned()));
    }
    let wait = left(deadline)?;
    connection.logout().wait_timeout(wait).map_err(refused)?;
    Ok(())
}

pub(crate) fn delete_with(
    connection: &AcpConnection,
    capabilities: &AgentCapabilities,
    session: &ResumeId,
    deadline: Instant,
) -> Result<(), OneOffError> {
    if !capabilities.session_capabilities.delete.is_offered() {
        return Err(OneOffError::Message(CANNOT_DELETE_TEXT.to_owned()));
    }
    let wait = left(deadline)?;
    let result = connection
        .delete_session(&DeleteSessionRequest::new(SessionId::new(session.as_str())))
        .wait_timeout(wait);
    match result {
        Ok(_) => Ok(()),
        Err(AcpError::Refused(refusal)) if refusal.code == ErrorCode::RESOURCE_NOT_FOUND => Ok(()),
        Err(error) => Err(refused(error)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use agent_client_protocol_schema::v1::SessionOptionsResponse;

    #[test]
    fn an_auth_required_refusal_asks_for_a_sign_in() {
        let error = AcpError::Refused(crate::harness::acp::rpc::RpcError::new(
            ErrorCode::AUTH_REQUIRED,
            "Authentication required",
        ));
        assert!(matches!(refused(error), OneOffError::SignIn));
        let other = AcpError::Refused(crate::harness::acp::rpc::RpcError::new(
            ErrorCode::RESOURCE_NOT_FOUND,
            "missing",
        ));
        assert!(matches!(refused(other), OneOffError::Acp(_)));
    }

    #[test]
    fn session_options_response_feeds_offers() {
        let options = SessionOptionsResponse::default();
        let config_options = options.config_options.unwrap_or_default();
        let listed = offered(options.modes, None, &config_options);
        assert!(listed.models.is_empty() && listed.options.is_empty());
    }
}

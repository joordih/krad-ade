use krad_domain::{AcpAgentStart, AcpOffered, AcpSessionList, ResumeId};
use std::path::Path;
use std::sync::mpsc::channel;
use std::sync::Arc;
use std::time::Duration;

use crate::harness::acp::{
    delete_with, list_with, logout_with, offers_with, status_with, with_agent,
};
use crate::live::control::{LiveEvent, ModelOffer};
use crate::live::error::ChatError;
use crate::live::{new_session_id, LiveConfig};
use crate::live::{BusVars, LiveSession};
use crate::start::{start_chat, ChatBackend};
use crate::transport::process::Runner;

const CATALOG_WAIT: Duration = Duration::from_secs(30);
const ACP_SIGN_IN_TEXT: &str = "sign in to the agent in a chat first, then its models show here";
const ACP_SESSIONS_SIGN_IN_TEXT: &str =
    "sign in to the agent in a chat first, then its earlier sessions show here";
const ACP_STATUS_SIGN_IN_TEXT: &str = "sign in to the agent in a chat first";
const ACP_LOGOUT_SIGN_IN_TEXT: &str = "sign in to the agent in a chat first";

/// # Errors
///
/// Fails when Claude Code cannot be started.
pub fn claude_models(runner: &Runner, cwd: &Path) -> Result<Vec<ModelOffer>, ChatError> {
    let config = LiveConfig {
        runner: runner.clone(),
        model: None,
        cwd: cwd.to_path_buf(),
        system_prompt: None,
        effort: None,
        permission_mode: None,
        bus_vars: BusVars::default(),
        tools_cli: None,
        usage_budget: Arc::default(),
    };
    let (sender, receiver) = channel();
    let chat = start_chat(
        ChatBackend::Claude(config),
        &LiveSession::Start(new_session_id()),
        move |event| {
            if let LiveEvent::Ready(catalog) = event {
                sender.send(catalog.models).unwrap_or_default();
            }
        },
    )?;
    let models = receiver.recv_timeout(CATALOG_WAIT).unwrap_or_default();
    chat.stop();
    Ok(models)
}

/// # Errors
///
/// Fails when the agent cannot be started, asks to sign in or reports an error
/// before it offers its models and options.
#[tracing::instrument(skip_all, fields(agent = %agent.agent.id))]
pub fn acp_offers(
    runner: &Runner,
    cwd: &Path,
    agent: AcpAgentStart,
) -> Result<AcpOffered, ChatError> {
    with_agent(
        runner,
        cwd,
        agent,
        |connection, capabilities, agent_cwd, deadline| {
            offers_with(connection, &capabilities, agent_cwd, deadline)
        },
    )
    .map_err(|error| ChatError::Agent(error.into_text(ACP_SIGN_IN_TEXT)))
}

/// # Errors
///
/// Fails when the agent cannot be started, does not list sessions, asks to sign
/// in or reports an error.
#[tracing::instrument(skip_all, fields(agent = %agent.agent.id))]
pub fn acp_list_sessions(
    runner: &Runner,
    cwd: &Path,
    agent: AcpAgentStart,
) -> Result<AcpSessionList, ChatError> {
    with_agent(
        runner,
        cwd,
        agent,
        |connection, capabilities, agent_cwd, deadline| {
            list_with(connection, &capabilities, agent_cwd, deadline)
        },
    )
    .map_err(|error| ChatError::Agent(error.into_text(ACP_SESSIONS_SIGN_IN_TEXT)))
}

/// # Errors
///
/// Fails when the agent cannot be started, asks to sign in or reports an error.
#[tracing::instrument(skip_all, fields(agent = %agent.agent.id))]
pub fn acp_auth_status(
    runner: &Runner,
    cwd: &Path,
    agent: AcpAgentStart,
) -> Result<crate::harness::acp::AcpAuthInfo, ChatError> {
    with_agent(
        runner,
        cwd,
        agent,
        |connection, capabilities, _, deadline| status_with(connection, &capabilities, deadline),
    )
    .map_err(|error| ChatError::Agent(error.into_text(ACP_STATUS_SIGN_IN_TEXT)))
}

/// # Errors
///
/// Fails when the agent cannot be started, asks to sign in, cannot sign out or
/// reports an error.
#[tracing::instrument(skip_all, fields(agent = %agent.agent.id))]
pub fn acp_logout(
    runner: &Runner,
    cwd: &Path,
    agent: AcpAgentStart,
) -> Result<crate::harness::acp::AcpAuthInfo, ChatError> {
    with_agent(
        runner,
        cwd,
        agent,
        |connection, capabilities, _, deadline| {
            logout_with(connection, &capabilities, deadline)?;
            let status = status_with(connection, &capabilities, deadline)
                .ok()
                .and_then(|info| info.status);
            Ok(crate::harness::acp::AcpAuthInfo {
                status,
                can_logout: capabilities.auth.logout.is_offered(),
            })
        },
    )
    .map_err(|error| ChatError::Agent(error.into_text(ACP_LOGOUT_SIGN_IN_TEXT)))
}

/// # Errors
///
/// Fails when the agent cannot be started, does not delete sessions, asks to
/// sign in or reports an error.
#[tracing::instrument(skip_all, fields(agent = %agent.agent.id))]
pub fn acp_delete_session(
    runner: &Runner,
    cwd: &Path,
    agent: AcpAgentStart,
    session: &ResumeId,
) -> Result<(), ChatError> {
    with_agent(
        runner,
        cwd,
        agent,
        |connection, capabilities, _, deadline| {
            delete_with(connection, &capabilities, session, deadline)
        },
    )
    .map_err(|error| ChatError::Agent(error.into_text(ACP_SESSIONS_SIGN_IN_TEXT)))
}

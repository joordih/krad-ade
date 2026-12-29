use super::acp_support::{
    acp_start, folder, main_name, runtime_with, script, set_var, settings_for, AGENT_ID,
    CONFIG_HOME_VAR, PROCESS_ENV, SESSIONS_SCRIPT, STATE_VAR,
};
use super::chat_support::{chat, Ask as _, ChatFeed, TestResult};
use futures::executor::block_on;
use krad_domain::{AcpAuthState, AgentPreset, EnvironmentData, Host, ModelOffer};
use krad_protocol::{
    AcpAuthListing, Answer, ChatCommand, Command, ErrorCode, EventKind, HarnessSpot, ModelsCommand,
    Reply, Scope,
};
use krad_runtime::RuntimeHandle;
use std::error::Error;
use std::sync::PoisonError;

const AUTH_SCRIPT: &str = "tests/fixtures/fake-harness/acp-auth";
const AUTH_CHAT_SCRIPT: &str = "tests/fixtures/fake-harness/acp-auth-chat";
const KEPT_ADAPTER_ID: &str = "claude-code-acp";
const KEPT_ADAPTER_PROGRAM: &str = "claude-agent-acp";
const KEPT_ADAPTER_BIN: &str = "krad-ade/acp-adapters/claude-code-acp/node_modules/.bin";

fn ask(
    runtime: &RuntimeHandle,
    command: Command,
) -> Result<Result<Answer, String>, Box<dyn Error>> {
    let (reply, answer) = runtime.send_asking(runtime.next_request(), command);
    match block_on(reply)? {
        Reply::Accepted => Ok(Ok(block_on(answer)?)),
        Reply::Refused { message, .. } => Ok(Err(message)),
    }
}

fn agent_id() -> Result<krad_domain::AcpAgentId, Box<dyn Error>> {
    Ok(AGENT_ID.parse()?)
}

fn spot(root: &std::path::Path) -> HarnessSpot {
    HarnessSpot::at(main_name(), Some(root.to_path_buf()))
}

fn auth_command(spot: HarnessSpot, agent: krad_domain::AcpAgentId) -> Command {
    Command::Chat(ChatCommand::AcpAuthStatus { spot, agent })
}

fn logout_command(spot: HarnessSpot, agent: krad_domain::AcpAgentId) -> Command {
    Command::Chat(ChatCommand::AcpLogout { spot, agent })
}

fn environment(root: &std::path::Path) -> EnvironmentData {
    let mut env = EnvironmentData::empty(main_name());
    env.add_group(root.to_path_buf(), None);
    env
}

#[test]
fn auth_status_reads_accounts_and_never_asks_an_agent_without_the_capability() -> TestResult {
    let _process_env = PROCESS_ENV.lock().unwrap_or_else(PoisonError::into_inner);
    let root = folder("acp-auth-status")?;
    let (_, agent) = script(AUTH_SCRIPT)?;
    let runtime = runtime_with(settings_for(agent)?, environment(&root.0), None)?;
    let id = agent_id()?;
    let Ok(Answer::AcpAuth(listing)) = ask(&runtime, auth_command(spot(&root.0), id))? else {
        return Err("expected the sign-in status".into());
    };
    let AcpAuthListing::Read {
        status: Some(status),
        can_logout,
    } = *listing
    else {
        return Err("expected the reported sign-in status".into());
    };
    assert_eq!(status.state, AcpAuthState::Authenticated);
    assert_eq!(status.accounts.len(), 1);
    assert_eq!(status.accounts[0].label, "Claude Max");
    assert!(can_logout);

    let (_, plain) = script(SESSIONS_SCRIPT)?;
    let runtime = runtime_with(settings_for(plain)?, environment(&root.0), None)?;
    let Ok(Answer::AcpAuth(listing)) = ask(&runtime, auth_command(spot(&root.0), id))? else {
        return Err("expected the sign-in status".into());
    };
    assert!(matches!(
        *listing,
        AcpAuthListing::Read {
            status: None,
            can_logout: false
        }
    ));
    Ok(())
}

#[test]
fn logout_refused_failed_and_succeeded_are_reported_and_publish_their_events() -> TestResult {
    let mut process_env = PROCESS_ENV.lock().unwrap_or_else(PoisonError::into_inner);
    let root = folder("acp-auth-logout")?;
    let state = root.0.join("state");
    set_var(&mut process_env, STATE_VAR, &state);
    let (_, agent) = script(AUTH_SCRIPT)?;
    let id = agent_id()?;

    std::fs::write(&state, "refuse")?;
    let runtime = runtime_with(settings_for(agent.clone())?, environment(&root.0), None)?;
    let refused = ask(&runtime, logout_command(spot(&root.0), id))?;
    assert!(matches!(
        refused,
        Ok(Answer::Failed {
            code: ErrorCode::Failed,
            ..
        })
    ));

    std::fs::write(&state, "fail")?;
    let failed = ask(&runtime, logout_command(spot(&root.0), id))?;
    assert!(matches!(
        failed,
        Ok(Answer::Failed { message, .. }) if message.contains("logout broke")
    ));

    for state_after in ["", "stale"] {
        std::fs::write(&state, state_after)?;
        a_sign_out_drops_the_offers(&agent, &root.0, id)?;
    }
    Ok(())
}

fn a_sign_out_drops_the_offers(
    agent: &krad_domain::AcpAgent,
    root: &std::path::Path,
    id: krad_domain::AcpAgentId,
) -> TestResult {
    let runtime = runtime_with(settings_for(agent.clone())?, environment(root), None)?;
    let kept = Command::Models(ModelsCommand::Keep {
        host: Host::Local,
        harness: AgentPreset::Acp(id),
        models: vec![ModelOffer {
            value: "one".to_owned(),
            name: "One".to_owned(),
            ..ModelOffer::default()
        }],
    });
    assert_eq!(
        block_on(runtime.send(runtime.next_request(), kept))?,
        Reply::Accepted
    );
    let mut feed = ChatFeed::follow(&runtime)?;
    let Ok(Answer::Done) = ask(&runtime, logout_command(spot(root), id))? else {
        return Err("logout did not succeed".into());
    };
    let event = feed.until(|event| {
        matches!(
            event,
            EventKind::AcpAuth(shown)
                if shown.agent == id
                    && matches!(
                        &shown.auth,
                        AcpAuthListing::Read {
                            status: Some(_),
                            can_logout: true
                        }
                    )
        )
    })?;
    assert!(matches!(event, EventKind::AcpAuth(_)));
    let snapshot = block_on(runtime.snapshot(Scope::Runtime))?;
    assert!(
        !snapshot
            .models
            .listed
            .iter()
            .any(|listed| listed.harness == AgentPreset::Acp(id)),
        "cached offers survived the sign-out"
    );
    Ok(())
}

#[test]
fn an_installed_adapter_not_used_yet_reads_its_status_without_being_checked() -> TestResult {
    let mut process_env = PROCESS_ENV.lock().unwrap_or_else(PoisonError::into_inner);
    let config = folder("acp-auth-kept")?;
    set_var(&mut process_env, CONFIG_HOME_VAR, &config.0);
    let bin = config.0.join(KEPT_ADAPTER_BIN);
    std::fs::create_dir_all(&bin)?;
    let (path, _) = script(AUTH_SCRIPT)?;
    std::os::unix::fs::symlink(path, bin.join(KEPT_ADAPTER_PROGRAM))?;

    let root = folder("acp-auth-kept-root")?;
    let state = root.0.join("state");
    set_var(&mut process_env, STATE_VAR, &state);
    let runtime = runtime_with(krad_domain::Settings::default(), environment(&root.0), None)?;
    let command = auth_command(spot(&root.0), KEPT_ADAPTER_ID.parse()?);
    let Ok(Answer::AcpAuth(listing)) = ask(&runtime, command)? else {
        return Err("expected the sign-in status".into());
    };
    let AcpAuthListing::Read {
        status: Some(status),
        ..
    } = *listing
    else {
        return Err("expected the reported sign-in status".into());
    };
    assert_eq!(status.accounts[0].label, "Claude Max");
    let snapshot = block_on(runtime.snapshot(Scope::Runtime))?;
    assert_eq!(snapshot.hosts.adapters, Vec::new());
    Ok(())
}

#[test]
fn reading_the_status_of_a_missing_agent_says_it_is_not_installed() -> TestResult {
    let _process_env = PROCESS_ENV.lock().unwrap_or_else(PoisonError::into_inner);
    let root = folder("acp-auth-missing")?;
    let missing = krad_domain::AcpAgent {
        id: "missing-agent".parse()?,
        name: "Missing".to_owned(),
        program: "krad-missing-agent-program".to_owned(),
        args: Vec::new(),
        env: Vec::new(),
        terminal: None,
    };
    let runtime = runtime_with(settings_for(missing)?, environment(&root.0), None)?;
    let id: krad_domain::AcpAgentId = "missing-agent".parse()?;
    let Ok(Answer::AcpAuth(listing)) = ask(&runtime, auth_command(spot(&root.0), id))? else {
        return Err("expected the not-installed status".into());
    };
    assert!(matches!(*listing, AcpAuthListing::NotInstalled));
    Ok(())
}

#[test]
fn a_running_chats_auth_status_is_shown_and_an_update_keeps_it_working() -> TestResult {
    let _process_env = PROCESS_ENV.lock().unwrap_or_else(PoisonError::into_inner);
    let (path, agent) = script(AUTH_CHAT_SCRIPT)?;
    let settings = settings_for(agent.clone())?;
    let runtime = runtime_with(settings, EnvironmentData::empty(main_name()), None)?;
    let mut feed = ChatFeed::follow(&runtime)?;
    let id = chat(1);
    runtime.open_chat(
        id.clone(),
        acp_start(
            path,
            agent,
            std::env::temp_dir(),
            krad_chat::LiveSession::Start(krad_chat::new_session_id()),
        ),
    );
    assert_eq!(
        runtime.send_now(Command::Chat(ChatCommand::Send {
            chat: id.clone(),
            prompt: krad_domain::Prompt::from("hello"),
        }))?,
        Reply::Accepted
    );
    feed.until_chat(&id, |mirror| {
        !mirror.state.working
            && mirror
                .messages
                .iter()
                .any(|message| message.text.contains("pong"))
            && mirror
                .state
                .acp
                .as_ref()
                .and_then(|acp| acp.status.as_ref())
                .is_some_and(|status| status.state == AcpAuthState::Unauthenticated)
    })?;
    let expected = AGENT_ID.parse::<krad_domain::AcpAgentId>()?;
    let shown = |event: &EventKind| {
        matches!(
            event,
            EventKind::AcpAuth(shown)
                if shown.agent == expected
                    && matches!(
                        &shown.auth,
                        AcpAuthListing::Read {
                            status: Some(status),
                            can_logout: true
                        } if status.state == AcpAuthState::Unauthenticated
                    )
        )
    };
    if !feed.saw(shown) {
        feed.until(shown)?;
    }
    Ok(())
}

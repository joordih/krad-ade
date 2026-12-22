use super::acp_support::{
    folder, main_name, runtime_with, script, settings_for, AGENT_ID, PROCESS_ENV,
    SLOW_DELETE_SCRIPT,
};
use super::chat_support::{Ask as _, TestResult};
use futures::executor::block_on;
use krad_domain::{
    AcpAgentId, AgentPreset, EnvironmentData, EnvironmentName, GroupId, LiveSession, NodeEdit,
    NodePlace, TerminalId, TerminalNode,
};
use krad_protocol::{Answer, ChatCommand, Command, ErrorCode, NodeCommand, Reply};
use std::path::Path;
use std::sync::PoisonError;

fn delete_command(root: &Path, session: &str) -> Result<Command, Box<dyn std::error::Error>> {
    Ok(Command::Chat(ChatCommand::DeleteAcpSession {
        environment: main_name(),
        root: root.to_path_buf(),
        agent: AGENT_ID.parse()?,
        session: session.parse()?,
    }))
}

fn open_resume(
    environment: &EnvironmentName,
    group: GroupId,
    id: TerminalId,
    agent: AcpAgentId,
    resume: &str,
) -> Result<Command, Box<dyn std::error::Error>> {
    let mut node: TerminalNode = serde_json::from_value(serde_json::json!({
        "id": id.0,
        "title": "Chat",
        "state": "Idle",
        "kind": "Chat",
        "group": group.0
    }))?;
    node.harness = Some(AgentPreset::Acp(agent));
    node.resume = Some(resume.parse()?);
    Ok(Command::Node(NodeCommand {
        environment: environment.clone(),
        edit: NodeEdit::Open {
            node: Box::new(node),
            place: NodePlace::Tab { anchor: None },
        },
    }))
}

fn assert_busy(reply: &Reply) {
    assert!(
        matches!(
            reply,
            Reply::Refused {
                code: ErrorCode::Busy,
                ..
            }
        ),
        "{reply:?}"
    );
}

fn assert_busy_with(reply: Reply, needle: &str) {
    match reply {
        Reply::Refused {
            code: ErrorCode::Busy,
            message,
        } => assert!(message.contains(needle), "{message}"),
        other => unreachable!("expected a busy refusal, got {other:?}"),
    }
}

#[test]
fn a_deleting_session_refuses_opening_and_another_delete_until_it_finishes() -> TestResult {
    let _process_env = PROCESS_ENV.lock().unwrap_or_else(PoisonError::into_inner);
    let root = folder("acp-slow-delete")?;
    let (_, agent) = script(SLOW_DELETE_SCRIPT)?;
    let mut env = EnvironmentData::empty(main_name());
    let group = env.add_group(root.0.clone(), None);
    let runtime = runtime_with(settings_for(agent.clone())?, env, None)?;
    let (reply, answer) = runtime.send_asking(
        runtime.next_request(),
        delete_command(&root.0, "sess_free")?,
    );
    assert_eq!(block_on(reply)?, Reply::Accepted);
    assert_busy(&runtime.send_now(open_resume(
        &main_name(),
        group,
        TerminalId(1),
        agent.id,
        "sess_free",
    )?)?);
    assert_busy(&runtime.send_now(delete_command(&root.0, "sess_free")?)?);
    let answer = block_on(answer)?;
    assert!(matches!(answer, Answer::Done), "{answer:?}");
    assert_eq!(
        runtime.send_now(open_resume(
            &main_name(),
            group,
            TerminalId(1),
            agent.id,
            "sess_free",
        )?)?,
        Reply::Accepted
    );
    assert_busy_with(
        runtime.send_now(open_resume(
            &main_name(),
            group,
            TerminalId(2),
            agent.id,
            "sess_free",
        )?)?,
        "already uses",
    );
    assert_busy_with(
        runtime.send_now(delete_command(&root.0, "sess_free")?)?,
        "still uses",
    );
    Ok(())
}

#[test]
fn a_failed_delete_frees_its_reservation() -> TestResult {
    let _process_env = PROCESS_ENV.lock().unwrap_or_else(PoisonError::into_inner);
    let root = folder("acp-slow-delete-fail")?;
    let (_, agent) = script(SLOW_DELETE_SCRIPT)?;
    let mut env = EnvironmentData::empty(main_name());
    let group = env.add_group(root.0.clone(), None);
    let runtime = runtime_with(settings_for(agent.clone())?, env, None)?;
    let (reply, answer) = runtime.send_asking(
        runtime.next_request(),
        delete_command(&root.0, "sess_fail")?,
    );
    assert_eq!(block_on(reply)?, Reply::Accepted);
    assert_busy(&runtime.send_now(open_resume(
        &main_name(),
        group,
        TerminalId(1),
        agent.id,
        "sess_fail",
    )?)?);
    let answer = block_on(answer)?;
    assert!(matches!(answer, Answer::Failed { .. }), "{answer:?}");
    assert_eq!(
        runtime.send_now(open_resume(
            &main_name(),
            group,
            TerminalId(1),
            agent.id,
            "sess_fail",
        )?)?,
        Reply::Accepted
    );
    Ok(())
}

fn chat_open_resume(
    id: TerminalId,
    agent: AcpAgentId,
    resume: &str,
) -> Result<Command, Box<dyn std::error::Error>> {
    Ok(chat_open(id, agent, LiveSession::Resume(resume.parse()?)))
}

fn chat_open_fork(
    id: TerminalId,
    agent: AcpAgentId,
    source: &str,
) -> Result<Command, Box<dyn std::error::Error>> {
    Ok(chat_open(id, agent, LiveSession::Fork(source.parse()?)))
}

fn chat_open(id: TerminalId, agent: AcpAgentId, session: LiveSession) -> Command {
    Command::Chat(ChatCommand::Open {
        chat: krad_protocol::AgentRef {
            environment: main_name(),
            terminal: id,
        },
        start: Box::new(krad_protocol::ChatOpen {
            harness: AgentPreset::Acp(agent),
            model: None,
            effort: None,
            permission_mode: None,
            mcp_servers: None,
            acp: krad_domain::AcpWanted::default(),
            session,
            messages: Vec::new(),
            notices: Vec::new(),
        }),
    })
}

#[test]
fn chat_open_refuses_a_deleting_or_owned_resume_and_lets_its_owner_rejoin() -> TestResult {
    let _process_env = PROCESS_ENV.lock().unwrap_or_else(PoisonError::into_inner);
    let root = folder("acp-chat-open-resume")?;
    let (_, agent) = script(SLOW_DELETE_SCRIPT)?;
    let mut env = EnvironmentData::empty(main_name());
    let group = env.add_group(root.0.clone(), None);
    let runtime = runtime_with(settings_for(agent.clone())?, env, None)?;
    let (reply, answer) = runtime.send_asking(
        runtime.next_request(),
        delete_command(&root.0, "sess_free")?,
    );
    assert_eq!(block_on(reply)?, Reply::Accepted);
    assert_busy_with(
        runtime.send_now(chat_open_resume(TerminalId(1), agent.id, "sess_free")?)?,
        "deleted",
    );
    assert_busy_with(
        runtime.send_now(chat_open_fork(TerminalId(3), agent.id, "sess_free")?)?,
        "deleted",
    );
    let answer = block_on(answer)?;
    assert!(matches!(answer, Answer::Done), "{answer:?}");
    assert_eq!(
        runtime.send_now(open_resume(
            &main_name(),
            group,
            TerminalId(1),
            agent.id,
            "sess_free",
        )?)?,
        Reply::Accepted
    );
    assert_eq!(
        runtime.send_now(chat_open_resume(TerminalId(1), agent.id, "sess_free")?)?,
        Reply::Accepted
    );
    assert_busy_with(
        runtime.send_now(chat_open_resume(TerminalId(2), agent.id, "sess_free")?)?,
        "already uses",
    );
    assert_eq!(
        runtime.send_now(chat_open_fork(TerminalId(3), agent.id, "sess_free")?)?,
        Reply::Accepted
    );
    Ok(())
}

#[test]
fn a_different_agent_or_harness_can_use_the_same_resume_id() -> TestResult {
    let _process_env = PROCESS_ENV.lock().unwrap_or_else(PoisonError::into_inner);
    let root = folder("acp-agent-scope")?;
    let (_, agent) = script(SLOW_DELETE_SCRIPT)?;
    let other_agent: AcpAgentId = "other-agent".parse()?;
    let mut env = EnvironmentData::empty(main_name());
    let group = env.add_group(root.0.clone(), None);
    let runtime = runtime_with(settings_for(agent.clone())?, env, None)?;
    let (reply, answer) = runtime.send_asking(
        runtime.next_request(),
        delete_command(&root.0, "sess_free")?,
    );
    assert_eq!(block_on(reply)?, Reply::Accepted);
    assert_eq!(
        runtime.send_now(open_resume(
            &main_name(),
            group,
            TerminalId(2),
            other_agent,
            "sess_free",
        )?)?,
        Reply::Accepted
    );
    let mut claude_node: TerminalNode = serde_json::from_value(serde_json::json!({
        "id": 3,
        "title": "Claude",
        "state": "Idle",
        "kind": "Chat",
        "group": group.0
    }))?;
    claude_node.harness = Some(AgentPreset::ClaudeCode);
    claude_node.resume = Some("sess_free".parse()?);
    assert_eq!(
        runtime.send_now(Command::Node(NodeCommand {
            environment: main_name(),
            edit: NodeEdit::Open {
                node: Box::new(claude_node),
                place: NodePlace::Tab { anchor: None },
            },
        }))?,
        Reply::Accepted
    );
    let answer = block_on(answer)?;
    assert!(matches!(answer, Answer::Done), "{answer:?}");
    Ok(())
}

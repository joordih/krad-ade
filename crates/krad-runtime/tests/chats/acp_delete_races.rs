use super::acp_support::{
    folder, main_name, runtime_with, script, settings_for, AGENT_ID, SERIAL, SLOW_DELETE_SCRIPT,
};
use super::chat_support::{Ask as _, TestResult};
use futures::executor::block_on;
use krad_domain::{
    AcpAgentId, AgentPreset, EnvironmentData, EnvironmentName, GroupId, NodeEdit, NodePlace,
    TerminalId, TerminalNode,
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
    let _guard = SERIAL.lock().unwrap_or_else(PoisonError::into_inner);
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
    let _guard = SERIAL.lock().unwrap_or_else(PoisonError::into_inner);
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

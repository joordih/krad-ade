use super::acp_support::{
    folder, main_name, resume, runtime_with, script, settings_for, AGENT_ID, PROCESS_ENV,
    SESSIONS_SCRIPT,
};
use super::chat_support::TestResult;
use futures::executor::block_on;
use krad_domain::{
    AgentPreset, ArchivedChat, ChatChoice, ChatHome, EnvironmentData, LooseChat, TerminalId,
    TerminalNode,
};
use krad_protocol::{Answer, ChatCommand, Command, ErrorCode, Reply};
use krad_runtime::{OwnRunner, RuntimeHandle};
use std::error::Error;
use std::path::PathBuf;
use std::sync::PoisonError;
use std::time::SystemTime;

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

#[test]
fn agent_sessions_are_listed_by_folder_and_deleted() -> TestResult {
    let _process_env = PROCESS_ENV.lock().unwrap_or_else(PoisonError::into_inner);
    let root = folder("acp-sessions")?;
    let (_, agent) = script(SESSIONS_SCRIPT)?;
    let mut env = EnvironmentData::empty(main_name());
    env.add_group(root.0.clone(), None);
    let runtime = runtime_with(settings_for(agent)?, env, None)?;
    let list = Command::Chat(ChatCommand::AcpSessions {
        environment: main_name(),
        root: root.0.clone(),
        agent: AGENT_ID.parse()?,
    });
    let Ok(Answer::AcpSessions(listed)) = ask(&runtime, list)? else {
        return Err("expected the listed sessions".into());
    };
    let ids: Vec<&str> = listed
        .sessions
        .iter()
        .map(|session| session.id.as_str())
        .collect();
    assert_eq!(ids, ["sess_used", "sess_free"]);
    assert_eq!(listed.sessions[1].title.as_deref(), Some("Free session"));
    assert_eq!(
        listed.sessions[1].updated_at.as_deref(),
        Some("2025-10-29T14:22:15Z")
    );
    assert!(listed.can_delete && listed.can_open);
    let delete = |session: &str| {
        Command::Chat(ChatCommand::DeleteAcpSession {
            environment: main_name(),
            root: root.0.clone(),
            agent: AGENT_ID
                .parse()
                .unwrap_or_else(|_| unreachable!("a valid agent id")),
            session: resume(session).unwrap_or_else(|_| unreachable!("a valid resume id")),
        })
    };
    assert_eq!(ask(&runtime, delete("sess_free"))?, Ok(Answer::Done));
    assert_eq!(ask(&runtime, delete("sess_missing"))?, Ok(Answer::Done));
    Ok(())
}

#[test]
fn deleting_a_session_used_by_a_krad_chat_is_refused() -> TestResult {
    let _process_env = PROCESS_ENV.lock().unwrap_or_else(PoisonError::into_inner);
    let root = folder("acp-sessions-used")?;
    let (_, agent) = script(SESSIONS_SCRIPT)?;
    let mut env = EnvironmentData::empty(main_name());
    let group = env.add_group(root.0.clone(), None);
    let mut node: TerminalNode = serde_json::from_value(serde_json::json!({
        "id": 1,
        "title": "Chat",
        "state": "Idle",
        "kind": "Chat",
        "resume": "sess_used"
    }))?;
    node.harness = Some(AgentPreset::Acp(agent.id));
    env.nodes.push(node);
    env.archive.chats.push(LooseChat {
        group,
        home: ChatHome::Gone,
        session_name: "Old".to_owned(),
        closed: SystemTime::now(),
        chat: ArchivedChat {
            terminal: TerminalId(2),
            title: "Old chat".to_owned(),
            harness: AgentPreset::Acp(agent.id),
            resume: resume("sess_free")?,
            choice: ChatChoice::default(),
            bookmarks: krad_domain::ChatBookmarks::default(),
            checkpoints: krad_domain::ChatCheckpoints::default(),
        },
    });
    let runtime = runtime_with(settings_for(agent)?, env, None)?;
    for session in ["sess_used", "sess_free"] {
        let command = Command::Chat(ChatCommand::DeleteAcpSession {
            environment: main_name(),
            root: root.0.clone(),
            agent: AGENT_ID.parse()?,
            session: resume(session)?,
        });
        let reply = block_on(runtime.send(runtime.next_request(), command))?;
        assert!(
            matches!(
                reply,
                Reply::Refused {
                    code: ErrorCode::Busy,
                    ..
                }
            ),
            "{session}: {reply:?}"
        );
    }
    Ok(())
}

#[test]
fn a_cloud_environment_refuses_agent_sessions() -> TestResult {
    let _process_env = PROCESS_ENV.lock().unwrap_or_else(PoisonError::into_inner);
    let root = folder("acp-sessions-cloud")?;
    let (_, agent) = script(SESSIONS_SCRIPT)?;
    let mut env = EnvironmentData::empty(main_name());
    env.add_group(root.0.clone(), None);
    let pairing = krad_domain::Pairing {
        install: "0123456789abcdef"
            .parse()
            .map_err(|_| "a valid install id")?,
        token: "00112233445566778899aabbccddeeff"
            .parse()
            .map_err(|_| "a valid pairing token")?,
    };
    let own = OwnRunner {
        cli: PathBuf::from("/bin/true"),
        pairing,
        environment: main_name(),
    };
    let runtime = runtime_with(settings_for(agent)?, env, Some(own))?;
    let command = Command::Chat(ChatCommand::AcpSessions {
        environment: main_name(),
        root: root.0.clone(),
        agent: AGENT_ID.parse()?,
    });
    let reply = block_on(runtime.send(runtime.next_request(), command))?;
    assert!(matches!(
        reply,
        Reply::Refused {
            code: ErrorCode::Unsupported,
            ..
        }
    ));
    Ok(())
}

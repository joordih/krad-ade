use super::acp_support::{
    folder, main_name, runtime_with, script, set_var, settings_for, snapshot_node, CONFIG_HOME_VAR,
    PROCESS_ENV, WAIT,
};
use super::chat_support::{chat, Ask as _, ChatFeed, TestResult};
use krad_chat::{new_session_id, LiveSession};
use krad_domain::{
    AcpModeId, AgentPreset, ChatChoice, EnvironmentData, EnvironmentEdit, GroupActivation, GroupId,
    NodeEdit, NodeField, PermissionMode, Prompt, TerminalGroup,
};
use krad_protocol::{AgentRef, ChatCommand, Command, Reply};
use krad_runtime::{ChatBrief, ChatStart, RuntimeHandle};
use std::sync::PoisonError;
use std::time::{Duration, Instant};

const SCRIPT: &str = "tests/fixtures/fake-harness/acp-modes";
const POLL: Duration = Duration::from_millis(20);
const LAST_PROMPT: &str = "Answer and leave";

fn answers(
    runtime: &RuntimeHandle,
    feed: &mut ChatFeed,
    id: &AgentRef,
    prompt: &str,
    answer: &str,
) -> TestResult {
    let before = feed.mirror(id).map_or(0, |mirror| mirror.messages.len());
    let send = ChatCommand::Send {
        chat: id.clone(),
        prompt: Prompt::from(prompt),
    };
    assert_eq!(runtime.send_now(Command::Chat(send))?, Reply::Accepted);
    feed.until_chat(id, |mirror| {
        !mirror.state.working
            && mirror.messages.len() > before
            && mirror
                .messages
                .last()
                .is_some_and(|last| last.text == answer)
    })?;
    Ok(())
}

#[test]
fn an_acp_chat_follows_its_permission_and_keeps_its_mode_when_it_starts_again() -> TestResult {
    let mut process_env = PROCESS_ENV.lock().unwrap_or_else(PoisonError::into_inner);
    let config = folder("acp-modes-config")?;
    set_var(&mut process_env, CONFIG_HOME_VAR, &config.0);
    let (_, agent) = script(SCRIPT)?;
    let harness = AgentPreset::Acp(agent.id);
    let mut env = EnvironmentData::empty(main_name());
    let group = GroupId(1);
    env.groups = vec![TerminalGroup {
        id: group,
        name: "work".to_owned(),
        root: config.0.clone(),
        worktree: None,
        activation: GroupActivation::default(),
    }];
    env.nodes = vec![serde_json::from_value(serde_json::json!({
        "id": 1, "title": "chat", "state": "Idle", "group": group.0, "choice": {"mode": "plan"},
    }))?];
    let runtime = runtime_with(settings_for(agent)?, env, None)?;
    let mut feed = ChatFeed::follow(&runtime)?;
    let id = chat(1);
    runtime.open_chat(
        id.clone(),
        ChatStart {
            harness,
            brief: ChatBrief::default(),
            prepared: None,
            session: LiveSession::Start(new_session_id()),
            messages: Vec::new(),
            queued: Vec::new(),
            notices: Vec::new(),
        },
    );
    let permission = |mode| {
        Command::Chat(ChatCommand::SetPermissionMode {
            chat: id.clone(),
            mode,
        })
    };
    assert_eq!(
        runtime.send_now(permission(PermissionMode::Plan))?,
        Reply::Accepted
    );
    answers(&runtime, &mut feed, &id, "First", "pong in plan mode")?;
    let choose = Command::Chat(ChatCommand::SetAcpMode {
        chat: id.clone(),
        mode: AcpModeId("auto".to_owned()),
    });
    assert_eq!(runtime.send_now(choose)?, Reply::Accepted);
    let saved = || -> Result<Option<AcpModeId>, Box<dyn std::error::Error>> {
        Ok(snapshot_node(&runtime, &main_name(), id.terminal)?
            .and_then(|node| node.choice.agent_mode))
    };
    answers(&runtime, &mut feed, &id, LAST_PROMPT, "pong in auto mode")?;
    feed.until_chat(&id, |mirror| {
        !mirror.state.alive && mirror.state.permission_mode == Some(PermissionMode::Auto)
    })?;
    assert_eq!(saved()?, Some(AcpModeId("auto".to_owned())));
    answers(&runtime, &mut feed, &id, "Again", "pong in auto mode")?;
    let locked = AcpModeId("locked".to_owned());
    let refused = Command::Chat(ChatCommand::SetAcpMode {
        chat: id.clone(),
        mode: locked.clone(),
    });
    assert_eq!(runtime.send_now(refused)?, Reply::Accepted);
    let edit = NodeEdit::Set {
        terminal: id.terminal,
        field: NodeField::Choice(ChatChoice {
            agent_mode: Some(locked),
            ..ChatChoice::default()
        }),
    };
    let edit = Command::from((main_name(), EnvironmentEdit::from(edit)));
    assert_eq!(runtime.send_now(edit.clone())?, Reply::Accepted);
    let auto = Some(AcpModeId("auto".to_owned()));
    let deadline = Instant::now() + WAIT;
    while saved()? != auto {
        assert!(Instant::now() < deadline, "the refused mode stayed saved");
        std::thread::sleep(POLL);
    }
    assert_eq!(runtime.send_now(edit)?, Reply::Accepted);
    assert_eq!(saved()?, auto);
    Ok(())
}

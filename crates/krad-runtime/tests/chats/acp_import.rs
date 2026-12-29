use super::acp_support::{
    acp_start, folder, main_name, resume, runtime_with, script, set_var, settings_for,
    snapshot_node, wait_for_title, CONFIG_HOME_VAR, LOG_VAR, PROCESS_ENV, REPLAY_SCRIPT,
    TITLE_SCRIPT, WAIT,
};
use super::chat_support::{chat, Ask as _, ChatFeed, TestResult};
use krad_chat::{new_session_id, LiveSession};
use krad_domain::{AgentPreset, EnvironmentData, NodeEdit, NodeField, TerminalId, TerminalNode};
use krad_protocol::{ChatCommand, Command, EventKind, NodeCommand, Reply};
use std::sync::PoisonError;
use std::time::{Duration, Instant};

#[test]
fn an_imported_session_shows_its_history_once_and_uses_the_transcript_after() -> TestResult {
    let mut process_env = PROCESS_ENV.lock().unwrap_or_else(PoisonError::into_inner);
    let config = folder("acp-replay-config")?;
    let log = config.0.join("requests.log");
    set_var(&mut process_env, CONFIG_HOME_VAR, &config.0);
    set_var(&mut process_env, LOG_VAR, &log);
    let (script_path, agent) = script(REPLAY_SCRIPT)?;
    let agent_id = agent.id;
    let runtime = runtime_with(
        settings_for(agent.clone())?,
        EnvironmentData::empty(main_name()),
        None,
    )?;
    let mut feed = ChatFeed::follow(&runtime)?;
    let id = chat(1);
    let session = LiveSession::Resume(resume("sess_replay")?);
    runtime.open_chat(
        id.clone(),
        acp_start(
            script_path.clone(),
            agent.clone(),
            config.0.clone(),
            session,
        ),
    );
    feed.until_chat(&id, |mirror| {
        mirror.messages.len() == 2
            && mirror.messages[0].text == "Old question"
            && mirror.messages[1].text == "Old answer"
            && !mirror.messages[1].running
    })?;
    let file = krad_store::acp_transcript_file(&id.environment, id.terminal)
        .ok_or("the transcript path is known")?;
    let deadline = Instant::now() + WAIT;
    loop {
        let kept = krad_store::read_acp_transcript(&file).unwrap_or_default();
        if kept.len() >= 2 {
            break;
        }
        if Instant::now() >= deadline {
            return Err("the imported history was not kept in the transcript".into());
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    let closing = Command::Chat(ChatCommand::Close { chat: id.clone() });
    assert_eq!(runtime.send_now(closing)?, Reply::Accepted);
    feed.until(|event| matches!(event, EventKind::ChatClosed { .. }))?;
    let requests = std::fs::read_to_string(&log)?;
    assert!(
        requests.contains(r#""method":"session/load""#),
        "{requests}"
    );
    assert!(
        !requests.contains(r#""method":"session/resume""#),
        "{requests}"
    );
    runtime.open_chat(
        id.clone(),
        acp_start(
            script_path,
            agent,
            config.0.clone(),
            LiveSession::Resume(resume("sess_replay")?),
        ),
    );
    feed.until_chat(&id, |mirror| {
        mirror.messages.len() == 2
            && mirror.messages[0].text == "Old question"
            && mirror.messages[1].text == "Old answer"
            && !mirror.messages[1].running
    })?;
    runtime.send_now(Command::Chat(ChatCommand::Send {
        chat: id.clone(),
        prompt: krad_domain::Prompt::from("go on"),
    }))?;
    feed.until_chat(&id, |mirror| {
        mirror.messages.len() == 4 && !mirror.messages[3].running
    })?;
    let reopened = std::fs::read_to_string(&log)?;
    assert_eq!(
        reopened.matches(r#""method":"session/load""#).count(),
        1,
        "{reopened}"
    );
    assert!(
        reopened.contains(r#""method":"session/resume""#),
        "{reopened}"
    );
    let _ = agent_id;
    Ok(())
}

#[test]
fn a_user_rename_reaches_the_agent_and_keeps_the_latest_title() -> TestResult {
    let mut process_env = PROCESS_ENV.lock().unwrap_or_else(PoisonError::into_inner);
    let root = folder("acp-title")?;
    let log = root.0.join("requests.log");
    set_var(&mut process_env, LOG_VAR, &log);
    let (script_path, agent) = script(TITLE_SCRIPT)?;
    let harness = AgentPreset::Acp(agent.id);
    let mut env = EnvironmentData::empty(main_name());
    let group = env.add_group(root.0.clone(), None);
    let mut node: TerminalNode = serde_json::from_value(serde_json::json!({
        "id": 1,
        "title": "New chat · 1",
        "state": "Idle",
        "kind": "Chat",
        "group": group.as_u64()
    }))?;
    node.harness = Some(harness);
    env.nodes.push(node);
    let other: TerminalNode = serde_json::from_value(serde_json::json!({
        "id": 2,
        "title": "Other",
        "state": "Idle",
        "kind": "Chat"
    }))?;
    env.nodes.push(other);
    let runtime = runtime_with(settings_for(agent.clone())?, env, None)?;
    let mut feed = ChatFeed::follow(&runtime)?;
    let id = chat(1);
    runtime.open_chat(
        id.clone(),
        acp_start(
            script_path,
            agent,
            root.0.clone(),
            LiveSession::Start(new_session_id()),
        ),
    );
    runtime.send_now(Command::Chat(ChatCommand::Send {
        chat: id.clone(),
        prompt: krad_domain::Prompt::from("hello"),
    }))?;
    feed.until_chat(&id, |mirror| {
        mirror.state.alive && mirror.state.resume.is_some()
    })?;
    wait_for_title(&runtime, TerminalId(1), "Agent title")?;
    let before = std::fs::read_to_string(&log)?;
    assert!(
        !before.contains(r#""method":"session/set_title""#),
        "an agent title was echoed back: {before}"
    );
    let rename = |terminal: TerminalId, title: &str| {
        Command::Node(NodeCommand {
            environment: main_name(),
            edit: NodeEdit::Set {
                terminal,
                field: NodeField::Title(title.to_owned()),
            },
        })
    };
    assert_eq!(
        runtime.send_now(rename(TerminalId(1), "First"))?,
        Reply::Accepted
    );
    assert_eq!(
        runtime.send_now(rename(TerminalId(1), "Second"))?,
        Reply::Accepted
    );
    wait_for_title(&runtime, TerminalId(1), "Second stored")?;
    let after = std::fs::read_to_string(&log)?;
    assert!(after.contains(r#""title":"First""#), "{after}");
    assert!(after.contains(r#""title":"Second""#), "{after}");
    assert_eq!(
        runtime.send_now(rename(TerminalId(1), "Refuse"))?,
        Reply::Accepted
    );
    std::thread::sleep(Duration::from_millis(200));
    let refused = snapshot_node(&runtime, &main_name(), TerminalId(1))?
        .ok_or("the chat node is still there")?;
    assert_eq!(refused.title, "Refuse");
    let summary = runtime.chat_snapshot(&id)?;
    assert_eq!(summary.state.problem, None);
    assert!(summary
        .tail
        .messages
        .iter()
        .all(|message| message.error.is_none()));
    let sends = std::fs::read_to_string(&log)?
        .matches(r#""method":"session/set_title""#)
        .count();
    assert_eq!(
        runtime.send_now(rename(TerminalId(2), "Nobody"))?,
        Reply::Accepted
    );
    std::thread::sleep(Duration::from_millis(100));
    assert_eq!(
        std::fs::read_to_string(&log)?
            .matches(r#""method":"session/set_title""#)
            .count(),
        sends
    );
    Ok(())
}

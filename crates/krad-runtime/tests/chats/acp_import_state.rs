use super::acp_support::{
    acp_start, folder, main_name, resume, runtime_with, script, set_var, settings_for,
    wait_for_log, CONFIG_HOME_VAR, EMPTY_SCRIPT, LOG_VAR, PROCESS_ENV, REPLAY_SCRIPT, WAIT,
};
use super::chat_support::{chat, Ask as _, ChatFeed, TestResult};
use krad_chat::{new_session_id, LiveSession};
use krad_domain::{EnvironmentData, Prompt};
use krad_protocol::{ChatCommand, Command, EventKind, Reply};
use std::sync::PoisonError;
use std::time::{Duration, Instant};

fn send(id: &krad_protocol::AgentRef, text: &str) -> Command {
    Command::Chat(ChatCommand::Send {
        chat: id.clone(),
        prompt: Prompt::from(text),
    })
}

fn wait_for_file(path: &std::path::Path) -> Result<(), Box<dyn std::error::Error>> {
    let deadline = Instant::now() + WAIT;
    loop {
        if path.exists() {
            return Ok(());
        }
        if Instant::now() >= deadline {
            return Err("the transcript was never written".into());
        }
        std::thread::sleep(Duration::from_millis(20));
    }
}

#[test]
fn a_new_chat_keeps_its_next_message_queued_until_the_turn_ends() -> TestResult {
    let mut process_env = PROCESS_ENV.lock().unwrap_or_else(PoisonError::into_inner);
    let config = folder("acp-queue-config")?;
    let log = config.0.join("requests.log");
    set_var(&mut process_env, CONFIG_HOME_VAR, &config.0);
    set_var(&mut process_env, LOG_VAR, &log);
    let (script_path, agent) = script(super::acp_support::QUEUE_SCRIPT)?;
    let runtime = runtime_with(
        settings_for(agent.clone())?,
        EnvironmentData::empty(main_name()),
        None,
    )?;
    let mut feed = ChatFeed::follow(&runtime)?;
    let id = chat(1);
    runtime.open_chat(
        id.clone(),
        acp_start(
            script_path,
            agent,
            config.0.clone(),
            LiveSession::Start(new_session_id()),
        ),
    );
    assert_eq!(runtime.send_now(send(&id, "one"))?, Reply::Accepted);
    feed.until_chat(&id, |mirror| {
        mirror.state.working && mirror.state.resume.is_some()
    })?;
    assert_eq!(runtime.send_now(send(&id, "two"))?, Reply::Accepted);
    std::thread::sleep(Duration::from_millis(200));
    let summary = runtime.chat_snapshot(&id)?;
    assert_eq!(summary.state.queued.len(), 1, "{:?}", summary.state.queued);
    assert_eq!(summary.state.queued[0].text, "two");
    assert!(summary
        .tail
        .messages
        .iter()
        .all(|message| message.text != "two"));
    feed.until_chat(&id, |mirror| {
        mirror.messages.len() == 4
            && mirror.messages[1].text == "first answer"
            && mirror.messages[3].text == "second answer"
            && !mirror.state.working
    })?;
    let requests = std::fs::read_to_string(&log)?;
    assert_eq!(
        requests.matches(r#""method":"session/prompt""#).count(),
        2,
        "{requests}"
    );
    Ok(())
}

#[test]
fn an_existing_empty_transcript_is_not_imported_again() -> TestResult {
    let mut process_env = PROCESS_ENV.lock().unwrap_or_else(PoisonError::into_inner);
    let config = folder("acp-empty-transcript-config")?;
    let log = config.0.join("requests.log");
    set_var(&mut process_env, CONFIG_HOME_VAR, &config.0);
    set_var(&mut process_env, LOG_VAR, &log);
    let (script_path, agent) = script(REPLAY_SCRIPT)?;
    let runtime = runtime_with(
        settings_for(agent.clone())?,
        EnvironmentData::empty(main_name()),
        None,
    )?;
    let mut feed = ChatFeed::follow(&runtime)?;
    let id = chat(1);
    let file = krad_store::acp_transcript_file(&id.environment, id.terminal)
        .ok_or("the transcript path is known")?;
    if let Some(parent) = file.parent() {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::write(&file, "")?;
    runtime.open_chat(
        id.clone(),
        acp_start(
            script_path,
            agent,
            config.0.clone(),
            LiveSession::Resume(resume("sess_replay")?),
        ),
    );
    feed.until(|event| matches!(event, EventKind::ChatOpened { chat, .. } if chat == &id))?;
    assert_eq!(
        runtime.send_now(Command::Chat(ChatCommand::Send {
            chat: id.clone(),
            prompt: krad_domain::Prompt::from("check"),
        }))?,
        Reply::Accepted
    );
    feed.until_chat(&id, |mirror| {
        mirror.messages.len() == 2 && !mirror.messages[1].running && !mirror.state.working
    })?;
    let requests = std::fs::read_to_string(&log)?;
    assert!(
        requests.contains(r#""method":"session/resume""#),
        "{requests}"
    );
    assert!(
        !requests.contains(r#""method":"session/load""#),
        "{requests}"
    );
    let deadline = Instant::now() + WAIT;
    let kept = loop {
        let kept = krad_store::read_acp_transcript(&file).unwrap_or_default();
        if kept.iter().any(
            |entry| matches!(entry, krad_domain::ChatEntry::User { text, .. } if text == "check"),
        ) {
            break kept;
        }
        if Instant::now() >= deadline {
            return Err(format!("the new turn never reached the transcript: {kept:?}").into());
        }
        std::thread::sleep(Duration::from_millis(20));
    };
    assert!(
        kept.iter().any(
            |entry| matches!(entry, krad_domain::ChatEntry::User { text, .. } if text == "check")
        ),
        "{kept:?}"
    );
    assert_eq!(runtime.chat_snapshot(&id)?.tail.messages.len(), 2);
    Ok(())
}

#[test]
fn an_import_with_no_replayed_entries_commits_an_empty_transcript() -> TestResult {
    let mut process_env = PROCESS_ENV.lock().unwrap_or_else(PoisonError::into_inner);
    let config = folder("acp-empty-import-config")?;
    let log = config.0.join("requests.log");
    set_var(&mut process_env, CONFIG_HOME_VAR, &config.0);
    set_var(&mut process_env, LOG_VAR, &log);
    let (script_path, agent) = script(EMPTY_SCRIPT)?;
    let runtime = runtime_with(
        settings_for(agent.clone())?,
        EnvironmentData::empty(main_name()),
        None,
    )?;
    let mut feed = ChatFeed::follow(&runtime)?;
    let id = chat(1);
    let file = krad_store::acp_transcript_file(&id.environment, id.terminal)
        .ok_or("the transcript path is known")?;
    runtime.open_chat(
        id.clone(),
        acp_start(
            script_path.clone(),
            agent.clone(),
            config.0.clone(),
            LiveSession::Resume(resume("sess_empty")?),
        ),
    );
    wait_for_log(&log, r#""method":"session/load""#)?;
    wait_for_file(&file)?;
    assert_eq!(krad_store::read_acp_transcript(&file)?, Vec::new());
    assert_eq!(
        runtime.send_now(Command::Chat(ChatCommand::Close { chat: id.clone() }))?,
        Reply::Accepted
    );
    feed.until(|event| matches!(event, EventKind::ChatClosed { .. }))?;
    runtime.open_chat(
        id.clone(),
        acp_start(
            script_path,
            agent,
            config.0.clone(),
            LiveSession::Resume(resume("sess_empty")?),
        ),
    );
    feed.until(|event| matches!(event, EventKind::ChatOpened { chat, .. } if chat == &id))?;
    std::thread::sleep(Duration::from_millis(300));
    let requests = std::fs::read_to_string(&log)?;
    assert_eq!(
        requests.matches(r#""method":"session/load""#).count(),
        1,
        "{requests}"
    );
    Ok(())
}

#[test]
fn an_unreadable_transcript_is_reported_and_not_imported() -> TestResult {
    let mut process_env = PROCESS_ENV.lock().unwrap_or_else(PoisonError::into_inner);
    let config = folder("acp-unreadable-transcript-config")?;
    let log = config.0.join("requests.log");
    set_var(&mut process_env, CONFIG_HOME_VAR, &config.0);
    set_var(&mut process_env, LOG_VAR, &log);
    let (script_path, agent) = script(REPLAY_SCRIPT)?;
    let runtime = runtime_with(
        settings_for(agent.clone())?,
        EnvironmentData::empty(main_name()),
        None,
    )?;
    let mut feed = ChatFeed::follow(&runtime)?;
    let id = chat(1);
    let file = krad_store::acp_transcript_file(&id.environment, id.terminal)
        .ok_or("the transcript path is known")?;
    std::fs::create_dir_all(&file)?;
    runtime.open_chat(
        id.clone(),
        acp_start(
            script_path,
            agent,
            config.0.clone(),
            LiveSession::Resume(resume("sess_replay")?),
        ),
    );
    feed.until_chat(&id, |mirror| mirror.state.problem.is_some())?;
    std::thread::sleep(Duration::from_millis(300));
    let requests = std::fs::read_to_string(&log).unwrap_or_default();
    assert!(
        !requests.contains(r#""method":"session/load""#),
        "{requests}"
    );
    assert!(runtime.chat_snapshot(&id)?.state.problem.is_some());
    Ok(())
}

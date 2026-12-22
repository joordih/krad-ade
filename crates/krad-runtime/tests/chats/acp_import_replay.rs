use super::acp_support::{
    acp_start, folder, main_name, resume, runtime_with, script, set_var, settings_for,
    wait_for_log, ANTIGRAVITY_SCRIPT, CONFIG_HOME_VAR, DELAYED_REPLAY_SCRIPT, FAIL_REPLAY_SCRIPT,
    LOG_VAR, PROCESS_ENV, REFUSE_LOAD_SCRIPT, SIGN_IN_SCRIPT, STATE_VAR, WAIT,
};
use super::chat_support::{chat, Ask as _, ChatFeed, TestResult};
use krad_chat::LiveSession;
use krad_domain::{AcpAuthMethodId, ChatEntry, EnvironmentData, Prompt};
use krad_protocol::{ChatCommand, Command, EventKind, Reply};
use std::path::Path;
use std::sync::PoisonError;
use std::time::{Duration, Instant};

fn send(id: &krad_protocol::AgentRef, text: &str) -> Command {
    Command::Chat(ChatCommand::Send {
        chat: id.clone(),
        prompt: Prompt::from(text),
    })
}

fn wait_for_transcript(
    file: &Path,
    wanted: impl Fn(&[ChatEntry]) -> bool,
) -> Result<Vec<ChatEntry>, Box<dyn std::error::Error>> {
    let deadline = Instant::now() + WAIT;
    loop {
        let entries = krad_store::read_acp_transcript(file).unwrap_or_default();
        if wanted(&entries) {
            return Ok(entries);
        }
        if Instant::now() >= deadline {
            return Err("the transcript never reached the awaited entries".into());
        }
        std::thread::sleep(Duration::from_millis(20));
    }
}

fn user_texts(entries: &[ChatEntry]) -> Vec<&str> {
    entries
        .iter()
        .filter_map(|entry| match entry {
            ChatEntry::User { text, .. } => Some(text.as_str()),
            _ => None,
        })
        .collect()
}

#[test]
fn a_prompt_sent_during_import_waits_until_the_replay_ends() -> TestResult {
    let mut process_env = PROCESS_ENV.lock().unwrap_or_else(PoisonError::into_inner);
    let config = folder("acp-delayed-replay-config")?;
    let log = config.0.join("requests.log");
    set_var(&mut process_env, CONFIG_HOME_VAR, &config.0);
    set_var(&mut process_env, LOG_VAR, &log);
    let (script_path, agent) = script(DELAYED_REPLAY_SCRIPT)?;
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
            script_path,
            agent,
            config.0.clone(),
            LiveSession::Resume(resume("sess_replay")?),
        ),
    );
    wait_for_log(&log, r#""method":"session/load""#)?;
    assert_eq!(runtime.send_now(send(&id, "new"))?, Reply::Accepted);
    std::thread::sleep(Duration::from_millis(200));
    let summary = runtime.chat_snapshot(&id)?;
    assert_eq!(summary.state.queued.len(), 1, "{:?}", summary.state.queued);
    assert_eq!(summary.state.queued[0].text, "new");
    assert!(
        summary.tail.messages.is_empty(),
        "{:?}",
        summary.tail.messages
    );
    assert!(!file.exists(), "the transcript appeared during the replay");
    feed.until_chat(&id, |mirror| {
        mirror.messages.len() == 4
            && mirror.messages[0].text == "Old question"
            && mirror.messages[1].text == "Old answer"
            && mirror.messages[2].text == "new"
            && !mirror.messages[3].running
    })?;
    let entries = wait_for_transcript(&file, |entries| {
        user_texts(entries) == ["Old question", "new"]
    })?;
    assert_eq!(user_texts(&entries), ["Old question", "new"]);
    Ok(())
}

#[test]
fn an_interrupted_import_leaves_no_transcript_and_can_be_retried() -> TestResult {
    let mut process_env = PROCESS_ENV.lock().unwrap_or_else(PoisonError::into_inner);
    let config = folder("acp-fail-replay-config")?;
    let log = config.0.join("requests.log");
    let state = config.0.join("state");
    set_var(&mut process_env, CONFIG_HOME_VAR, &config.0);
    set_var(&mut process_env, LOG_VAR, &log);
    set_var(&mut process_env, STATE_VAR, &state);
    let (script_path, agent) = script(FAIL_REPLAY_SCRIPT)?;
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
            LiveSession::Resume(resume("sess_fail")?),
        ),
    );
    feed.until_chat(&id, |mirror| {
        mirror.state.problem.is_some()
            || mirror
                .messages
                .iter()
                .any(|message| message.error.is_some())
    })?;
    assert!(
        !feed
            .mirror(&id)?
            .messages
            .iter()
            .any(|message| message.text == "Half question"),
        "the partial history was not rolled back for the subscriber"
    );
    assert!(!file.exists(), "a partial transcript was kept");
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
            LiveSession::Resume(resume("sess_fail")?),
        ),
    );
    feed.until_chat(&id, |mirror| {
        mirror.messages.len() == 2
            && mirror.messages[0].text == "Old question"
            && mirror.messages[1].text == "Old answer"
            && !mirror.messages[1].running
    })?;
    let entries = wait_for_transcript(&file, |entries| user_texts(entries) == ["Old question"])?;
    assert_eq!(user_texts(&entries), ["Old question"]);
    Ok(())
}

#[test]
fn a_refused_import_keeps_its_resume_and_queued_prompt_and_can_retry() -> TestResult {
    let mut process_env = PROCESS_ENV.lock().unwrap_or_else(PoisonError::into_inner);
    let config = folder("acp-refuse-load-config")?;
    let log = config.0.join("requests.log");
    let state = config.0.join("state");
    set_var(&mut process_env, CONFIG_HOME_VAR, &config.0);
    set_var(&mut process_env, LOG_VAR, &log);
    set_var(&mut process_env, STATE_VAR, &state);
    let (script_path, agent) = script(REFUSE_LOAD_SCRIPT)?;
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
            script_path,
            agent,
            config.0.clone(),
            LiveSession::Resume(resume("sess_refused")?),
        ),
    );
    wait_for_log(&log, r#""method":"session/load""#)?;
    assert_eq!(runtime.send_now(send(&id, "kept"))?, Reply::Accepted);
    std::thread::sleep(Duration::from_millis(1000));
    let summary = runtime.chat_snapshot(&id)?;
    assert!(
        summary
            .state
            .problem
            .as_deref()
            .is_some_and(|problem| problem.contains("Session not found")),
        "{:?}",
        summary.state.problem
    );
    assert_eq!(
        summary
            .state
            .resume
            .as_ref()
            .map(krad_domain::ResumeId::as_str),
        Some("sess_refused")
    );
    assert_eq!(summary.state.queued.len(), 1, "{:?}", summary.state.queued);
    assert_eq!(summary.state.queued[0].text, "kept");
    let requests = std::fs::read_to_string(&log).unwrap_or_default();
    assert!(
        !requests.contains(r#""method":"session/new""#),
        "{requests}"
    );
    assert!(!file.exists(), "the refused import wrote a transcript");
    assert_eq!(runtime.send_now(send(&id, "again"))?, Reply::Accepted);
    feed.until_chat(&id, |mirror| {
        mirror.messages.len() == 6
            && mirror.messages[0].text == "Old question"
            && mirror.messages[1].text == "Old answer"
            && mirror.messages[2].text == "kept"
            && mirror.messages[4].text == "again"
            && !mirror.state.working
    })?;
    let requests = std::fs::read_to_string(&log)?;
    assert_eq!(
        requests.matches(r#""method":"session/load""#).count(),
        2,
        "{requests}"
    );
    assert!(
        !requests.contains(r#""method":"session/new""#),
        "{requests}"
    );
    Ok(())
}

#[test]
fn a_sign_in_during_import_keeps_the_prompt_and_finishes_the_import() -> TestResult {
    let mut process_env = PROCESS_ENV.lock().unwrap_or_else(PoisonError::into_inner);
    let config = folder("acp-signin-import-config")?;
    let log = config.0.join("requests.log");
    let state = config.0.join("state");
    set_var(&mut process_env, CONFIG_HOME_VAR, &config.0);
    set_var(&mut process_env, LOG_VAR, &log);
    set_var(&mut process_env, STATE_VAR, &state);
    let (script_path, agent) = script(SIGN_IN_SCRIPT)?;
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
            script_path,
            agent,
            config.0.clone(),
            LiveSession::Resume(resume("sess_signin")?),
        ),
    );
    feed.until_chat(&id, |mirror| {
        mirror
            .state
            .acp
            .as_ref()
            .and_then(|acp| acp.sign_in.as_ref())
            .is_some()
    })?;
    assert_eq!(runtime.send_now(send(&id, "kept"))?, Reply::Accepted);
    std::thread::sleep(Duration::from_millis(200));
    let summary = runtime.chat_snapshot(&id)?;
    assert_eq!(summary.state.queued.len(), 1, "{:?}", summary.state.queued);
    assert_eq!(summary.state.queued[0].text, "kept");
    assert_eq!(summary.tail.messages.len(), 0);
    assert_eq!(
        runtime.send_now(Command::Chat(ChatCommand::SignIn {
            chat: id.clone(),
            method: AcpAuthMethodId("login".to_owned()),
        }))?,
        Reply::Accepted
    );
    feed.until_chat(&id, |mirror| {
        mirror.messages.len() == 4
            && mirror.messages[0].text == "Old question"
            && mirror.messages[1].text == "Old answer"
            && mirror.messages[2].text == "kept"
            && !mirror.messages[3].running
            && !mirror.state.working
    })?;
    let requests = std::fs::read_to_string(&log)?;
    assert_eq!(
        requests.matches(r#""method":"session/load""#).count(),
        2,
        "{requests}"
    );
    assert_eq!(
        requests.matches(r#""method":"authenticate""#).count(),
        1,
        "{requests}"
    );
    assert!(
        !requests.contains(r#""method":"session/new""#),
        "{requests}"
    );
    let entries = wait_for_transcript(&file, |entries| {
        user_texts(entries) == ["Old question", "kept"]
    })?;
    assert_eq!(user_texts(&entries), ["Old question", "kept"]);
    Ok(())
}

#[test]
fn antigravity_replays_again_without_duplicating_on_reopen() -> TestResult {
    let mut process_env = PROCESS_ENV.lock().unwrap_or_else(PoisonError::into_inner);
    let config = folder("acp-antigravity-config")?;
    let log = config.0.join("requests.log");
    let state = config.0.join("state");
    set_var(&mut process_env, CONFIG_HOME_VAR, &config.0);
    set_var(&mut process_env, LOG_VAR, &log);
    set_var(&mut process_env, STATE_VAR, &state);
    let (script_path, agent) = script(ANTIGRAVITY_SCRIPT)?;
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
            LiveSession::Resume(resume("sess_ag")?),
        ),
    );
    feed.until_chat(&id, |mirror| {
        mirror.messages.len() == 2
            && mirror.messages[0].text == "Old question"
            && mirror.messages[1].text == "Old answer"
            && !mirror.messages[1].running
    })?;
    assert_eq!(runtime.send_now(send(&id, "go on"))?, Reply::Accepted);
    feed.until_chat(&id, |mirror| {
        mirror.messages.len() == 4
            && mirror.messages[2].text == "go on"
            && mirror.messages[3].text == "New answer"
            && !mirror.state.working
    })?;
    wait_for_transcript(&file, |entries| {
        user_texts(entries) == ["Old question", "go on"]
    })?;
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
            LiveSession::Resume(resume("sess_ag")?),
        ),
    );
    feed.until_chat(&id, |mirror| {
        mirror.messages.len() == 4
            && mirror.messages[0].text == "Old question"
            && mirror.messages[1].text == "Old answer"
            && mirror.messages[2].text == "go on"
            && mirror.messages[3].text == "New answer"
    })?;
    assert_eq!(runtime.send_now(send(&id, "again"))?, Reply::Accepted);
    feed.until_chat(&id, |mirror| {
        mirror.messages.len() == 6
            && mirror.messages[0].text == "Old question"
            && mirror.messages[1].text == "Old answer"
            && mirror.messages[2].text == "go on"
            && mirror.messages[3].text == "New answer"
            && mirror.messages[4].text == "again"
            && mirror.messages[5].text == "New answer"
            && !mirror.messages[5].running
            && !mirror.state.working
    })?;
    let requests = std::fs::read_to_string(&log)?;
    assert_eq!(
        requests.matches(r#""method":"session/load""#).count(),
        2,
        "{requests}"
    );
    assert!(
        !requests.contains(r#""method":"session/resume""#),
        "{requests}"
    );
    let entries = wait_for_transcript(&file, |entries| {
        user_texts(entries) == ["Old question", "go on", "again"]
    })?;
    assert_eq!(user_texts(&entries), ["Old question", "go on", "again"]);
    Ok(())
}

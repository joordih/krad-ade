use krad_chat::{
    new_session_id, read_codex_transcript, start_chat, BusVars, ChatBackend, ChatEvent, LiveConfig,
    LiveEvent, LiveSession, Runner,
};
use krad_domain::{AgentPreset, ChatEntry, PermissionMode};
use std::path::PathBuf;
use std::sync::mpsc::{channel, Receiver};
use std::time::Duration;

const PROGRAM: &str = "codex";
const PROMPT: &str = "Reply with exactly: pong";
const EXPECTED: &str = "pong";
const TIMEOUT: Duration = Duration::from_mins(3);
const EXTENSIONS: [&str; 3] = [".exe", ".cmd", ""];

fn find(program: &str) -> Option<PathBuf> {
    let path = std::env::var_os("PATH")?;
    std::env::split_paths(&path)
        .flat_map(|dir| EXTENSIONS.map(|extension| dir.join(format!("{program}{extension}"))))
        .find(|candidate| candidate.is_file())
}

fn next(receiver: &Receiver<LiveEvent>) -> Option<LiveEvent> {
    receiver.recv_timeout(TIMEOUT).ok()
}

#[test]
#[ignore = "runs the real codex CLI"]
fn a_codex_chat_opens_a_thread_answers_and_reads_back() {
    let Some(program) = find(PROGRAM) else {
        unreachable!("{PROGRAM} must be on PATH to run this test");
    };
    let runner = Runner::Native(program);
    let config = LiveConfig {
        runner: runner.clone(),
        model: None,
        cwd: std::env::temp_dir(),
        system_prompt: Some("Answer briefly.".to_owned()),
        effort: Some(krad_domain::Effort::Low),
        permission_mode: Some(PermissionMode::Manual),
        bus_vars: BusVars::default(),
        tools_cli: None,
        usage_budget: std::sync::Arc::default(),
    };
    let (sender, receiver) = channel();
    let chat = start_chat(
        ChatBackend::Codex(config),
        &LiveSession::Start(new_session_id()),
        move |event| {
            sender.send(event).unwrap_or_default();
        },
    )
    .unwrap_or_else(|_| unreachable!("a codex chat always starts"));
    let Some(LiveEvent::Chat(ChatEvent::Session(resume))) = next(&receiver) else {
        unreachable!("the chat reports its thread first");
    };
    let mut ready = false;
    while !ready {
        match next(&receiver) {
            Some(LiveEvent::Ready(catalog)) => {
                assert_ne!(catalog.models.len(), 0);
                ready = true;
            }
            Some(_) => {}
            None => unreachable!("codex lists what it offers"),
        }
    }
    chat.send(PROMPT);
    let mut answer = String::new();
    while let Some(event) = next(&receiver) {
        match event {
            LiveEvent::Chat(ChatEvent::Text(text) | ChatEvent::TextDelta(text)) => {
                answer.push_str(&text);
            }
            LiveEvent::Chat(ChatEvent::Done) => break,
            LiveEvent::Chat(ChatEvent::Error(error)) => unreachable!("codex failed: {error}"),
            _ => {}
        }
    }
    assert!(answer.to_lowercase().contains(EXPECTED));
    drop(chat);
    let history = read_codex_transcript(&runner, &std::env::temp_dir(), &resume);
    assert!(history.is_ok_and(|history| matches!(
        history.first(),
        Some(ChatEntry::User { text, preset: AgentPreset::Codex, .. }) if text == PROMPT
    )));
}

#[test]
#[ignore = "runs the real codex CLI"]
fn auto_mode_runs_a_shell_command_without_asking() {
    let Some(program) = find(PROGRAM) else {
        unreachable!("{PROGRAM} must be on PATH to run this test");
    };
    let cwd = std::env::temp_dir();
    let runner = Runner::Native(program);
    let config = LiveConfig {
        runner,
        model: None,
        cwd: cwd.clone(),
        system_prompt: Some(
            "Run the requested shell command and reply with its output.".to_owned(),
        ),
        effort: Some(krad_domain::Effort::Low),
        permission_mode: Some(PermissionMode::Auto),
        bus_vars: BusVars::default(),
        usage_budget: std::sync::Arc::default(),
        tools_cli: None,
    };
    let (sender, receiver) = channel();
    let chat = start_chat(
        ChatBackend::Codex(config),
        &LiveSession::Start(new_session_id()),
        move |event| {
            sender.send(event).unwrap_or_default();
        },
    )
    .unwrap_or_else(|_| unreachable!("a codex chat always starts"));
    let mut ready = false;
    while !ready {
        match next(&receiver) {
            Some(LiveEvent::Ready(_)) => ready = true,
            Some(LiveEvent::Chat(ChatEvent::Error(error))) => unreachable!("codex failed: {error}"),
            Some(_) => {}
            None => unreachable!("codex becomes ready"),
        }
    }
    chat.send("Run `Get-Location` in the shell and reply with the exact path.");
    let mut answer = String::new();
    let mut asked = false;
    let mut tool_calls = 0usize;
    while let Some(event) = next(&receiver) {
        match event {
            LiveEvent::Ask(_) => asked = true,
            LiveEvent::Chat(ChatEvent::Tool(_)) => tool_calls += 1,
            LiveEvent::Chat(ChatEvent::Text(text)) => answer.push_str(&text),
            LiveEvent::Chat(ChatEvent::Done) => break,
            LiveEvent::Chat(ChatEvent::Error(error)) => unreachable!("codex failed: {error}"),
            _ => {}
        }
    }
    assert!(!asked, "Auto mode must not prompt for shell commands");
    assert!(tool_calls > 0, "expected at least one shell tool call");
    assert!(
        !answer.to_lowercase().contains("blocked by policy"),
        "shell command was rejected by policy: {answer}"
    );
    let expected_name = cwd
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or_default()
        .to_lowercase();
    assert!(
        answer.to_lowercase().contains(&expected_name),
        "expected path containing {expected_name}, got: {answer}"
    );
}

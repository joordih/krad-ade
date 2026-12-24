use serde_json::{json, Value};
use std::sync::atomic::Ordering;
use std::thread;
use std::time::{Duration, Instant};

use super::fake::{start, start_cloud, Started, QUIET, SESSION, WAIT};
use super::{fresh, is_ready};
use crate::live::control::LiveEvent;
use crate::live::LiveHarness;

const CLOSE_SETTLE: Duration = Duration::from_millis(20);

fn opened(capabilities: &Value) -> Started {
    let mut started = start(&fresh());
    started.agent.initialized(capabilities, &json!([]));
    let new = started.agent.expect("session/new");
    started.agent.reply(&new, &json!({"sessionId": SESSION}));
    started.until(is_ready);
    started
}

fn wait_ended(started: &Started) {
    let deadline = Instant::now() + WAIT;
    while started.chat.running.load(Ordering::SeqCst) && Instant::now() < deadline {
        thread::sleep(CLOSE_SETTLE);
    }
    assert!(
        !started.chat.running.load(Ordering::SeqCst),
        "the chat did not end"
    );
}

#[test]
fn stopping_a_chat_closes_its_session_before_the_agent_goes_away() {
    let mut started = opened(&json!({"sessionCapabilities": {"close": {}}}));
    let began = Instant::now();
    started.chat.stop();
    assert!(began.elapsed() < QUIET);
    let close = started.agent.next();
    assert_eq!(close["method"], "session/close");
    assert_eq!(close["params"], json!({"sessionId": SESSION}));
    started.agent.reply(&close, &json!({}));
    wait_ended(&started);
}

#[test]
fn stopping_without_the_close_capability_kills_the_agent_without_closing() {
    let started = opened(&json!({}));
    started.chat.stop();
    wait_ended(&started);
    assert!(started.agent.sent_nothing());
}

#[test]
fn an_unanswered_session_close_still_ends_the_chat_after_its_timeout() {
    let started = opened(&json!({"sessionCapabilities": {"close": {}}}));
    started.chat.stop();
    let close = started.agent.next();
    assert_eq!(close["method"], "session/close");
    let began = Instant::now();
    wait_ended(&started);
    assert!(began.elapsed() < WAIT);
}

#[test]
fn a_cloud_chat_does_not_close_its_remote_session_when_it_stops() {
    let mut started = start_cloud(&fresh());
    started
        .agent
        .initialized(&json!({"sessionCapabilities": {"close": {}}}), &json!([]));
    let new = started.agent.expect("session/new");
    started.agent.reply(&new, &json!({"sessionId": SESSION}));
    started.until(is_ready);
    started.chat.stop();
    wait_ended(&started);
    assert!(started.agent.sent_nothing());
}

#[test]
fn stopping_a_chat_cancels_its_open_elicitations_then_closes_the_session() {
    let mut started = opened(&json!({"sessionCapabilities": {"close": {}}}));
    started.agent.ask(
        "el-stop",
        "elicitation/create",
        &json!({
            "message": "Choose",
            "mode": "form",
            "sessionId": SESSION,
            "requestedSchema": {
                "type": "object",
                "properties": {"name": {"type": "string"}}
            }
        }),
    );
    assert!(matches!(started.event(), LiveEvent::Ask(_)));
    started.chat.stop();
    let cancel = started.agent.next();
    assert_eq!(cancel["id"], "el-stop");
    assert_eq!(cancel["result"], json!({"action": "cancel"}));
    let close = started.agent.next();
    assert_eq!(close["method"], "session/close");
    started.agent.reply(&close, &json!({}));
    wait_ended(&started);
}

#[test]
fn an_agent_that_already_left_is_not_sent_a_session_close() {
    let mut started = opened(&json!({"sessionCapabilities": {"close": {}}}));
    started.agent.hang_up();
    match started.event() {
        LiveEvent::Chat(krad_domain::ChatEvent::Error(_)) => {}
        other => unreachable!("expected the agent to be reported gone, got {other:?}"),
    }
    started.chat.stop();
    wait_ended(&started);
    assert!(started.agent.sent_nothing());
}

#[cfg(unix)]
#[test]
fn dropping_a_chat_kills_an_agent_that_ignores_stdin_eof() {
    use crate::harness::acp::{AcpConfig, AcpWanted};
    use crate::live::{new_session_id, BusVars, LiveSession};
    use crate::start::{start_chat, ChatBackend};
    use crate::transport::process::Runner;
    use krad_domain::{AcpAgent, AcpAgentStart};
    use std::collections::HashMap;
    use std::os::unix::fs::PermissionsExt;
    use std::path::Path;
    use std::process::Command;

    struct NoBuffers;
    impl crate::harness::acp::OpenBuffers for NoBuffers {
        fn unsaved_text(&self, _: &Path) -> Option<String> {
            None
        }
        fn written(&self, _: &Path, _: &str) {}
    }

    let dir = std::env::temp_dir().join(format!("krad-acp-shutdown-{}", krad_domain::new_uuid()));
    std::fs::create_dir_all(&dir).unwrap_or_else(|error| unreachable!("no scratch: {error}"));
    let pid_file = dir.join("agent.pid");
    let script = dir.join("agent.sh");
    let source = format!(
        "#!/bin/sh\necho $$ > \"{}\"\nexec sleep 60\n",
        pid_file.display()
    );
    std::fs::write(&script, source).unwrap_or_else(|error| unreachable!("no script: {error}"));
    std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755))
        .unwrap_or_else(|error| unreachable!("no chmod: {error}"));
    let program = script.display().to_string();
    let agent = AcpAgent {
        id: "shutdown-test"
            .parse()
            .unwrap_or_else(|error| unreachable!("id: {error}")),
        name: "Shutdown".to_owned(),
        program: program.clone(),
        args: Vec::new(),
        env: Vec::new(),
        terminal: None,
    };
    let chat = start_chat(
        ChatBackend::Acp(Box::new(AcpConfig {
            runner: Runner::Native(script),
            agent: AcpAgentStart {
                agent,
                secrets: HashMap::new(),
            },
            cwd: dir.clone(),
            mcp: Vec::new(),
            bus_vars: BusVars::default(),
            buffers: std::sync::Arc::new(NoBuffers),
            model: None,
            wanted: AcpWanted::default(),
            permission: None,
            system_prompt: None,
            trusted_commands: Vec::new(),
            import_history: false,
        })),
        &LiveSession::Start(new_session_id()),
        |_| {},
    )
    .unwrap_or_else(|error| unreachable!("the chat starts: {error}"));
    let deadline = Instant::now() + WAIT;
    let pid = loop {
        if let Ok(text) = std::fs::read_to_string(&pid_file) {
            if let Ok(pid) = text.trim().parse::<i32>() {
                break pid;
            }
        }
        if Instant::now() >= deadline {
            unreachable!("the agent never wrote its pid");
        }
        thread::sleep(CLOSE_SETTLE);
    };
    let alive = || {
        Command::new("kill")
            .args(["-0", &pid.to_string()])
            .stderr(std::process::Stdio::null())
            .status()
            .is_ok_and(|status| status.success())
    };
    assert!(alive(), "the agent did not start");
    drop(chat);
    assert!(!alive(), "the agent survived the chat's teardown");
    std::fs::remove_dir_all(&dir).ok();
}
#[test]
fn stopping_a_chat_while_a_session_load_is_waiting_ends_without_the_load_answer() {
    use crate::live::LiveSession;
    use serde_json::json;

    let mut started = start(&LiveSession::Resume(
        "sess_open"
            .parse()
            .unwrap_or_else(|_| unreachable!("a resume id")),
    ));
    started
        .agent
        .initialized(&json!({"loadSession": true}), &json!([]));
    let _load = started.agent.expect("session/load");
    let began = Instant::now();
    started.chat.stop();
    wait_ended(&started);
    assert!(began.elapsed() < QUIET);
}

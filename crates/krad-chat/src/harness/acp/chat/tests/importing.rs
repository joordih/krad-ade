use krad_domain::{AcpAuthMethodId, ChatEvent, Checklist, Prompt, ToolKind};
use serde_json::json;

use super::fake::{order, start, start_importing, Started, CWD, SESSION};
use super::{is_ready, resume_id};
use crate::live::control::{AcpEvent, LiveEvent};
use crate::live::{AcpOrder, LiveSession, Order};

fn loaded(
    started: &mut Started,
    capabilities: &serde_json::Value,
    method: &str,
) -> serde_json::Value {
    started.agent.initialized(capabilities, &json!([]));
    let load = started.agent.expect(method);
    assert_eq!(
        load["params"],
        json!({"sessionId": SESSION, "cwd": CWD, "mcpServers": []})
    );
    load
}

#[test]
fn a_loaded_session_without_a_transcript_imports_its_replayed_history() {
    let mut started = start_importing(&LiveSession::Resume(resume_id(SESSION)));
    let load = loaded(
        &mut started,
        &json!({"loadSession": true, "sessionCapabilities": {"resume": {}}}),
        "session/load",
    );
    let agent = &mut started.agent;
    for piece in ["Old ", "question"] {
        agent.update(&json!({
            "sessionUpdate": "user_message_chunk",
            "messageId": "m1",
            "content": {"type": "text", "text": piece}
        }));
    }
    agent.update(&json!({
        "sessionUpdate": "agent_message_chunk",
        "content": {"type": "text", "text": "Old answer"}
    }));
    agent.update(&json!({
        "sessionUpdate": "tool_call",
        "toolCallId": "t1",
        "title": "read",
        "kind": "read",
        "status": "completed",
        "locations": [{"path": "/work/a.txt"}]
    }));
    agent.update(&json!({
        "sessionUpdate": "plan",
        "entries": [
            {"content": "Fix", "priority": "high", "status": "completed"},
            {"content": "Test", "priority": "low", "status": "pending"}
        ]
    }));
    agent.update(&json!({
        "sessionUpdate": "subagent_update",
        "sessionId": "child_1",
        "title": "Helper",
        "description": "Works",
        "capabilities": {"cancel": {}},
        "state": {"state": "running"}
    }));
    agent.reply(&load, &json!({}));
    let events = started.until(|event| matches!(event, LiveEvent::ReplayEnded));
    let user = events
        .iter()
        .position(|event| matches!(event, LiveEvent::UserMessage(text) if text == "Old question"));
    let answer = events.iter().position(
        |event| matches!(event, LiveEvent::Chat(ChatEvent::TextDelta(text)) if text == "Old answer"),
    );
    let tool = events.iter().position(
        |event| matches!(event, LiveEvent::Chat(ChatEvent::Tool(call)) if call.name == "read"),
    );
    let plan = events.iter().position(|event| {
        matches!(event, LiveEvent::Chat(ChatEvent::Checklist(Checklist { items })) if items.len() == 2)
    });
    let subagent = events.iter().position(|event| {
        matches!(event, LiveEvent::Chat(ChatEvent::Tool(call)) if call.name == "Helper" && call.kind == ToolKind::Subagent)
    });
    assert!(user.is_some(), "{events:?}");
    assert!(answer.is_some(), "{events:?}");
    assert!(tool.is_some(), "{events:?}");
    assert!(plan.is_some(), "{events:?}");
    assert!(subagent.is_some(), "{events:?}");
    assert!(user < answer && answer < tool, "{events:?}");
    assert!(matches!(events.last(), Some(LiveEvent::ReplayEnded)));
    assert!(!events
        .iter()
        .any(|event| matches!(event, LiveEvent::Chat(ChatEvent::Error(_)))));
    order(&started, Order::Send(Prompt::from("go on")));
    let prompt = started.agent.expect("session/prompt");
    assert_eq!(prompt["params"]["sessionId"], SESSION);
    started
        .agent
        .reply(&prompt, &json!({"stopReason": "end_turn"}));
    started.until(|event| matches!(event, LiveEvent::Chat(ChatEvent::Done)));
}

#[test]
fn a_loaded_session_with_a_transcript_does_not_import_the_replay() {
    let mut started = start(&LiveSession::Resume(resume_id(SESSION)));
    let load = loaded(&mut started, &json!({"loadSession": true}), "session/load");
    started.agent.update(&json!({
        "sessionUpdate": "user_message_chunk",
        "content": {"type": "text", "text": "old question"}
    }));
    started.agent.update(&json!({
        "sessionUpdate": "agent_message_chunk",
        "content": {"type": "text", "text": "old answer"}
    }));
    started.agent.reply(&load, &json!({}));
    started.until(is_ready);
    order(&started, Order::Send(Prompt::from("go on")));
    let prompt = started.agent.expect("session/prompt");
    started
        .agent
        .reply(&prompt, &json!({"stopReason": "end_turn"}));
    let events = started.until(|event| matches!(event, LiveEvent::Chat(ChatEvent::Done)));
    assert!(!events.iter().any(|event| {
        matches!(event, LiveEvent::UserMessage(_) | LiveEvent::ReplayEnded)
            || matches!(
                event,
                LiveEvent::Chat(ChatEvent::TextDelta(text)) if text == "old answer"
            )
    }));
}

#[test]
fn a_resume_only_agent_opens_empty_when_importing() {
    let mut started = start_importing(&LiveSession::Resume(resume_id(SESSION)));
    let resume = loaded(
        &mut started,
        &json!({"sessionCapabilities": {"resume": {}}}),
        "session/resume",
    );
    started.agent.reply(&resume, &json!({}));
    let events = started.until(|event| matches!(event, LiveEvent::ReplayEnded));
    assert!(events
        .iter()
        .any(|event| matches!(event, LiveEvent::Ready(_))));
    assert!(matches!(events.last(), Some(LiveEvent::ReplayEnded)));
    assert!(!events
        .iter()
        .any(|event| matches!(event, LiveEvent::UserMessage(_))));
    order(&started, Order::Send(Prompt::from("go on")));
    let prompt = started.agent.expect("session/prompt");
    started
        .agent
        .reply(&prompt, &json!({"stopReason": "end_turn"}));
    started.until(|event| matches!(event, LiveEvent::Chat(ChatEvent::Done)));
}

#[test]
fn a_sign_in_during_import_resumes_the_import() {
    let mut started = start_importing(&LiveSession::Resume(resume_id(SESSION)));
    started.agent.initialized(
        &json!({"loadSession": true, "sessionCapabilities": {"resume": {}}}),
        &json!([{"id": "login", "name": "Sign in"}]),
    );
    let load = started.agent.expect("session/load");
    started.agent.fail(&load, -32000, "Sign in first");
    let events = started.until(|event| matches!(event, LiveEvent::Acp(AcpEvent::SignInNeeded(_))));
    assert!(!events
        .iter()
        .any(|event| matches!(event, LiveEvent::Chat(ChatEvent::Error(_)))));
    order(
        &started,
        Order::Acp(AcpOrder::SignIn(AcpAuthMethodId("login".to_owned()))),
    );
    let auth = started.agent.expect("authenticate");
    assert_eq!(auth["params"], json!({"methodId": "login"}));
    started.agent.reply(&auth, &json!({}));
    let load = started.agent.expect("session/load");
    started.agent.update(&json!({
        "sessionUpdate": "user_message_chunk",
        "content": {"type": "text", "text": "Old question"}
    }));
    started.agent.update(&json!({
        "sessionUpdate": "agent_message_chunk",
        "content": {"type": "text", "text": "Old answer"}
    }));
    started.agent.reply(&load, &json!({}));
    let events = started.until(|event| matches!(event, LiveEvent::ReplayEnded));
    assert!(events
        .iter()
        .any(|event| matches!(event, LiveEvent::UserMessage(text) if text == "Old question")));
    assert!(events.iter().any(|event| matches!(
        event,
        LiveEvent::Chat(ChatEvent::TextDelta(text)) if text == "Old answer"
    )));
}

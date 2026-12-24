use serde_json::{json, Value};

use super::fake::{start, Started, QUIET, SESSION};
use super::{fresh, is_ready, prompted};
use crate::live::control::{AcpEvent, LiveEvent};
use crate::live::LiveSession;

fn opened_with_status(accounts: &Value) -> (Started, Value) {
    let mut started = start(&fresh());
    started
        .agent
        .initialized(&json!({"auth": {"status": {}, "logout": {}}}), &json!([]));
    let status = started.agent.expect("auth/status");
    assert_eq!(status["params"], json!({}));
    let new = started.agent.expect("session/new");
    started.agent.reply(
        &status,
        &json!({"state": "authenticated", "accounts": accounts}),
    );
    started.agent.reply(&new, &json!({"sessionId": SESSION}));
    (started, status)
}

#[test]
fn an_agent_without_the_status_capability_is_never_asked_for_it() {
    let mut started = start(&fresh());
    started.agent.initialized(&json!({}), &json!([]));
    let new = started.agent.expect("session/new");
    started.agent.reply(&new, &json!({"sessionId": SESSION}));
    started.until(is_ready);
    started
        .agent
        .notify("auth/status_update", &json!({"state": "unauthenticated"}));
    assert!(started.events.recv_timeout(QUIET).is_err());
}

#[test]
fn a_running_chat_asks_for_its_status_and_hears_updates_without_stopping() {
    let (mut started, _) = opened_with_status(&json!([{
        "label": "Claude Max",
        "description": "Subscription",
        "active": true,
        "name": "Ada Lovelace",
        "email": "ada@example.test",
        "organization": "Analytical Engines"
    }]));
    let mut events = started.until(|event| matches!(event, LiveEvent::Ready(_)));
    if !events
        .iter()
        .any(|event| matches!(event, LiveEvent::Acp(AcpEvent::AuthStatus { .. })))
    {
        events.extend(
            started.until(|event| matches!(event, LiveEvent::Acp(AcpEvent::AuthStatus { .. }))),
        );
    }
    let status = events.iter().find_map(|event| match event {
        LiveEvent::Acp(AcpEvent::AuthStatus { status, can_logout }) => {
            Some((status.clone(), *can_logout))
        }
        _ => None,
    });
    let Some((status, can_logout)) = status else {
        unreachable!("the chat reports its sign-in status");
    };
    assert!(can_logout);
    assert_eq!(status.state, krad_domain::AcpAuthState::Authenticated);
    assert_eq!(status.accounts.len(), 1);
    assert_eq!(status.accounts[0].label, "Claude Max");
    assert_eq!(status.accounts[0].active, Some(true));
    let shown = format!("{events:?}");
    for hidden in ["Ada Lovelace", "ada@example.test", "Analytical Engines"] {
        assert!(!shown.contains(hidden), "{shown}");
    }
    started.agent.notify(
        "auth/status_update",
        &json!({"state": "unauthenticated", "accounts": []}),
    );
    let updated = started.until(|event| {
        matches!(
            event,
            LiveEvent::Acp(AcpEvent::AuthStatus { status, .. })
                if status.state == krad_domain::AcpAuthState::Unauthenticated
        )
    });
    assert!(!format!("{updated:?}").contains("ada@example.test"));
    let prompt = prompted(&mut started, "still here");
    started
        .agent
        .reply(&prompt, &json!({"stopReason": "end_turn"}));
    started.until(|event| matches!(event, LiveEvent::Chat(krad_domain::ChatEvent::Done)));
}

#[test]
fn an_unknown_auth_state_reads_as_unknown() {
    let mut started = start(&fresh());
    started
        .agent
        .initialized(&json!({"auth": {"status": {}}}), &json!([]));
    let status = started.agent.expect("auth/status");
    let new = started.agent.expect("session/new");
    started
        .agent
        .reply(&status, &json!({"state": "retired_state"}));
    started.agent.reply(&new, &json!({"sessionId": SESSION}));
    let mut events = started.until(|event| matches!(event, LiveEvent::Ready(_)));
    if !events
        .iter()
        .any(|event| matches!(event, LiveEvent::Acp(AcpEvent::AuthStatus { .. })))
    {
        events.extend(
            started.until(|event| matches!(event, LiveEvent::Acp(AcpEvent::AuthStatus { .. }))),
        );
    }
    assert!(events.iter().any(|event| matches!(
        event,
        LiveEvent::Acp(AcpEvent::AuthStatus { status, can_logout: false })
            if status.state == krad_domain::AcpAuthState::Unknown
    )));
}

#[test]
fn a_resumed_chat_gets_the_standard_system_prompt_and_never_prefixes_the_prompt() {
    let mut started = super::fake::start_instructed(
        &LiveSession::Resume(super::resume_id(SESSION)),
        "You lead this session.",
    );
    started.agent.initialized(
        &json!({"loadSession": true, "sessionCapabilities": {"systemPrompt": {}}}),
        &json!([]),
    );
    let load = started.agent.expect("session/load");
    assert_eq!(
        load["params"]["systemPrompt"],
        json!({
            "mode": "append",
            "content": [{"type": "text", "text": "You lead this session."}]
        })
    );
    assert!(load["params"].get("_meta").is_none());
    started.agent.reply(&load, &json!({}));
    started.until(is_ready);
    let prompt = prompted(&mut started, "go on");
    assert_eq!(
        prompt["params"]["prompt"],
        json!([{"type": "text", "text": "go on"}])
    );
}

#[test]
fn a_resumed_chat_also_gets_the_standard_system_prompt_with_resume() {
    let mut started = super::fake::start_instructed(
        &LiveSession::Resume(super::resume_id(SESSION)),
        "You lead this session.",
    );
    started.agent.initialized(
        &json!({"loadSession": true, "sessionCapabilities": {"resume": {}, "systemPrompt": {}}}),
        &json!([]),
    );
    let resume = started.agent.expect("session/resume");
    assert_eq!(
        resume["params"]["systemPrompt"],
        json!({
            "mode": "append",
            "content": [{"type": "text", "text": "You lead this session."}]
        })
    );
    started.agent.reply(&resume, &json!({}));
    started.until(is_ready);
    let prompt = prompted(&mut started, "go on");
    assert_eq!(
        prompt["params"]["prompt"],
        json!([{"type": "text", "text": "go on"}])
    );
}

#[test]
fn a_fork_keeps_its_behaviour_and_gets_no_system_prompt_field() {
    let mut started = super::fake::start_instructed(
        &LiveSession::Fork(super::resume_id(SESSION)),
        "You lead this session.",
    );
    started.agent.initialized(
        &json!({"sessionCapabilities": {"fork": {}, "systemPrompt": {}}}),
        &json!([]),
    );
    let fork = started.agent.expect("session/fork");
    assert!(fork["params"].get("systemPrompt").is_none());
    assert!(fork["params"].get("_meta").is_none());
    started
        .agent
        .reply(&fork, &json!({"sessionId": "sess_branch"}));
    started.until(is_ready);
    let prompt = prompted(&mut started, "go on");
    assert_eq!(
        prompt["params"]["prompt"],
        json!([{"type": "text", "text": "go on"}])
    );
}

#[test]
fn continuing_or_forking_without_a_system_prompt_capability_sends_no_prefix_and_no_meta() {
    for (session, capabilities, method) in [
        (
            LiveSession::Resume(super::resume_id(SESSION)),
            json!({"loadSession": true}),
            "session/load",
        ),
        (
            LiveSession::Fork(super::resume_id(SESSION)),
            json!({"sessionCapabilities": {"fork": {}}}),
            "session/fork",
        ),
    ] {
        let mut started = super::fake::start_instructed(&session, "You lead this session.");
        started.agent.initialized(&capabilities, &json!([]));
        let request = started.agent.expect(method);
        assert!(
            request["params"].get("systemPrompt").is_none(),
            "{method}: {request}"
        );
        assert!(
            request["params"].get("_meta").is_none(),
            "{method}: {request}"
        );
        started
            .agent
            .reply(&request, &json!({"sessionId": SESSION}));
        started.until(is_ready);
        let prompt = prompted(&mut started, "go on");
        assert_eq!(
            prompt["params"]["prompt"],
            json!([{"type": "text", "text": "go on"}])
        );
    }
}

#[test]
fn a_fork_then_load_sends_the_standard_system_prompt_on_the_load() {
    let mut started = super::fake::start_instructed(
        &LiveSession::Fork(super::resume_id(SESSION)),
        "You lead this session.",
    );
    started.agent.initialized(
        &json!({
            "loadSession": true,
            "sessionCapabilities": {"fork": {}, "systemPrompt": {}},
            "_meta": {"antigravity": {}}
        }),
        &json!([]),
    );
    let fork = started.agent.expect("session/fork");
    assert!(fork["params"].get("systemPrompt").is_none());
    started
        .agent
        .reply(&fork, &json!({"sessionId": "sess_branch"}));
    let load = started.agent.expect("session/load");
    assert_eq!(load["params"]["sessionId"], "sess_branch");
    assert_eq!(
        load["params"]["systemPrompt"],
        json!({
            "mode": "append",
            "content": [{"type": "text", "text": "You lead this session."}]
        })
    );
    started.agent.reply(&load, &json!({}));
    started.until(is_ready);
    let prompt = prompted(&mut started, "go on");
    assert_eq!(
        prompt["params"]["prompt"],
        json!([{"type": "text", "text": "go on"}])
    );
}

#[test]
fn an_agent_with_both_system_prompt_offers_only_gets_the_standard_field() {
    let mut started = super::fake::start_instructed(&fresh(), "You lead this session.");
    started.agent.initialized(
        &json!({
            "sessionCapabilities": {"systemPrompt": {}},
            "_meta": {"antigravity": {"systemPrompt": {"append": true}}}
        }),
        &json!([]),
    );
    let new = started.agent.expect("session/new");
    assert_eq!(
        new["params"]["systemPrompt"],
        json!({
            "mode": "append",
            "content": [{"type": "text", "text": "You lead this session."}]
        })
    );
    assert!(new["params"].get("_meta").is_none());
    started.agent.reply(&new, &json!({"sessionId": SESSION}));
    started.until(is_ready);
    let prompt = prompted(&mut started, "fix it");
    assert_eq!(
        prompt["params"]["prompt"],
        json!([{"type": "text", "text": "fix it"}])
    );
}

#[test]
fn an_agent_without_the_system_prompt_capability_keeps_the_prompt_prefix() {
    let mut started = super::fake::start_instructed(&fresh(), "You lead this session.");
    started.agent.initialized(&json!({}), &json!([]));
    let new = started.agent.expect("session/new");
    assert!(new["params"].get("systemPrompt").is_none());
    started.agent.reply(&new, &json!({"sessionId": SESSION}));
    started.until(is_ready);
    let prompt = prompted(&mut started, "fix it");
    assert_eq!(
        prompt["params"]["prompt"],
        json!([{"type": "text", "text": "<krad-ade-instructions>\nYou lead this session.\n</krad-ade-instructions>\n\nfix it"}])
    );
}

#[test]
fn a_standard_system_prompt_is_never_sent_empty() {
    let mut started = super::fake::start_instructed(&fresh(), "   ");
    started.agent.initialized(
        &json!({"sessionCapabilities": {"systemPrompt": {}}}),
        &json!([]),
    );
    let new = started.agent.expect("session/new");
    assert!(new["params"].get("systemPrompt").is_none());
    started.agent.reply(&new, &json!({"sessionId": SESSION}));
    started.until(is_ready);
    let prompt = prompted(&mut started, "fix it");
    assert_eq!(
        prompt["params"]["prompt"],
        json!([{"type": "text", "text": "fix it"}])
    );
}

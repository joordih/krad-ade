use krad_domain::ChatEvent;
use serde_json::{json, Value};

use super::fake::{order, start, Started, SESSION};
use super::{fresh, is_ready, prompted};
use crate::live::control::LiveEvent;
use crate::live::Order;

fn opened(capabilities: &Value) -> Started {
    let mut started = start(&fresh());
    started.agent.initialized(capabilities, &json!([]));
    let new = started.agent.expect("session/new");
    started.agent.reply(&new, &json!({"sessionId": SESSION}));
    started.until(is_ready);
    started
}

fn antigravity() -> Value {
    json!({"loadSession": true, "sessionCapabilities": {"fork": {}}, "_meta": {"antigravity": {}}})
}

fn says(started: &mut Started, text: &str) {
    started.agent.update(
        &json!({"sessionUpdate": "agent_message_chunk", "content": {"type": "text", "text": text}}),
    );
}

fn is_done(event: &LiveEvent) -> bool {
    matches!(event, LiveEvent::Chat(ChatEvent::Done))
}

#[test]
fn a_message_sent_mid_turn_reaches_antigravity_at_once_and_each_prompt_ends_once() {
    let mut started = opened(&antigravity());
    let first = prompted(&mut started, "count to ten");
    says(&mut started, "one");
    let second = prompted(&mut started, "stop");
    started
        .agent
        .reply(&first, &json!({"stopReason": "end_turn"}));
    started.until(is_done);
    says(&mut started, "stopped");
    started
        .agent
        .reply(&second, &json!({"stopReason": "end_turn"}));
    let rest = started.until(is_done);
    assert!(rest.iter().any(
        |event| matches!(event, LiveEvent::Chat(ChatEvent::TextDelta(text)) if text == "stopped")
    ));
}

#[test]
fn stopping_after_a_message_mid_turn_still_cancels_the_turn() {
    let mut started = opened(&antigravity());
    let first = prompted(&mut started, "count to ten");
    prompted(&mut started, "faster");
    started
        .agent
        .reply(&first, &json!({"stopReason": "end_turn"}));
    started.until(is_done);
    order(&started, Order::Interrupt);
    started.agent.expect("session/cancel");
}

#[test]
fn another_agent_gets_the_next_message_only_when_its_turn_ends() {
    let mut started = opened(&json!({"loadSession": true, "sessionCapabilities": {"fork": {}}}));
    let first = prompted(&mut started, "count to ten");
    order(&started, Order::Send("stop".into()));
    assert!(started.agent.sent_nothing());
    started
        .agent
        .reply(&first, &json!({"stopReason": "end_turn"}));
    started.agent.expect("session/prompt");
}

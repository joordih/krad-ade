use krad_domain::{AcpPermissionOptionId, AskAnswer, ChatEvent, ToolOutput};
use serde_json::{json, Value};

use super::fake::{order, start, Started, SESSION};
use super::{fresh, is_ready, prompted};
use crate::harness::acp::chat::output::SHOWN_OUTPUT_BYTES;
use crate::live::control::LiveEvent;
use crate::live::Order;

fn opened() -> Started {
    let mut started = start(&fresh());
    started.agent.initialized(&json!({}), &json!([]));
    let new = started.agent.expect("session/new");
    started.agent.reply(&new, &json!({"sessionId": SESSION}));
    started.until(is_ready);
    started
}

fn announce(started: &mut Started, state: Option<Value>) {
    let mut update = json!({
        "sessionUpdate": "subagent_update",
        "sessionId": "child_1",
        "title": "Kid",
        "description": "Works"
    });
    if let Some(state) = state {
        update["state"] = state;
    }
    started.agent.update(&update);
    started.until(|event| matches!(event, LiveEvent::Chat(ChatEvent::Tool(_))));
}

fn permission_params(session: &str) -> Value {
    json!({
        "sessionId": session,
        "toolCall": {"toolCallId": "t1", "title": "run", "kind": "execute"},
        "options": [
            {"optionId": "yes", "name": "Allow", "kind": "allow_once"},
            {"optionId": "no", "name": "Reject", "kind": "reject_once"}
        ]
    })
}

fn next_ask(started: &Started) -> Box<crate::live::control::ToolAsk> {
    match started
        .until(|event| matches!(event, LiveEvent::Ask(_)))
        .pop()
    {
        Some(LiveEvent::Ask(ask)) => ask,
        other => unreachable!("expected an ask, got {other:?}"),
    }
}

fn next_output(started: &Started, text: &str) -> ToolOutput {
    let events = started.until(|event| {
        matches!(
            event,
            LiveEvent::Chat(ChatEvent::ToolOutput { output, .. }) if output.text == text
        )
    });
    match events.last() {
        Some(LiveEvent::Chat(ChatEvent::ToolOutput { output, .. })) => output.clone(),
        other => unreachable!("expected output {text:?}, got {other:?}"),
    }
}

#[test]
fn child_session_messages_replace_clear_and_append_chunks() {
    let mut started = opened();
    let prompt = prompted(&mut started, "go");
    announce(&mut started, Some(json!({"state": "running"})));
    started.agent.update_for(
        "child_1",
        &json!({
            "sessionUpdate": "session_message", "messageId": "m1",
            "senderSessionId": SESSION, "recipientSessionId": "child_1",
            "content": [{"type": "text", "text": "A"}]
        }),
    );
    next_output(&started, "A");
    started.agent.update_for(
        "child_1",
        &json!({
            "sessionUpdate": "session_message", "messageId": "m1",
            "content": [{"type": "text", "text": "B"}]
        }),
    );
    next_output(&started, "B");
    started.agent.update_for(
        "child_1",
        &json!({
            "sessionUpdate": "session_message_chunk", "messageId": "m1",
            "content": {"type": "text", "text": "C"}
        }),
    );
    started
        .agent
        .reply(&prompt, &json!({"stopReason": "end_turn"}));
    let events = started.until(|event| matches!(event, LiveEvent::Chat(ChatEvent::Done)));
    assert!(events.iter().any(|event| matches!(
        event,
        LiveEvent::Chat(ChatEvent::ToolOutput { output, .. }) if output.text == "BC"
    )));
    started.agent.update_for(
        "child_1",
        &json!({
            "sessionUpdate": "session_message", "messageId": "m1", "content": null
        }),
    );
    next_output(&started, "");
    started.agent.update_for(
        "child_1",
        &json!({
            "sessionUpdate": "session_message", "messageId": "m2",
            "content": [{"type": "text", "text": "D"}]
        }),
    );
    next_output(&started, "D");
    started.agent.update_for(
        "child_1",
        &json!({
            "sessionUpdate": "session_message", "messageId": "m2", "content": []
        }),
    );
    next_output(&started, "");
}

#[test]
fn child_output_is_flushed_on_parent_turn_end_connection_end_and_by_size() {
    let mut started = opened();
    let prompt = prompted(&mut started, "go");
    announce(&mut started, Some(json!({"state": "running"})));
    started.agent.update_for(
        "child_1",
        &json!({
            "sessionUpdate": "agent_message_chunk",
            "content": {"type": "text", "text": "loose"}
        }),
    );
    started
        .agent
        .reply(&prompt, &json!({"stopReason": "end_turn"}));
    let events = started.until(|event| matches!(event, LiveEvent::Chat(ChatEvent::Done)));
    assert!(events.iter().any(|event| matches!(
        event,
        LiveEvent::Chat(ChatEvent::ToolOutput { output, .. }) if output.text == "loose"
    )));

    let mut inactive = opened();
    announce(&mut inactive, None);
    inactive.agent.update_for(
        "child_1",
        &json!({
            "sessionUpdate": "agent_message_chunk",
            "content": {"type": "text", "text": "orphan"}
        }),
    );
    inactive.agent.hang_up();
    let events = inactive.until(|event| matches!(event, LiveEvent::Chat(ChatEvent::Error(_))));
    assert!(events.iter().any(|event| matches!(
        event,
        LiveEvent::Chat(ChatEvent::ToolOutput { output, .. }) if output.text == "orphan"
    )));

    let mut chunked = opened();
    announce(&mut chunked, None);
    chunked.agent.update_for(
        "child_1",
        &json!({
            "sessionUpdate": "session_message_chunk", "messageId": "m1",
            "content": {"type": "text", "text": "chunk"}
        }),
    );
    chunked.agent.hang_up();
    let events = chunked.until(|event| matches!(event, LiveEvent::Chat(ChatEvent::Error(_))));
    assert!(events.iter().any(|event| matches!(
        event,
        LiveEvent::Chat(ChatEvent::ToolOutput { output, .. }) if output.text == "chunk"
    )));

    let mut streaming = opened();
    let _prompt = prompted(&mut streaming, "go");
    announce(&mut streaming, Some(json!({"state": "running"})));
    let big = "x".repeat(16 * 1024);
    streaming.agent.update_for(
        "child_1",
        &json!({
            "sessionUpdate": "agent_message_chunk",
            "content": {"type": "text", "text": big}
        }),
    );
    let output = next_output(&streaming, &big);
    assert!(!output.truncated);
}

#[test]
fn child_message_snapshots_stay_bounded() {
    let mut started = opened();
    let _prompt = prompted(&mut started, "go");
    announce(&mut started, Some(json!({"state": "running"})));
    let big = "é".repeat(SHOWN_OUTPUT_BYTES);
    started.agent.update_for(
        "child_1",
        &json!({
            "sessionUpdate": "session_message", "messageId": "m1",
            "content": [{"type": "text", "text": big}]
        }),
    );
    let events = started.until(|event| {
        matches!(
            event,
            LiveEvent::Chat(ChatEvent::ToolOutput { output, .. }) if output.truncated
        )
    });
    let Some(LiveEvent::Chat(ChatEvent::ToolOutput { output, .. })) = events.last() else {
        unreachable!("expected a bounded output");
    };
    assert!(output.text.len() <= SHOWN_OUTPUT_BYTES);
}

#[test]
fn a_title_patch_after_idle_cancelled_does_not_withdraw_a_new_ask() {
    let mut started = opened();
    announce(&mut started, Some(json!({"state": "running"})));
    started.agent.ask(
        "perm-old",
        "session/request_permission",
        &permission_params("child_1"),
    );
    let _old = next_ask(&started);
    started.agent.update(&json!({
        "sessionUpdate": "subagent_update", "sessionId": "child_1",
        "state": {"state": "idle", "stopReason": "cancelled"}
    }));
    let answer = started.agent.next();
    assert_eq!(answer["id"], "perm-old");
    assert_eq!(
        answer["result"],
        json!({"outcome": {"outcome": "cancelled"}})
    );
    started.until(|event| {
        matches!(event, LiveEvent::Chat(ChatEvent::ToolUpdated(call)) if call.summary.ends_with("Stopped"))
    });
    started.agent.ask(
        "perm-new",
        "session/request_permission",
        &permission_params("child_1"),
    );
    let ask = next_ask(&started);
    started.agent.update(&json!({
        "sessionUpdate": "subagent_update", "sessionId": "child_1", "title": "Renamed"
    }));
    assert!(started.agent.sent_nothing());
    order(
        &started,
        Order::Answer(
            ask,
            AskAnswer::Chosen(AcpPermissionOptionId("yes".to_owned())),
        ),
    );
    let answer = started.agent.next();
    assert_eq!(answer["id"], "perm-new");
    assert_eq!(
        answer["result"],
        json!({"outcome": {"outcome": "selected", "optionId": "yes"}})
    );
}

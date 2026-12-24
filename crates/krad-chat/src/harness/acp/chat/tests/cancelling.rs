use krad_domain::{AcpPermissionOptionId, AskAnswer, AskVerdict, ChatEvent};
use serde_json::{json, Value};

use super::fake::{order, start, Started, SESSION};
use super::{fresh, is_ready};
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

fn permission_params() -> Value {
    json!({
        "sessionId": SESSION,
        "toolCall": {"toolCallId": "t1", "title": "run", "kind": "execute"},
        "options": [
            {"optionId": "yes", "name": "Allow", "kind": "allow_once"},
            {"optionId": "no", "name": "Reject", "kind": "reject_once"}
        ]
    })
}

fn elicitation_params() -> Value {
    json!({
        "message": "Choose",
        "mode": "form",
        "sessionId": SESSION,
        "requestedSchema": {
            "type": "object",
            "properties": {"name": {"type": "string", "title": "Name"}},
            "required": ["name"]
        }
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

fn withdrawn(started: &Started) -> Box<crate::live::control::ToolAsk> {
    match started
        .until(|event| matches!(event, LiveEvent::Withdrawn(_)))
        .pop()
    {
        Some(LiveEvent::Withdrawn(ask)) => ask,
        other => unreachable!("expected a withdrawn ask, got {other:?}"),
    }
}

#[test]
fn a_cancel_request_answers_a_permission_once_and_dismisses_its_ask() {
    let mut started = opened();
    started
        .agent
        .ask("perm-1", "session/request_permission", &permission_params());
    let ask = next_ask(&started);
    started.agent.cancel_request(&json!("perm-1"));
    let answer = started.agent.next();
    assert_eq!(answer["id"], "perm-1");
    assert_eq!(
        answer["result"],
        json!({"outcome": {"outcome": "cancelled"}})
    );
    let gone = withdrawn(&started);
    assert!(gone.same_request(&ask));
    started.agent.cancel_request(&json!("perm-1"));
    started.agent.cancel_request(&json!("unknown"));
    order(
        &started,
        Order::Answer(
            ask,
            AskAnswer::Chosen(AcpPermissionOptionId("yes".to_owned())),
        ),
    );
    assert!(started.agent.sent_nothing());
    let answered = started.until(|event| matches!(event, LiveEvent::Answered { .. }));
    assert!(matches!(
        answered.last(),
        Some(LiveEvent::Answered { outcome, .. }) if outcome.verdict == AskVerdict::Cancelled
    ));
}

#[test]
fn a_cancel_request_answers_an_elicitation_with_cancel_once() {
    let mut started = opened();
    started
        .agent
        .ask("el-1", "elicitation/create", &elicitation_params());
    let ask = next_ask(&started);
    started.agent.cancel_request(&json!("el-1"));
    let answer = started.agent.next();
    assert_eq!(answer["id"], "el-1");
    assert_eq!(answer["result"], json!({"action": "cancel"}));
    let gone = withdrawn(&started);
    assert!(gone.same_request(&ask));
    started.agent.cancel_request(&json!("el-1"));
    order(
        &started,
        Order::Answer(
            ask,
            AskAnswer::Deny {
                message: String::new(),
            },
        ),
    );
    assert!(started.agent.sent_nothing());
}

#[test]
fn a_cancel_request_matches_a_numeric_request_id_and_leaves_other_asks_alone() {
    let mut started = opened();
    started.agent.ask_id(
        &json!(7),
        "session/request_permission",
        &permission_params(),
    );
    let first = next_ask(&started);
    started
        .agent
        .ask("perm-8", "session/request_permission", &permission_params());
    let second = next_ask(&started);
    started.agent.cancel_request(&json!(7));
    let answer = started.agent.next();
    assert_eq!(answer["id"], 7);
    assert_eq!(
        answer["result"],
        json!({"outcome": {"outcome": "cancelled"}})
    );
    let gone = withdrawn(&started);
    assert!(gone.same_request(&first));
    assert!(!gone.same_request(&second));
    assert!(started.agent.sent_nothing());
    order(
        &started,
        Order::Answer(
            second,
            AskAnswer::Chosen(AcpPermissionOptionId("yes".to_owned())),
        ),
    );
    let answer = started.agent.next();
    assert_eq!(answer["id"], "perm-8");
}

#[test]
fn a_cancelled_prompt_answer_is_not_reported_as_an_error() {
    let mut started = opened();
    order(
        &started,
        Order::Send(krad_domain::Prompt::from("long work")),
    );
    let prompt = started.agent.expect("session/prompt");
    started.agent.fail(&prompt, -32800, "Request cancelled");
    let events = started.until(|event| matches!(event, LiveEvent::Chat(ChatEvent::Done)));
    assert!(!events
        .iter()
        .any(|event| matches!(event, LiveEvent::Chat(ChatEvent::Error(_)))));
}

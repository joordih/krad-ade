use krad_domain::{AskAnswer, PickedAnswer};
use serde_json::{json, Value};

use super::fake::{order, start, Started, SESSION};
use super::{fresh, opened};
use crate::live::control::{AskKind, LiveEvent, ToolAsk};
use crate::live::Order;

const QUESTION: &str = "Location: where should it live?";

fn asked(options: &Value) -> (Started, Box<ToolAsk>) {
    asked_for("other", options)
}

fn asked_for(tool: &str, options: &Value) -> (Started, Box<ToolAsk>) {
    let mut started = start(&fresh());
    opened(&mut started, &json!({"sessionId": SESSION}));
    started.agent.ask(
        "q1",
        "session/request_permission",
        &json!({"sessionId": SESSION,
            "toolCall": {"toolCallId": "question_1", "title": QUESTION, "kind": tool, "status": "pending"},
            "options": options}),
    );
    let ask = next_ask(&started);
    (started, ask)
}

fn next_ask(started: &Started) -> Box<ToolAsk> {
    match started
        .until(|event| matches!(event, LiveEvent::Ask(_)))
        .pop()
    {
        Some(LiveEvent::Ask(ask)) => ask,
        other => unreachable!("expected an ask, got {other:?}"),
    }
}

fn answers() -> Value {
    json!([
        {"optionId": "option_0", "name": "Here: this folder", "kind": "allow_once"},
        {"optionId": "option_1", "name": "Elsewhere", "kind": "allow_once"}
    ])
}

fn picks(label: &str) -> AskAnswer {
    AskAnswer::Answers(vec![PickedAnswer {
        question: QUESTION.to_owned(),
        labels: vec![label.to_owned()],
    }])
}

#[test]
fn a_permission_with_several_answers_is_a_question_and_sends_the_picked_one() {
    let (started, ask) = asked(&answers());
    let AskKind::Questions(questions) = &ask.kind else {
        unreachable!("expected a question, got {:?}", ask.kind);
    };
    assert_eq!(questions[0].text, QUESTION);
    let labels: Vec<&str> = questions[0]
        .options
        .iter()
        .map(|option| option.label.as_str())
        .collect();
    assert_eq!(labels, ["Here: this folder", "Elsewhere"]);
    order(&started, Order::Answer(ask, picks("Elsewhere")));
    assert_eq!(
        started.agent.next()["result"]["outcome"],
        json!({"outcome": "selected", "optionId": "option_1"})
    );
}

#[test]
fn an_answer_the_agent_does_not_offer_is_asked_again() {
    let (started, ask) = asked(&answers());
    order(&started, Order::Answer(ask, picks("On the moon")));
    let again = next_ask(&started);
    order(&started, Order::Answer(again, picks("Here: this folder")));
    assert_eq!(
        started.agent.next()["result"]["outcome"]["optionId"],
        "option_0"
    );
}

#[test]
fn declining_the_question_cancels_it() {
    let (started, ask) = asked(&answers());
    let message = String::new();
    order(&started, Order::Answer(ask, AskAnswer::Deny { message }));
    assert_eq!(
        started.agent.next()["result"]["outcome"]["outcome"],
        "cancelled"
    );
}

#[test]
fn an_ordinary_permission_stays_a_permission() {
    let (_, ask) = asked(&json!([
        {"optionId": "allow_once", "name": "Allow once", "kind": "allow_once"},
        {"optionId": "allow_always", "name": "Always allow", "kind": "allow_always"},
        {"optionId": "reject_once", "name": "Reject", "kind": "reject_once"}
    ]));
    assert!(matches!(ask.kind, AskKind::AcpPermission { .. }));
}

#[test]
fn a_real_permission_with_repeated_options_stays_a_permission() {
    let (_, ask) = asked_for("execute", &answers());
    assert!(matches!(ask.kind, AskKind::AcpPermission { .. }));
    let (_, ask) = asked(&json!([
        {"optionId": "once", "name": "Allow", "kind": "allow_once"},
        {"optionId": "turn", "name": "Allow for this turn", "kind": "allow_once"},
        {"optionId": "always", "name": "Always allow", "kind": "allow_always"}
    ]));
    assert!(matches!(ask.kind, AskKind::AcpPermission { .. }));
}

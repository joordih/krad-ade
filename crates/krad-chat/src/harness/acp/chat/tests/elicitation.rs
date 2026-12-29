use krad_domain::{PickedAnswer, Question, QuestionOption, RewindId, RewindPoint, RewindScope};
use serde_json::{json, Value};

use super::fake::{order, start, Started, QUIET, SESSION};
use super::{fresh, is_ready, prompted};
use crate::live::control::{AskAnswer, AskKind, LiveEvent};
use crate::live::rewind::RewindRequest;
use crate::live::{AcpOrder, LiveSession, Order};

const LEAVE_EMPTY: &str = "(Leave this field empty)";

const RACE_ROUNDS: usize = 50;

fn opened() -> Started {
    let mut started = start(&fresh());
    started.agent.initialized(&json!({}), &json!([]));
    let new = started.agent.expect("session/new");
    started.agent.reply(&new, &json!({"sessionId": SESSION}));
    started.until(is_ready);
    started
}

fn schema(properties: &Value, required: &[&str]) -> Value {
    schema_for(SESSION, properties, required)
}

fn schema_for(session: &str, properties: &Value, required: &[&str]) -> Value {
    json!({
        "message": "Choose the options",
        "mode": "form",
        "sessionId": session,
        "requestedSchema": {
            "type": "object",
            "properties": properties,
            "required": required
        }
    })
}

fn ask(started: &mut Started, id: &str, params: &Value) -> Box<crate::live::control::ToolAsk> {
    started.agent.ask(id, "elicitation/create", params);
    match started.event() {
        LiveEvent::Ask(ask) => ask,
        other => unreachable!("expected an ask, got {other:?}"),
    }
}

fn picked(question: &str, labels: &[&str]) -> PickedAnswer {
    PickedAnswer {
        question: question.to_owned(),
        labels: labels.iter().map(|label| (*label).to_owned()).collect(),
    }
}

fn options_labels(question: &Question) -> Vec<&str> {
    question
        .options
        .iter()
        .map(|option: &QuestionOption| option.label.as_str())
        .collect()
}

#[test]
fn a_form_elicitation_becomes_questions_and_typing_the_answers_sends_content() {
    let mut started = opened();
    let params = schema(
        &json!({
            "name": {"type": "string", "title": "Name", "minLength": 2},
            "count": {"type": "integer", "title": "Count", "minimum": 1, "maximum": 3},
            "ratio": {"type": "number", "title": "Ratio"},
            "fast": {"type": "boolean", "title": "Fast"},
            "flavor": {
                "type": "string",
                "title": "Flavor",
                "oneOf": [{"const": "vanilla", "title": "Vanilla"}, {"const": "chocolate", "title": "Chocolate"}]
            },
            "toppings": {
                "type": "array",
                "title": "Toppings",
                "items": {"type": "string", "enum": ["nuts", "sprinkles"]}
            },
            "note": {"type": "string", "title": "Note"}
        }),
        &["name", "count", "ratio", "fast", "flavor", "toppings"],
    );
    let ask = ask(&mut started, "el-1", &params);
    let AskKind::Questions(questions) = &ask.kind else {
        unreachable!("expected questions, got {:?}", ask.kind);
    };
    assert_eq!(questions.len(), 7);
    let by_text = |text: &str| {
        questions
            .iter()
            .find(|question| question.text == text)
            .unwrap_or_else(|| unreachable!("{text} is asked"))
    };
    assert!(questions
        .iter()
        .filter_map(|question| question.header.as_deref())
        .any(|header| header.contains("Choose the options")));
    assert_eq!(options_labels(by_text("Fast")), ["Yes", "No"]);
    assert_eq!(options_labels(by_text("Flavor")), ["Vanilla", "Chocolate"]);
    assert!(by_text("Toppings").multi_select);
    assert_eq!(options_labels(by_text("Note")), [LEAVE_EMPTY]);
    order(
        &started,
        Order::Answer(
            ask,
            AskAnswer::Answers(vec![
                picked("Name", &["Ada"]),
                picked("Count", &["2"]),
                picked("Ratio", &["0.5"]),
                picked("Fast", &["Yes"]),
                picked("Flavor", &["Chocolate"]),
                picked("Toppings", &["nuts", "sprinkles"]),
                picked("Note", &[LEAVE_EMPTY]),
            ]),
        ),
    );
    let reply = started.agent.next();
    assert_eq!(reply["id"], "el-1");
    assert_eq!(
        reply["result"],
        json!({
            "action": "accept",
            "content": {
                "name": "Ada",
                "count": 2,
                "ratio": 0.5,
                "fast": true,
                "flavor": "chocolate",
                "toppings": ["nuts", "sprinkles"]
            }
        })
    );
}

#[test]
fn an_invalid_answer_puts_the_reason_in_the_reasked_form_and_keeps_the_request_open() {
    let mut started = opened();
    let params = schema(
        &json!({
            "count": {"type": "integer", "title": "Count", "minimum": 1, "maximum": 3},
            "name": {"type": "string", "title": "Name"}
        }),
        &["count", "name"],
    );
    let ask = ask(&mut started, "el-2", &params);
    let invalid = AskAnswer::Answers(vec![picked("Count", &["9"]), picked("Name", &["Ada"])]);
    order(&started, Order::Answer(ask.clone(), invalid));
    let again = match started.event() {
        LiveEvent::Ask(ask) => ask,
        other => unreachable!("expected the form to be asked again, got {other:?}"),
    };
    assert!(started.events.recv_timeout(QUIET).is_err());
    let AskKind::Questions(questions) = &again.kind else {
        unreachable!("expected questions, got {:?}", again.kind);
    };
    let count = questions
        .iter()
        .find(|question| question.text == "Count")
        .unwrap_or_else(|| unreachable!("Count is asked"));
    let header = count.header.as_deref().unwrap_or_default();
    assert!(header.contains("Choose the options"), "{header}");
    assert!(header.contains("Count is above its maximum"), "{header}");
    let name = questions
        .iter()
        .find(|question| question.text == "Name")
        .unwrap_or_else(|| unreachable!("Name is asked"));
    assert!(name.header.is_none());
    assert!(started.agent.sent_nothing());
    let valid = AskAnswer::Answers(vec![picked("Count", &["2"]), picked("Name", &["Ada"])]);
    order(&started, Order::Answer(again, valid));
    let reply = started.agent.next();
    assert_eq!(reply["id"], "el-2");
    assert_eq!(
        reply["result"],
        json!({"action": "accept", "content": {"count": 2, "name": "Ada"}})
    );
}

#[test]
fn an_elicitation_for_another_session_is_cancelled() {
    let mut started = opened();
    let params = json!({
        "message": "Not yours",
        "mode": "form",
        "sessionId": "other_session",
        "requestedSchema": {
            "type": "object",
            "properties": {"name": {"type": "string"}},
            "required": ["name"]
        }
    });
    started.agent.ask("el-3", "elicitation/create", &params);
    let reply = started.agent.next();
    assert_eq!(reply["id"], "el-3");
    assert_eq!(reply["result"], json!({"action": "cancel"}));
    assert!(started.events.recv_timeout(QUIET).is_err());
}

#[test]
fn an_empty_form_or_a_required_unknown_property_is_cancelled() {
    for (id, params) in [
        (
            "el-empty",
            json!({
                "message": "Nothing to ask",
                "mode": "form",
                "sessionId": SESSION,
                "requestedSchema": {"type": "object", "properties": {}}
            }),
        ),
        (
            "el-unknown",
            json!({
                "message": "Future thing",
                "mode": "form",
                "sessionId": SESSION,
                "requestedSchema": {
                    "type": "object",
                    "properties": {"future": {"type": "teleport"}},
                    "required": ["future"]
                }
            }),
        ),
    ] {
        let mut started = opened();
        started.agent.ask(id, "elicitation/create", &params);
        let reply = started.agent.next();
        assert_eq!(reply["id"], id);
        assert_eq!(reply["result"], json!({"action": "cancel"}));
        assert!(started.events.recv_timeout(QUIET).is_err());
    }
}

#[test]
fn a_request_scoped_elicitation_before_the_session_opens_is_cancelled_without_deadlock() {
    let mut started = start(&fresh());
    started.agent.initialized(&json!({}), &json!([]));
    let new = started.agent.expect("session/new");
    started.agent.ask(
        "el-request",
        "elicitation/create",
        &json!({
            "message": "Before the session",
            "mode": "form",
            "requestId": "req-1",
            "requestedSchema": {
                "type": "object",
                "properties": {"name": {"type": "string"}}
            }
        }),
    );
    let reply = started.agent.next();
    assert_eq!(reply["id"], "el-request");
    assert_eq!(reply["result"], json!({"action": "cancel"}));
    started.agent.reply(&new, &json!({"sessionId": SESSION}));
    started.until(is_ready);
}

#[test]
fn denying_an_elicitation_declines_it() {
    let mut started = opened();
    let ask = ask(
        &mut started,
        "el-deny",
        &schema(&json!({"name": {"type": "string"}}), &["name"]),
    );
    order(
        &started,
        Order::Answer(
            ask,
            AskAnswer::Deny {
                message: "No thanks".to_owned(),
            },
        ),
    );
    let reply = started.agent.next();
    assert_eq!(reply["id"], "el-deny");
    assert_eq!(reply["result"], json!({"action": "decline"}));
}

#[test]
fn interrupting_or_ending_a_turn_cancels_its_elicitation() {
    let mut started = opened();
    let prompt = prompted(&mut started, "go on");
    started.agent.ask(
        "el-interrupt",
        "elicitation/create",
        &schema(&json!({"name": {"type": "string"}}), &["name"]),
    );
    assert!(matches!(started.event(), LiveEvent::Ask(_)));
    order(&started, Order::Interrupt);
    let cancel = started.agent.next();
    assert_eq!(cancel["method"], "session/cancel");
    let reply = started.agent.next();
    assert_eq!(reply["id"], "el-interrupt");
    assert_eq!(reply["result"], json!({"action": "cancel"}));
    started
        .agent
        .reply(&prompt, &json!({"stopReason": "cancelled"}));
    started.until(|event| matches!(event, LiveEvent::Chat(krad_domain::ChatEvent::Done)));

    let mut ended = opened();
    let prompt = prompted(&mut ended, "go on");
    ended.agent.ask(
        "el-turn",
        "elicitation/create",
        &schema(&json!({"name": {"type": "string"}}), &["name"]),
    );
    assert!(matches!(ended.event(), LiveEvent::Ask(_)));
    ended
        .agent
        .reply(&prompt, &json!({"stopReason": "end_turn"}));
    let reply = ended.agent.next();
    assert_eq!(reply["id"], "el-turn");
    assert_eq!(reply["result"], json!({"action": "cancel"}));
    ended.until(|event| matches!(event, LiveEvent::Chat(krad_domain::ChatEvent::Done)));
}

#[test]
fn a_session_scoped_elicitation_during_open_is_cancelled_and_after_open_is_asked() {
    let mut started = start(&fresh());
    started.agent.initialized(&json!({}), &json!([]));
    let new = started.agent.expect("session/new");
    started.agent.ask(
        "el-open",
        "elicitation/create",
        &schema(
            &json!({"name": {"type": "string", "title": "Name"}}),
            &["name"],
        ),
    );
    let reply = started.agent.next();
    assert_eq!(reply["id"], "el-open");
    assert_eq!(reply["result"], json!({"action": "cancel"}));
    started.agent.reply(&new, &json!({"sessionId": SESSION}));
    started.until(is_ready);
    let ask = ask(
        &mut started,
        "el-after-open",
        &schema(
            &json!({"name": {"type": "string", "title": "Name"}}),
            &["name"],
        ),
    );
    let AskKind::Questions(questions) = &ask.kind else {
        unreachable!("expected questions, got {:?}", ask.kind);
    };
    assert_eq!(questions[0].text, "Name");
    order(
        &started,
        Order::Answer(
            ask,
            AskAnswer::Deny {
                message: String::new(),
            },
        ),
    );
    let reply = started.agent.next();
    assert_eq!(reply["id"], "el-after-open");
    assert_eq!(reply["result"], json!({"action": "decline"}));
}

#[test]
fn a_session_scoped_elicitation_is_cancelled_during_a_sign_in_retry_and_that_after_it() {
    let mut started = start(&fresh());
    started
        .agent
        .initialized(&json!({}), &json!([{"id": "login", "name": "Log in"}]));
    let new = started.agent.expect("session/new");
    started.agent.fail(&new, -32000, "Authentication required");
    match started.event() {
        LiveEvent::Acp(crate::live::control::AcpEvent::SignInNeeded(_)) => {}
        other => unreachable!("expected a sign-in, got {other:?}"),
    }
    order(
        &started,
        Order::Acp(AcpOrder::SignIn(krad_domain::AcpAuthMethodId(
            "login".to_owned(),
        ))),
    );
    let auth = started.agent.expect("authenticate");
    started.agent.ask(
        "el-signin",
        "elicitation/create",
        &schema(
            &json!({"name": {"type": "string", "title": "Name"}}),
            &["name"],
        ),
    );
    let reply = started.agent.next();
    assert_eq!(reply["id"], "el-signin");
    assert_eq!(reply["result"], json!({"action": "cancel"}));
    started.agent.reply(&auth, &json!({}));
    let retried = started.agent.expect("session/new");
    started.agent.ask(
        "el-retry",
        "elicitation/create",
        &schema(
            &json!({"name": {"type": "string", "title": "Name"}}),
            &["name"],
        ),
    );
    let reply = started.agent.next();
    assert_eq!(reply["id"], "el-retry");
    assert_eq!(reply["result"], json!({"action": "cancel"}));
    started
        .agent
        .reply(&retried, &json!({"sessionId": SESSION}));
    started.until(is_ready);
    ask(
        &mut started,
        "el-opened",
        &schema(
            &json!({"name": {"type": "string", "title": "Name"}}),
            &["name"],
        ),
    );
}

#[test]
fn interrupting_without_a_prompt_cancels_open_asks_without_a_session_cancel() {
    let mut started = opened();
    ask(
        &mut started,
        "el-idle",
        &schema(
            &json!({"name": {"type": "string", "title": "Name"}}),
            &["name"],
        ),
    );
    order(&started, Order::Interrupt);
    let reply = started.agent.next();
    assert_eq!(reply["id"], "el-idle");
    assert_eq!(reply["result"], json!({"action": "cancel"}));
    assert!(started.agent.sent_nothing());
}

fn rewind_forking() -> Started {
    let mut started = start(&fresh());
    started.agent.initialized(
        &json!({"loadSession": true, "sessionCapabilities": {"fork": {}}, "_meta": {"antigravity": {}}}),
        &json!([]),
    );
    let new = started.agent.expect("session/new");
    started.agent.reply(&new, &json!({"sessionId": SESSION}));
    started.until(is_ready);
    started.agent.update(&json!({
        "sessionUpdate": "agent_message_chunk",
        "messageId": "m1",
        "content": {"type": "text", "text": "hi"}
    }));
    started.until(|event| {
        matches!(event, LiveEvent::Chat(krad_domain::ChatEvent::TextDelta(text)) if text == "hi")
    });
    started
}

fn rewind_after_m1(started: &Started) {
    order(
        started,
        Order::Rewind(RewindRequest {
            point: RewindPoint::Message(RewindId::from("m1")),
            scope: RewindScope::Conversation,
            home: None,
        }),
    );
}

#[test]
fn a_session_scoped_elicitation_during_a_rewind_fork_is_cancelled_and_restored() {
    let mut failure = rewind_forking();
    rewind_after_m1(&failure);
    let fork = failure.agent.expect("session/fork");
    failure.agent.ask(
        "el-fork-fail",
        "elicitation/create",
        &schema(
            &json!({"name": {"type": "string", "title": "Name"}}),
            &["name"],
        ),
    );
    let reply = failure.agent.next();
    assert_eq!(reply["id"], "el-fork-fail");
    assert_eq!(reply["result"], json!({"action": "cancel"}));
    failure.agent.fail(&fork, -32602, "no fork for you");
    failure.until(|event| matches!(event, LiveEvent::Rewound(Err(_))));
    let restored_ask = ask(
        &mut failure,
        "el-restored",
        &schema(
            &json!({"name": {"type": "string", "title": "Name"}}),
            &["name"],
        ),
    );
    assert!(matches!(restored_ask.kind, AskKind::Questions(_)));

    let mut success = rewind_forking();
    rewind_after_m1(&success);
    let fork = success.agent.expect("session/fork");
    success.agent.ask(
        "el-fork-ok",
        "elicitation/create",
        &schema(
            &json!({"name": {"type": "string", "title": "Name"}}),
            &["name"],
        ),
    );
    let reply = success.agent.next();
    assert_eq!(reply["id"], "el-fork-ok");
    assert_eq!(reply["result"], json!({"action": "cancel"}));
    success
        .agent
        .reply(&fork, &json!({"sessionId": "sess_branch"}));
    success.until(|event| matches!(event, LiveEvent::Rewound(Ok(_))));
    let branch_ask = ask(
        &mut success,
        "el-branch",
        &schema_for(
            "sess_branch",
            &json!({"name": {"type": "string", "title": "Name"}}),
            &["name"],
        ),
    );
    assert!(matches!(branch_ask.kind, AskKind::Questions(_)));
}

#[test]
fn an_elicitation_right_behind_the_opening_answer_is_asked() {
    for _ in 0..RACE_ROUNDS {
        let mut started = start(&fresh());
        started.agent.initialized(&json!({}), &json!([]));
        let new = started.agent.expect("session/new");
        started.agent.reply(&new, &json!({"sessionId": SESSION}));
        started.agent.ask(
            "el-behind",
            "elicitation/create",
            &schema(
                &json!({"name": {"type": "string", "title": "Name"}}),
                &["name"],
            ),
        );
        started.until(|event| matches!(event, LiveEvent::Ask(_)));
    }
}

const SECRET_URL: &str = "https://login.example.test/connect?token=secret-token";

fn link_params(scope: Value, id: &str, url: &str) -> Value {
    let mut params = scope;
    params["message"] = json!("Authorize access to your account");
    params["mode"] = json!("url");
    params["elicitationId"] = json!(id);
    params["url"] = json!(url);
    params
}

fn url_ask(started: &mut Started, id: &str, params: &Value) -> Box<crate::live::control::ToolAsk> {
    let ask = ask(started, id, params);
    let AskKind::Url {
        agent,
        message,
        url,
    } = &ask.kind
    else {
        unreachable!("expected a link ask, got {:?}", ask.kind);
    };
    assert_eq!(agent, "Fake (ACP)");
    assert_eq!(message, "Authorize access to your account");
    assert_eq!(url.host(), "login.example.test");
    assert_eq!(url.as_str(), SECRET_URL);
    let shown = format!("{ask:?}");
    assert!(!shown.contains("secret-token"), "{shown}");
    assert!(!shown.contains("login.example.test/connect"), "{shown}");
    ask
}

#[test]
fn a_link_request_during_sign_in_is_asked_answered_and_the_session_opens() {
    let mut started = start(&fresh());
    started
        .agent
        .initialized(&json!({}), &json!([{"id": "login", "name": "Log in"}]));
    let new = started.agent.expect("session/new");
    started.agent.fail(&new, -32000, "Authentication required");
    match started.event() {
        LiveEvent::Acp(crate::live::control::AcpEvent::SignInNeeded(_)) => {}
        other => unreachable!("expected a sign-in, got {other:?}"),
    }
    order(
        &started,
        Order::Acp(AcpOrder::SignIn(krad_domain::AcpAuthMethodId(
            "login".to_owned(),
        ))),
    );
    let auth = started.agent.expect("authenticate");
    let ask = url_ask(
        &mut started,
        "el-link",
        &link_params(json!({"requestId": "req-1"}), "link-1", SECRET_URL),
    );
    order(&started, Order::Answer(ask, AskAnswer::Allow));
    let reply = started.agent.next();
    assert_eq!(reply["id"], "el-link");
    assert_eq!(reply["result"], json!({"action": "accept"}));
    started.agent.reply(&auth, &json!({}));
    let retried = started.agent.expect("session/new");
    started
        .agent
        .reply(&retried, &json!({"sessionId": SESSION}));
    started.until(is_ready);
}

fn opened_for_links() -> Started {
    opened()
}

#[test]
fn a_session_scoped_link_request_during_load_is_asked_and_declined() {
    let mut started = start(&LiveSession::Resume(super::resume_id(SESSION)));
    started
        .agent
        .initialized(&json!({"loadSession": true}), &json!([]));
    let load = started.agent.expect("session/load");
    let ask = url_ask(
        &mut started,
        "el-load-link",
        &link_params(json!({"sessionId": SESSION}), "link-load", SECRET_URL),
    );
    order(
        &started,
        Order::Answer(
            ask,
            AskAnswer::Deny {
                message: String::new(),
            },
        ),
    );
    let reply = started.agent.next();
    assert_eq!(reply["id"], "el-load-link");
    assert_eq!(reply["result"], json!({"action": "decline"}));
    started.agent.reply(&load, &json!({}));
    started.until(is_ready);
}

#[test]
fn a_link_with_an_unsafe_address_is_declined_without_asking() {
    let mut started = opened_for_links();
    for (index, url) in [
        "http://example.test/connect",
        "https://user:secret@example.test/connect",
        "ftp://example.test/connect",
        "not a url",
        "https://",
    ]
    .into_iter()
    .enumerate()
    {
        let id = format!("el-bad-{index}");
        started.agent.ask(
            &id,
            "elicitation/create",
            &link_params(
                json!({"requestId": "req-bad"}),
                &format!("link-bad-{index}"),
                url,
            ),
        );
        let reply = started.agent.next();
        assert_eq!(reply["id"], id);
        assert_eq!(reply["result"], json!({"action": "decline"}));
        assert!(started.events.recv_timeout(QUIET).is_err());
    }
}

#[test]
fn a_completion_after_acceptance_shows_one_row_and_duplicates_are_ignored() {
    let mut started = opened_for_links();
    let params = link_params(json!({"requestId": "req-1"}), "link-done", SECRET_URL);
    let ask = url_ask(&mut started, "el-done", &params);
    order(&started, Order::Answer(ask, AskAnswer::Allow));
    let reply = started.agent.next();
    assert_eq!(reply["id"], "el-done");
    assert_eq!(reply["result"], json!({"action": "accept"}));
    started.agent.notify(
        "elicitation/complete",
        &json!({"elicitationId": "link-done"}),
    );
    let done = started.until(|event| {
        matches!(
            event,
            LiveEvent::Chat(krad_domain::ChatEvent::Tool(call))
                if call.name == "Link" && call.summary == "Finished"
        )
    });
    assert!(matches!(
        done.last(),
        Some(LiveEvent::Chat(krad_domain::ChatEvent::Tool(call)))
            if call.name == "Link" && call.summary == "Finished"
    ));
    started.agent.notify(
        "elicitation/complete",
        &json!({"elicitationId": "link-done"}),
    );
    started.agent.notify(
        "elicitation/complete",
        &json!({"elicitationId": "link-unknown"}),
    );
    assert!(started.events.recv_timeout(QUIET).is_err());
}

#[test]
fn a_completion_while_a_link_is_waiting_withdraws_it_as_cancelled() {
    let mut started = opened_for_links();
    let params = link_params(json!({"requestId": "req-2"}), "link-wait", SECRET_URL);
    let _ask = url_ask(&mut started, "el-wait", &params);
    started.agent.notify(
        "elicitation/complete",
        &json!({"elicitationId": "link-wait"}),
    );
    let reply = started.agent.next();
    assert_eq!(reply["id"], "el-wait");
    assert_eq!(reply["result"], json!({"action": "cancel"}));
    let withdrawn = started.until(|event| matches!(event, LiveEvent::Withdrawn(_)));
    assert!(matches!(
        withdrawn.last(),
        Some(LiveEvent::Withdrawn(ask)) if matches!(ask.kind, AskKind::Url { .. })
    ));
    started.agent.notify(
        "elicitation/complete",
        &json!({"elicitationId": "link-wait"}),
    );
    assert!(started.events.recv_timeout(QUIET).is_err());
}

#[test]
fn interrupting_with_a_link_ask_open_cancels_it() {
    let mut started = opened_for_links();
    let params = link_params(json!({"requestId": "req-3"}), "link-interrupt", SECRET_URL);
    let _ask = url_ask(&mut started, "el-interrupt-link", &params);
    order(&started, Order::Interrupt);
    let reply = started.agent.next();
    assert_eq!(reply["id"], "el-interrupt-link");
    assert_eq!(reply["result"], json!({"action": "cancel"}));
    let withdrawn = started.until(|event| matches!(event, LiveEvent::Withdrawn(_)));
    assert!(matches!(
        withdrawn.last(),
        Some(LiveEvent::Withdrawn(ask)) if matches!(ask.kind, AskKind::Url { .. })
    ));
    assert!(started.agent.sent_nothing());
}

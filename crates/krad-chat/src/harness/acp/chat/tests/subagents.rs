use krad_domain::{AcpPermissionOptionId, AskAnswer, AskKind, ChatEvent, PickedAnswer, ToolKind};
use serde_json::{json, Value};

use super::fake::{order, start, Started, QUIET, SESSION};
use super::{fresh, is_ready, prompted};
use crate::live::control::LiveEvent;
use crate::live::{LiveSession, Order};

fn opened() -> Started {
    let mut started = start(&fresh());
    started.agent.initialized(&json!({}), &json!([]));
    let new = started.agent.expect("session/new");
    started.agent.reply(&new, &json!({"sessionId": SESSION}));
    started.until(is_ready);
    started
}

fn announce(started: &mut Started, child: &str, title: &str, state: Option<Value>) {
    let mut update = json!({
        "sessionUpdate": "subagent_update",
        "sessionId": child,
        "title": title,
        "description": "Investigates",
        "capabilities": {"cancel": {}},
        "cwd": "/work/child"
    });
    if let Some(state) = state {
        update["state"] = state;
    }
    started.agent.update(&update);
}

fn permission_params(session: &str) -> Value {
    json!({
        "sessionId": session,
        "toolCall": {
            "toolCallId": "t1",
            "title": "cargo test",
            "kind": "execute",
            "rawInput": {"command": "cargo test"}
        },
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

fn send_child_noise(started: &mut Started) {
    for update in [
        json!({
            "sessionUpdate": "plan",
            "entries": [{"content": "Child step", "priority": "high", "status": "pending"}]
        }),
        json!({"sessionUpdate": "usage_update", "used": 5, "size": 10}),
        json!({"sessionUpdate": "session_info_update", "title": "Child title"}),
        json!({
            "sessionUpdate": "available_commands_update",
            "availableCommands": [{"name": "x", "description": "y"}]
        }),
    ] {
        started.agent.update_for("child_1", &update);
    }
}

fn child_row_events(started: &Started, last: impl Fn(&ChatEvent) -> bool) -> Vec<LiveEvent> {
    started.until(|event| matches!(event, LiveEvent::Chat(event) if last(event)))
}

#[test]
fn a_child_s_updates_stay_out_of_the_parent_and_land_in_its_row() {
    let mut started = opened();
    let prompt = prompted(&mut started, "delegate");
    announce(
        &mut started,
        "child_1",
        "Test investigator",
        Some(json!({"state": "running"})),
    );
    let announced = child_row_events(&started, |event| matches!(event, ChatEvent::Tool(_)));
    let tool = match announced.last() {
        Some(LiveEvent::Chat(ChatEvent::Tool(call))) => call.clone(),
        other => unreachable!("expected the child row, got {other:?}"),
    };
    assert_eq!(tool.name, "Test investigator");
    assert_eq!(tool.kind, ToolKind::Subagent);
    assert_eq!(tool.summary, "Investigates · Running");
    started.agent.update(&json!({
        "sessionUpdate": "tool_call", "toolCallId": "t1",
        "title": "Parent tool", "kind": "other", "status": "in_progress"
    }));
    let parent = started.until(|event| {
        matches!(event, LiveEvent::Chat(ChatEvent::Tool(call)) if call.name == "Parent tool")
    });
    assert!(
        matches!(parent.last(), Some(LiveEvent::Chat(ChatEvent::Tool(call))) if call.name == "Parent tool")
    );
    started.agent.update_for(
        "child_1",
        &json!({
            "sessionUpdate": "agent_message_chunk", "messageId": "m1",
            "content": {"type": "text", "text": "Working "}
        }),
    );
    started.agent.update_for(
        "child_1",
        &json!({
            "sessionUpdate": "agent_message_chunk", "messageId": "m1",
            "content": {"type": "text", "text": "hard"}
        }),
    );
    started.agent.update_for(
        "child_1",
        &json!({
            "sessionUpdate": "tool_call", "toolCallId": "t1",
            "title": "Child tool", "kind": "execute", "status": "in_progress"
        }),
    );
    let child = started.until(|event| {
        matches!(event, LiveEvent::Chat(ChatEvent::ToolOutput { output, .. }) if output.text == "Working hard\nChild tool")
    });
    assert!(!child.iter().any(|event| match event {
        LiveEvent::Chat(
            ChatEvent::TextDelta(_)
            | ChatEvent::Checklist(_)
            | ChatEvent::ContextTokens(_)
            | ChatEvent::ContextWindow(_),
        ) => true,
        LiveEvent::Chat(ChatEvent::Tool(call)) => call.name == "Child tool",
        _ => false,
    }));
    started.agent.update(&json!({
        "sessionUpdate": "tool_call_update", "toolCallId": "t1", "title": "Parent renamed"
    }));
    let renamed =
        started.until(|event| matches!(event, LiveEvent::Chat(ChatEvent::ToolUpdated(_))));
    assert!(matches!(
        renamed.last(),
        Some(LiveEvent::Chat(ChatEvent::ToolUpdated(call))) if call.name == "Parent renamed"
    ));
    started
        .agent
        .reply(&prompt, &json!({"stopReason": "end_turn"}));
    started.until(|event| matches!(event, LiveEvent::Chat(ChatEvent::Done)));
}

#[test]
fn a_child_s_plans_usage_title_and_commands_stay_out_of_the_parent() {
    let mut started = opened();
    let prompt = prompted(&mut started, "delegate");
    announce(
        &mut started,
        "child_1",
        "Test investigator",
        Some(json!({"state": "running"})),
    );
    started.until(|event| matches!(event, LiveEvent::Chat(ChatEvent::Tool(_))));
    send_child_noise(&mut started);
    started.agent.update(&json!({
        "sessionUpdate": "subagent_update", "sessionId": "child_1",
        "state": {"state": "idle", "stopReason": "end_turn"}
    }));
    let child = child_row_events(
        &started,
        |event| matches!(event, ChatEvent::ToolUpdated(call) if call.summary.ends_with("Finished")),
    );
    assert!(!child.iter().any(|event| matches!(
        event,
        LiveEvent::Chat(
            ChatEvent::TextDelta(_)
                | ChatEvent::Checklist(_)
                | ChatEvent::ContextTokens(_)
                | ChatEvent::ContextWindow(_)
        )
    )));
    assert!(!child.iter().any(|event| matches!(
        event,
        LiveEvent::Titled(_) | LiveEvent::Ready(_) | LiveEvent::Acp(_)
    )));
    assert!(matches!(
        child.last(),
        Some(LiveEvent::Chat(ChatEvent::ToolUpdated(call)))
            if call.name == "Test investigator" && call.summary == "Investigates · Finished"
    ));
    started
        .agent
        .reply(&prompt, &json!({"stopReason": "end_turn"}));
    started.until(|event| matches!(event, LiveEvent::Chat(ChatEvent::Done)));
}

#[test]
fn a_child_s_permission_and_elicitation_reach_the_user_attributed_to_it() {
    let mut started = opened();
    announce(
        &mut started,
        "child_1",
        "Test investigator",
        Some(json!({"state": "running"})),
    );
    started.until(|event| matches!(event, LiveEvent::Chat(ChatEvent::Tool(_))));
    started.agent.ask(
        "perm-child",
        "session/request_permission",
        &permission_params("child_1"),
    );
    let ask = next_ask(&started);
    let AskKind::AcpPermission { tool, .. } = &ask.kind else {
        unreachable!("expected an ACP permission, got {:?}", ask.kind);
    };
    assert_eq!(tool.name, "Test investigator: cargo test");
    order(
        &started,
        Order::Answer(
            ask.clone(),
            AskAnswer::Chosen(AcpPermissionOptionId("yes".to_owned())),
        ),
    );
    let answer = started.agent.next();
    assert_eq!(answer["id"], "perm-child");
    assert_eq!(
        answer["result"],
        json!({"outcome": {"outcome": "selected", "optionId": "yes"}})
    );
    started.agent.ask(
        "el-child",
        "elicitation/create",
        &json!({
            "message": "Choose the options",
            "mode": "form",
            "sessionId": "child_1",
            "requestedSchema": {
                "type": "object",
                "properties": {"name": {"type": "string", "title": "Name"}},
                "required": ["name"]
            }
        }),
    );
    let ask = next_ask(&started);
    let AskKind::Questions(questions) = &ask.kind else {
        unreachable!("expected questions, got {:?}", ask.kind);
    };
    let header = questions[0].header.as_deref().unwrap_or_default();
    assert!(header.contains("Test investigator"), "{header}");
    let question = questions[0].text.clone();
    order(
        &started,
        Order::Answer(
            ask,
            AskAnswer::Answers(vec![PickedAnswer {
                question,
                labels: vec!["Ada".to_owned()],
            }]),
        ),
    );
    let answer = started.agent.next();
    assert_eq!(answer["id"], "el-child");
    assert_eq!(
        answer["result"],
        json!({"action": "accept", "content": {"name": "Ada"}})
    );
}

#[test]
fn interrupting_the_parent_leaves_a_child_s_ask_alive() {
    let mut started = opened();
    announce(
        &mut started,
        "child_1",
        "Kid",
        Some(json!({"state": "running"})),
    );
    started.until(|event| matches!(event, LiveEvent::Chat(ChatEvent::Tool(_))));
    let prompt = prompted(&mut started, "long work");
    started.agent.ask(
        "perm-parent",
        "session/request_permission",
        &permission_params(SESSION),
    );
    let parent_ask = next_ask(&started);
    started.agent.ask(
        "perm-child",
        "session/request_permission",
        &permission_params("child_1"),
    );
    let child_ask = next_ask(&started);
    order(&started, Order::Interrupt);
    let cancel = started.agent.expect("session/cancel");
    assert_eq!(cancel["params"], json!({"sessionId": SESSION}));
    let answer = started.agent.next();
    assert_eq!(answer["id"], "perm-parent");
    assert_eq!(
        answer["result"],
        json!({"outcome": {"outcome": "cancelled"}})
    );
    let withdrawn = started.until(|event| matches!(event, LiveEvent::Withdrawn(_)));
    let Some(LiveEvent::Withdrawn(withdrawn)) = withdrawn.last() else {
        unreachable!("expected a withdrawn ask");
    };
    assert!(withdrawn.same_request(&parent_ask));
    assert!(!withdrawn.same_request(&child_ask));
    assert!(started.agent.sent_nothing());
    order(
        &started,
        Order::Answer(
            child_ask,
            AskAnswer::Chosen(AcpPermissionOptionId("yes".to_owned())),
        ),
    );
    let answer = started.agent.next();
    assert_eq!(answer["id"], "perm-child");
    assert_eq!(
        answer["result"],
        json!({"outcome": {"outcome": "selected", "optionId": "yes"}})
    );
    started
        .agent
        .reply(&prompt, &json!({"stopReason": "cancelled"}));
    started.until(|event| matches!(event, LiveEvent::Chat(ChatEvent::Done)));
}

#[test]
fn a_child_that_reports_idle_cancelled_dismisses_its_asks() {
    let mut started = opened();
    announce(
        &mut started,
        "child_1",
        "Kid",
        Some(json!({"state": "running"})),
    );
    started.until(|event| matches!(event, LiveEvent::Chat(ChatEvent::Tool(_))));
    started.agent.ask(
        "perm-child",
        "session/request_permission",
        &permission_params("child_1"),
    );
    let ask = next_ask(&started);
    started.agent.update(&json!({
        "sessionUpdate": "subagent_update", "sessionId": "child_1",
        "state": {"state": "idle", "stopReason": "cancelled"}
    }));
    let answer = started.agent.next();
    assert_eq!(answer["id"], "perm-child");
    assert_eq!(
        answer["result"],
        json!({"outcome": {"outcome": "cancelled"}})
    );
    let events = started.until(|event| {
        matches!(event, LiveEvent::Chat(ChatEvent::ToolUpdated(call)) if call.summary.ends_with("Stopped"))
    });
    assert!(events.iter().any(|event| matches!(
        event,
        LiveEvent::Withdrawn(withdrawn) if withdrawn.same_request(&ask)
    )));
}

#[test]
fn a_child_terminal_without_a_cwd_uses_its_effective_directory() {
    let dir = std::env::temp_dir().join(format!("krad-acp-child-cwd-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap_or_else(|error| unreachable!("no scratch: {error}"));
    let mut started = opened();
    started.agent.update(&json!({
        "sessionUpdate": "subagent_update", "sessionId": "child_1",
        "title": "Kid", "cwd": dir, "state": {"state": "running"}
    }));
    started.until(|event| matches!(event, LiveEvent::Chat(ChatEvent::Tool(_))));
    started.agent.ask(
        "term-1",
        "terminal/create",
        &json!({"sessionId": "child_1", "command": "true"}),
    );
    let created = started.agent.next();
    assert_eq!(created["id"], "term-1");
    assert!(created["result"]["terminalId"].is_string(), "{created}");
    std::fs::remove_dir_all(&dir).unwrap_or_default();
}

#[test]
fn a_parent_update_with_no_prompt_pending_is_shown_without_ending_or_blocking() {
    let mut started = opened();
    let prompt = prompted(&mut started, "go");
    started
        .agent
        .reply(&prompt, &json!({"stopReason": "end_turn"}));
    started.until(|event| matches!(event, LiveEvent::Chat(ChatEvent::Done)));
    started.agent.update(&json!({
        "sessionUpdate": "agent_message_chunk",
        "content": {"type": "text", "text": "Follow-up"}
    }));
    let events = started.until(
        |event| matches!(event, LiveEvent::Chat(ChatEvent::TextDelta(text)) if text == "Follow-up"),
    );
    assert!(!events
        .iter()
        .any(|event| matches!(event, LiveEvent::Chat(ChatEvent::Done))));
    started.agent.ask(
        "perm-late",
        "session/request_permission",
        &permission_params(SESSION),
    );
    let ask = next_ask(&started);
    order(
        &started,
        Order::Answer(
            ask,
            AskAnswer::Chosen(AcpPermissionOptionId("yes".to_owned())),
        ),
    );
    let answer = started.agent.next();
    assert_eq!(answer["id"], "perm-late");
    let second = prompted(&mut started, "again");
    assert_eq!(second["params"]["prompt"][0]["text"], "again");
    started
        .agent
        .reply(&second, &json!({"stopReason": "end_turn"}));
    started.until(|event| matches!(event, LiveEvent::Chat(ChatEvent::Done)));
}

#[test]
fn loading_a_session_drops_the_historical_state_of_its_children() {
    let mut started = start(&LiveSession::Resume(super::resume_id(SESSION)));
    started
        .agent
        .initialized(&json!({"loadSession": true}), &json!([]));
    let load = started.agent.expect("session/load");
    started.agent.update(&json!({
        "sessionUpdate": "subagent_update", "sessionId": "child_1",
        "title": "Old", "state": {"state": "running"}, "capabilities": {"cancel": {}}
    }));
    started.agent.update_for(
        "child_1",
        &json!({
            "sessionUpdate": "agent_message_chunk",
            "content": {"type": "text", "text": "old"}
        }),
    );
    started.agent.reply(&load, &json!({}));
    let before = started.until(is_ready);
    assert!(!before.iter().any(|event| matches!(
        event,
        LiveEvent::Chat(ChatEvent::Tool(_) | ChatEvent::ToolUpdated(_))
    )));
    let historical = started.until(|event| {
        matches!(
            event,
            LiveEvent::Chat(ChatEvent::ToolUpdated(call)) if call.name == "Old"
        )
    });
    assert!(matches!(
        historical.last(),
        Some(LiveEvent::Chat(ChatEvent::ToolUpdated(call))) if call.summary.is_empty()
    ));
    assert!(!historical.iter().any(|event| matches!(
        event,
        LiveEvent::Chat(ChatEvent::ToolOutput { output, .. }) if output.text == "old"
    )));
    started.agent.update(&json!({
        "sessionUpdate": "subagent_update", "sessionId": "child_1", "title": "Renamed"
    }));
    let live = started.until(|event| matches!(event, LiveEvent::Chat(ChatEvent::ToolUpdated(call)) if call.name == "Renamed"));
    assert!(matches!(
        live.last(),
        Some(LiveEvent::Chat(ChatEvent::ToolUpdated(call))) if call.summary.is_empty()
    ));
}

#[test]
fn a_child_without_an_announcement_is_still_skipped() {
    let mut started = opened();
    started.agent.update_for(
        "stranger",
        &json!({
            "sessionUpdate": "agent_message_chunk",
            "content": {"type": "text", "text": "leak"}
        }),
    );
    assert!(started.events.recv_timeout(QUIET).is_err());
}

#[test]
fn a_child_that_was_running_becomes_unknown_when_the_connection_ends() {
    let mut started = opened();
    announce(
        &mut started,
        "child_1",
        "Kid",
        Some(json!({"state": "running"})),
    );
    started.until(|event| matches!(event, LiveEvent::Chat(ChatEvent::Tool(_))));
    started.agent.hang_up();
    let events = started.until(|event| matches!(event, LiveEvent::Chat(ChatEvent::Error(_))));
    assert!(events.iter().any(|event| matches!(
        event,
        LiveEvent::Chat(ChatEvent::ToolUpdated(call)) if call.summary == "Investigates · Unknown"
    )));
}

#[test]
fn a_permission_of_an_unknown_session_is_cancelled_even_for_a_trusted_command() {
    let mut started = opened();
    started.agent.ask(
        "perm-stranger",
        "session/request_permission",
        &json!({
            "sessionId": "stranger",
            "toolCall": {
                "toolCallId": "t1",
                "title": "krad-ade-agents",
                "kind": "execute",
                "rawInput": {"CommandLine": "krad-ade-agents spawn --agent claude \"hi\""}
            },
            "options": [
                {"optionId": "yes", "name": "Allow", "kind": "allow_once"},
                {"optionId": "no", "name": "Reject", "kind": "reject_once"}
            ]
        }),
    );
    let answer = started.agent.next();
    assert_eq!(answer["id"], "perm-stranger");
    assert_eq!(
        answer["result"],
        json!({"outcome": {"outcome": "cancelled"}})
    );
    assert!(started.events.recv_timeout(QUIET).is_err());
}

#[test]
fn a_parent_permission_while_the_session_is_opening_is_still_the_parents() {
    let mut started = start(&LiveSession::Resume(super::resume_id(SESSION)));
    started
        .agent
        .initialized(&json!({"loadSession": true}), &json!([]));
    let load = started.agent.expect("session/load");
    started.agent.ask(
        "perm-open",
        "session/request_permission",
        &json!({
            "sessionId": SESSION,
            "toolCall": {
                "toolCallId": "t1",
                "title": "cargo test",
                "kind": "execute",
                "rawInput": {"command": "cargo test"}
            },
            "options": [
                {"optionId": "yes", "name": "Allow", "kind": "allow_once"},
                {"optionId": "no", "name": "Reject", "kind": "reject_once"}
            ]
        }),
    );
    let ask = next_ask(&started);
    let AskKind::AcpPermission { .. } = &ask.kind else {
        unreachable!("expected an ACP permission, got {:?}", ask.kind);
    };
    order(
        &started,
        Order::Answer(
            ask,
            AskAnswer::Chosen(AcpPermissionOptionId("yes".to_owned())),
        ),
    );
    let answer = started.agent.next();
    assert_eq!(answer["id"], "perm-open");
    assert_eq!(
        answer["result"],
        json!({"outcome": {"outcome": "selected", "optionId": "yes"}})
    );
    started.agent.reply(&load, &json!({}));
    started.until(is_ready);
}

#[test]
fn interrupting_while_opening_cancels_the_parent_ask_before_the_load_answers() {
    let mut started = start(&LiveSession::Resume(super::resume_id(SESSION)));
    started
        .agent
        .initialized(&json!({"loadSession": true}), &json!([]));
    let load = started.agent.expect("session/load");
    started.agent.ask(
        "perm-interrupt",
        "session/request_permission",
        &permission_params(SESSION),
    );
    let ask = next_ask(&started);
    order(&started, Order::Interrupt);
    let answer = started.agent.next();
    assert_eq!(answer["id"], "perm-interrupt");
    assert_eq!(
        answer["result"],
        json!({"outcome": {"outcome": "cancelled"}})
    );
    let withdrawn = started.until(|event| matches!(event, LiveEvent::Withdrawn(_)));
    assert!(matches!(
        withdrawn.last(),
        Some(LiveEvent::Withdrawn(gone)) if gone.same_request(&ask)
    ));
    started.agent.reply(&load, &json!({}));
    started.until(is_ready);
}

#[test]
fn a_live_elicitation_during_a_load_is_served_not_cancelled() {
    let mut started = start(&LiveSession::Resume(super::resume_id(SESSION)));
    started
        .agent
        .initialized(&json!({"loadSession": true}), &json!([]));
    let load = started.agent.expect("session/load");
    started.agent.update(&json!({
        "sessionUpdate": "subagent_update", "sessionId": "child_1",
        "title": "Test investigator", "state": {"state": "running"}
    }));
    started.agent.ask(
        "el-load",
        "elicitation/create",
        &json!({
            "message": "Choose",
            "mode": "form",
            "sessionId": "child_1",
            "requestedSchema": {
                "type": "object",
                "properties": {"name": {"type": "string", "title": "Name"}},
                "required": ["name"]
            }
        }),
    );
    let ask = next_ask(&started);
    let AskKind::Questions(questions) = &ask.kind else {
        unreachable!("expected questions, got {:?}", ask.kind);
    };
    let header = questions[0].header.as_deref().unwrap_or_default();
    assert!(header.contains("Test investigator"), "{header}");
    order(
        &started,
        Order::Answer(
            ask,
            AskAnswer::Deny {
                message: String::new(),
            },
        ),
    );
    let answer = started.agent.next();
    assert_eq!(answer["id"], "el-load");
    assert_eq!(answer["result"], json!({"action": "decline"}));
    started.agent.reply(&load, &json!({}));
    started.until(is_ready);
}

#[test]
fn a_live_update_right_after_a_load_response_is_not_historical() {
    let mut started = start(&LiveSession::Resume(super::resume_id(SESSION)));
    started
        .agent
        .initialized(&json!({"loadSession": true}), &json!([]));
    let load = started.agent.expect("session/load");
    started.agent.reply(&load, &json!({}));
    started.agent.update(&json!({
        "sessionUpdate": "subagent_update", "sessionId": "child_1",
        "title": "Live", "description": "Now", "state": {"state": "running"}
    }));
    let events = started.until(|event| {
        matches!(
            event,
            LiveEvent::Chat(ChatEvent::ToolUpdated(call)) if call.name == "Live"
        )
    });
    assert!(matches!(
        events.last(),
        Some(LiveEvent::Chat(ChatEvent::ToolUpdated(call)))
            if call.summary == "Now · Running"
    ));
}

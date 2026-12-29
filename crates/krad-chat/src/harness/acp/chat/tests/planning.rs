use krad_domain::{AskAnswer, AskKind, ChatEvent, PermissionMode, Prompt};
use serde_json::{json, Value};
use std::path::PathBuf;

use super::fake::{order, start, start_importing, Started, SESSION};
use super::{fresh, is_ready, prompted, resume_id};
use crate::live::control::{LiveEvent, ToolAsk};
use crate::live::{LiveSession, Order};

const PLAN: &str = "# Plan\n1. Add hello.txt\n";

fn modes(current: &str) -> Value {
    json!([{"id": "mode", "name": "Mode", "category": "mode", "type": "select", "currentValue": current,
        "options": [{"value": "default", "name": "Default"}, {"value": "accept-edits", "name": "Accept edits"}, {"value": "plan", "name": "Plan"}]}])
}

fn plan_file(name: &str) -> PathBuf {
    let folder = std::env::temp_dir().join(format!("krad-acp-plan-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&folder)
        .and_then(|()| std::fs::write(folder.join("plan.md"), PLAN))
        .unwrap_or_else(|error| unreachable!("no plan file: {error}"));
    folder.join("plan.md")
}

fn is_done(event: &LiveEvent) -> bool {
    matches!(event, LiveEvent::Chat(ChatEvent::Done))
}

fn started_in(mode: &str) -> Started {
    let mut started = start(&fresh());
    started
        .agent
        .initialized(&json!({"_meta": {"antigravity": {}}}), &json!([]));
    let new = started.agent.expect("session/new");
    started.agent.reply(
        &new,
        &json!({"sessionId": SESSION, "configOptions": modes(mode)}),
    );
    started.until(is_ready);
    started
}

fn proposes(started: &mut Started, name: &str) {
    let prompt = prompted(started, "plan it");
    started.agent.update(&json!({
        "sessionUpdate": "tool_call_update", "toolCallId": "c1", "title": "plan.md", "kind": "edit", "status": "completed",
        "rawInput": {"Path": plan_file(name), "Content": PLAN, "ArtifactMetadata": {"RequestFeedback": true}}
    }));
    started
        .agent
        .reply(&prompt, &json!({"stopReason": "end_turn"}));
}

fn asked(started: &Started) -> Box<ToolAsk> {
    let events = started.until(|event| matches!(event, LiveEvent::Ask(_)) || is_done(event));
    match events.into_iter().last() {
        Some(LiveEvent::Ask(ask)) => ask,
        other => unreachable!("expected the plan to be asked about, got {other:?}"),
    }
}

#[test]
fn an_approved_plan_leaves_plan_mode_and_goes_on_in_the_same_turn() {
    let mut started = started_in("plan");
    proposes(&mut started, "approved");
    let ask = asked(&started);
    assert_eq!(
        ask.kind,
        AskKind::Plan {
            plan: PLAN.to_owned()
        }
    );
    assert!(!ask.can_allow_always());
    let mode = PermissionMode::AcceptEdits;
    order(
        &started,
        Order::Answer(ask, AskAnswer::ApprovePlan { mode }),
    );
    let set = started.agent.expect("session/set_config_option");
    assert_eq!(set["params"]["value"], "accept-edits");
    assert!(started.agent.sent_nothing());
    started
        .agent
        .reply(&set, &json!({"configOptions": modes("accept-edits")}));
    let go = started.agent.expect("session/prompt");
    assert_eq!(
        go["params"]["prompt"][0]["text"],
        "The plan is approved. Proceed with it."
    );
    started.agent.reply(&go, &json!({"stopReason": "end_turn"}));
    let rest = started.until(is_done);
    assert!(!rest.iter().any(|event| matches!(event, LiveEvent::Ask(_))));
}

#[test]
fn feedback_on_a_plan_goes_back_to_the_agent_in_plan_mode() {
    let mut started = started_in("plan");
    proposes(&mut started, "feedback");
    let message = "Call it bye.txt".to_owned();
    order(
        &started,
        Order::Answer(asked(&started), AskAnswer::Deny { message }),
    );
    let again = started.agent.expect("session/prompt");
    assert_eq!(again["params"]["prompt"][0]["text"], "Call it bye.txt");
}

#[test]
fn a_plan_ask_ends_the_turn_when_stopped_or_turned_down_without_words() {
    for (name, answer) in [
        ("stopped", None),
        (
            "silent",
            Some(AskAnswer::Deny {
                message: " ".into(),
            }),
        ),
    ] {
        let mut started = started_in("plan");
        proposes(&mut started, name);
        let ask = asked(&started);
        order(
            &started,
            answer.map_or(Order::Interrupt, |answer| Order::Answer(ask, answer)),
        );
        started.until(is_done);
        assert!(started.agent.sent_nothing());
    }
}

#[test]
fn an_artifact_written_out_of_plan_mode_is_not_asked_about() {
    let mut started = started_in("default");
    proposes(&mut started, "default");
    let events = started.until(is_done);
    assert!(!events
        .iter()
        .any(|event| matches!(event, LiveEvent::Ask(_))));
}

#[test]
fn a_replayed_artifact_during_import_does_not_become_a_plan_ask() {
    let path = plan_file("replayed");
    let mut started = start_importing(&LiveSession::Resume(resume_id(SESSION)));
    started.agent.initialized(
        &json!({
            "loadSession": true,
            "sessionCapabilities": {"resume": {}},
            "_meta": {"antigravity": {}}
        }),
        &json!([]),
    );
    let load = started.agent.expect("session/load");
    started.agent.update(&json!({
        "sessionUpdate": "tool_call_update",
        "toolCallId": "c1",
        "title": "plan.md",
        "kind": "edit",
        "status": "completed",
        "rawInput": {
            "Path": path,
            "Content": PLAN,
            "ArtifactMetadata": {"RequestFeedback": true}
        }
    }));
    started.agent.reply(
        &load,
        &json!({
            "modes": {
                "currentModeId": "plan",
                "availableModes": [
                    {"id": "plan", "name": "Plan"},
                    {"id": "default", "name": "Default"}
                ]
            }
        }),
    );
    started.until(|event| matches!(event, LiveEvent::ReplayEnded));
    order(&started, Order::Send(Prompt::from("go on")));
    let prompt = started.agent.expect("session/prompt");
    started
        .agent
        .reply(&prompt, &json!({"stopReason": "end_turn"}));
    let events = started
        .until(|event| matches!(event, LiveEvent::Ask(_) | LiveEvent::Chat(ChatEvent::Done)));
    assert!(
        matches!(events.last(), Some(LiveEvent::Chat(ChatEvent::Done))),
        "{events:?}"
    );
    assert!(!events
        .iter()
        .any(|event| matches!(event, LiveEvent::Ask(_))));
}

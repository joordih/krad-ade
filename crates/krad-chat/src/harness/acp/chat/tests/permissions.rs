use krad_domain::{ChatEvent, Effort, PermissionMode, Prompt};
use serde_json::{json, Value};

use super::fake::{order, start, start_permitted, Started, SESSION};
use super::{fresh, opened, prompted};
use crate::live::control::{AcpEvent, LiveEvent};
use crate::live::Order;

fn session() -> Value {
    json!({"sessionId": SESSION,
        "modes": {"currentModeId": "default", "availableModes": [
            {"id": "default", "name": "Default"},
            {"id": "autoEdit", "name": "Accept edits"},
            {"id": "plan", "name": "Plan"}]},
        "configOptions": [{"id": "effort", "name": "Effort", "category": "thought_level", "type": "select",
            "currentValue": "low", "options": [{"value": "low", "name": "Low"}, {"value": "high", "name": "High"}]}]})
}

fn sets_mode(started: &mut Started, mode: &str) {
    let set = started.agent.expect("session/set_mode");
    assert_eq!(set["params"], json!({"sessionId": SESSION, "modeId": mode}));
    started.agent.reply(&set, &json!({}));
}

fn finishes_a_turn(started: &mut Started) {
    let prompt = prompted(started, "hi");
    started
        .agent
        .reply(&prompt, &json!({"stopReason": "end_turn"}));
    started.until(|event| matches!(event, LiveEvent::Chat(ChatEvent::Done)));
}

#[test]
fn a_permission_becomes_the_mode_the_agent_has_for_it() {
    let mut started = start(&fresh());
    opened(&mut started, &session());
    order(&started, Order::Mode(PermissionMode::Plan));
    sets_mode(&mut started, "plan");
    order(&started, Order::Mode(PermissionMode::AcceptEdits));
    sets_mode(&mut started, "autoEdit");
}

#[test]
fn a_permission_the_agent_lacks_changes_nothing() {
    let mut started = start(&fresh());
    opened(&mut started, &session());
    order(&started, Order::Mode(PermissionMode::BypassPermissions));
    finishes_a_turn(&mut started);
}

#[test]
fn a_chat_starts_in_the_mode_of_its_permission() {
    let mut started = start_permitted(&fresh(), PermissionMode::Plan);
    started.agent.initialized(&json!({}), &json!([]));
    let new = started.agent.expect("session/new");
    started.agent.reply(&new, &session());
    sets_mode(&mut started, "plan");
}

#[test]
fn choices_made_before_the_session_opens_are_kept_for_it() {
    let mut started = start(&fresh());
    started.agent.initialized(&json!({}), &json!([]));
    let new = started.agent.expect("session/new");
    order(&started, Order::Mode(PermissionMode::Plan));
    order(&started, Order::Effort(Some(Effort::High)));
    started.agent.reply(&new, &session());
    sets_mode(&mut started, "plan");
    let set = started.agent.expect("session/set_config_option");
    assert_eq!(
        set["params"],
        json!({"sessionId": SESSION, "configId": "effort", "value": "high"})
    );
}

#[test]
fn a_prompt_waits_for_the_starting_mode_and_not_for_another_answer() {
    let mut started = start_permitted(&fresh(), PermissionMode::Plan);
    opened(&mut started, &session());
    let mode = started.agent.expect("session/set_mode");
    order(&started, Order::Effort(Some(Effort::High)));
    let effort = started.agent.expect("session/set_config_option");
    order(&started, Order::Send(Prompt::from("hi")));
    let session = session();
    started
        .agent
        .reply(&effort, &json!({"configOptions": session["configOptions"]}));
    started.until(|event| matches!(event, LiveEvent::Acp(AcpEvent::Options(_))));
    assert!(started.agent.sent_nothing());
    started.agent.reply(&mode, &json!({}));
    started.agent.expect("session/prompt");
}

#[test]
fn an_effort_sets_the_option_of_the_agent() {
    let mut started = start(&fresh());
    opened(&mut started, &session());
    order(&started, Order::Effort(Some(Effort::High)));
    let set = started.agent.expect("session/set_config_option");
    assert_eq!(
        set["params"],
        json!({"sessionId": SESSION, "configId": "effort", "value": "high"})
    );
}

fn shown_mode(started: &Started) -> String {
    let events = started.until(|event| matches!(event, LiveEvent::Acp(AcpEvent::Modes(_))));
    match events.last() {
        Some(LiveEvent::Acp(AcpEvent::Modes(modes))) => modes.current.0.clone(),
        other => unreachable!("expected the modes, got {other:?}"),
    }
}

#[test]
fn going_back_before_the_agent_answers_ends_in_the_last_mode_chosen() {
    let mut started = start(&fresh());
    opened(&mut started, &session());
    order(&started, Order::Mode(PermissionMode::Plan));
    order(&started, Order::Mode(PermissionMode::Manual));
    sets_mode(&mut started, "plan");
    assert_eq!(shown_mode(&started), "default");
    sets_mode(&mut started, "default");
    assert_eq!(shown_mode(&started), "default");
}

#[test]
fn a_refused_mode_shows_the_one_the_agent_still_runs() {
    let mut started = start(&fresh());
    opened(&mut started, &session());
    order(&started, Order::Mode(PermissionMode::Plan));
    let set = started.agent.expect("session/set_mode");
    started.agent.fail(&set, -32602, "not now");
    assert_eq!(shown_mode(&started), "default");
}

#[test]
fn a_refused_starting_mode_shows_the_one_the_agent_still_runs() {
    let mut started = start_permitted(&fresh(), PermissionMode::Plan);
    opened(&mut started, &session());
    let set = started.agent.expect("session/set_mode");
    started.agent.fail(&set, -32602, "not now");
    assert_eq!(shown_mode(&started), "default");
}

#[test]
fn a_refused_mode_is_dropped_while_another_choice_is_unanswered() {
    let mut started = start(&fresh());
    opened(&mut started, &session());
    order(&started, Order::Mode(PermissionMode::Plan));
    order(&started, Order::Effort(Some(Effort::High)));
    let mode = started.agent.expect("session/set_mode");
    started.agent.expect("session/set_config_option");
    started.agent.fail(&mode, -32602, "not now");
    assert_eq!(shown_mode(&started), "default");
}

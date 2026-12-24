use krad_domain::{
    AcpConfigOptionId, AcpConfigValue, AcpModelId, AcpOptionRole, ChatEvent, Prompt,
};
use serde_json::{json, Value};

use super::super::AcpWanted;
use super::fake::{order, start, start_choosing, start_wanting, Started, CWD, SESSION};
use super::{fresh, is_ready};
use crate::live::control::{AcpEvent, LiveEvent};
use crate::live::{AcpOrder, Order};

fn config(current_fast: bool) -> Value {
    json!([
        {"id": "mode", "name": "Mode", "category": "mode", "type": "select", "currentValue": "default",
         "options": [{"value": "default", "name": "Default"}, {"value": "plan", "name": "Plan"}]},
        {"id": "effort", "name": "Effort", "category": "thought_level", "type": "select", "currentValue": "low",
         "options": [{"value": "low", "name": "Low"}, {"value": "high", "name": "High"}]},
        {"id": "fast", "name": "Fast mode", "category": "model_config", "type": "boolean", "currentValue": current_fast},
        {"id": "future", "name": "Future", "type": "colour", "currentValue": "red"}
    ])
}

fn open_session(started: &mut Started, config_options: &Value) -> Vec<LiveEvent> {
    started.agent.initialized(&json!({}), &json!([]));
    let new = started.agent.expect("session/new");
    started.agent.reply(
        &new,
        &json!({"sessionId": SESSION, "configOptions": config_options}),
    );
    started.until(is_ready)
}

#[test]
fn boolean_config_options_are_offered_as_on_off_and_set_with_their_type() {
    let mut started = start(&fresh());
    let events = open_session(&mut started, &config(true));
    let options = events
        .iter()
        .find_map(|event| match event {
            LiveEvent::Acp(AcpEvent::Options(options)) => Some(options.clone()),
            _ => None,
        })
        .unwrap_or_else(|| unreachable!("the options are offered"));
    assert_eq!(options.len(), 2);
    let fast = options
        .iter()
        .find(|option| option.id.0 == "fast")
        .unwrap_or_else(|| unreachable!("the boolean is offered"));
    assert_eq!(fast.current.0, krad_domain::SWITCH_ON);
    assert_eq!(fast.role(), AcpOptionRole::Fast);
    let values: Vec<&str> = fast
        .choices
        .iter()
        .map(|choice| choice.value.0.as_str())
        .collect();
    assert_eq!(values, [krad_domain::SWITCH_ON, krad_domain::SWITCH_OFF]);
    let names: Vec<&str> = fast
        .choices
        .iter()
        .map(|choice| choice.name.as_str())
        .collect();
    assert_eq!(names, ["On", "Off"]);
    assert!(options.iter().all(|option| option.id.0 != "future"));

    order(
        &started,
        Order::Acp(AcpOrder::Option(
            AcpConfigOptionId("fast".to_owned()),
            AcpConfigValue(krad_domain::SWITCH_OFF.to_owned()),
        )),
    );
    let set = started.agent.expect("session/set_config_option");
    assert_eq!(
        set["params"],
        json!({"sessionId": SESSION, "configId": "fast", "type": "boolean", "value": false})
    );
    started
        .agent
        .reply(&set, &json!({"configOptions": config(false)}));
    let events = started.until(|event| matches!(event, LiveEvent::Acp(AcpEvent::Options(_))));
    assert!(matches!(
        events.last(),
        Some(LiveEvent::Acp(AcpEvent::Options(options)))
            if options.iter().any(|option| option.id.0 == "fast" && option.current.0 == krad_domain::SWITCH_OFF)
    ));

    order(
        &started,
        Order::Acp(AcpOrder::Option(
            AcpConfigOptionId("effort".to_owned()),
            AcpConfigValue("high".to_owned()),
        )),
    );
    let set = started.agent.expect("session/set_config_option");
    assert_eq!(
        set["params"],
        json!({"sessionId": SESSION, "configId": "effort", "value": "high"})
    );
    assert!(set["params"].get("type").is_none());
    started
        .agent
        .reply(&set, &json!({"configOptions": config(false)}));
    started.until(|event| matches!(event, LiveEvent::Acp(AcpEvent::Options(_))));
}

#[test]
fn a_wanted_boolean_is_applied_with_its_wire_type_before_the_first_prompt() {
    let wanted = AcpWanted {
        options: vec![(
            AcpConfigOptionId("fast".to_owned()),
            AcpConfigValue(krad_domain::SWITCH_ON.to_owned()),
        )],
        ..AcpWanted::default()
    };
    let mut started = start_choosing(&fresh(), None, wanted);
    open_session(&mut started, &config(false));
    order(&started, Order::Send(Prompt::from("hello")));
    let set = started.agent.expect("session/set_config_option");
    assert_eq!(
        set["params"],
        json!({"sessionId": SESSION, "configId": "fast", "type": "boolean", "value": true})
    );
    started
        .agent
        .reply(&set, &json!({"configOptions": config(true)}));
    let prompt = started.agent.expect("session/prompt");
    assert_eq!(prompt["params"]["sessionId"], SESSION);
    started
        .agent
        .reply(&prompt, &json!({"stopReason": "end_turn"}));
    started.until(|event| matches!(event, LiveEvent::Chat(ChatEvent::Done)));
}

#[test]
fn a_boolean_option_update_switches_the_offered_value() {
    let mut started = start(&fresh());
    open_session(&mut started, &config(false));
    started.agent.update(&json!({
        "sessionUpdate": "config_option_update",
        "configOptions": config(true)
    }));
    let events = started.until(|event| matches!(event, LiveEvent::Acp(AcpEvent::Options(_))));
    assert!(matches!(
        events.last(),
        Some(LiveEvent::Acp(AcpEvent::Options(options)))
            if options.iter().any(|option| option.id.0 == "fast" && option.current.0 == krad_domain::SWITCH_ON)
    ));
}

fn session_config(mode: &str, effort: &str, fast: bool) -> Value {
    json!([
        {"id": "mode", "name": "Mode", "category": "mode", "type": "select", "currentValue": mode,
         "options": [{"value": "default", "name": "Default"}, {"value": "plan", "name": "Plan"}]},
        {"id": "effort", "name": "Effort", "category": "thought_level", "type": "select",
         "currentValue": effort,
         "options": [{"value": "low", "name": "Low"}, {"value": "high", "name": "High"}]},
        {"id": "fast", "name": "Fast mode", "category": "model_config", "type": "boolean",
         "currentValue": fast}
    ])
}

fn early_wanted() -> AcpWanted {
    AcpWanted {
        mode: Some(krad_domain::AcpModeId("plan".to_owned())),
        options: vec![
            (
                AcpConfigOptionId("effort".to_owned()),
                AcpConfigValue("high".to_owned()),
            ),
            (
                AcpConfigOptionId("fast".to_owned()),
                AcpConfigValue(krad_domain::SWITCH_ON.to_owned()),
            ),
        ],
        effort: None,
    }
}

#[test]
fn early_choices_ride_in_initial_config_options_when_options_are_advertised() {
    let mut started = start_choosing(&fresh(), None, early_wanted());
    started
        .agent
        .initialized(&json!({"sessionCapabilities": {"options": {}}}), &json!([]));
    let options = started.agent.expect("session/options");
    assert_eq!(options["params"], json!({"cwd": CWD}));
    started.agent.reply(
        &options,
        &json!({"configOptions": session_config("default", "low", false)}),
    );
    let new = started.agent.expect("session/new");
    assert_eq!(
        new["params"]["configOptions"],
        json!([
            {"configId": "mode", "value": "plan"},
            {"configId": "effort", "value": "high"},
            {"configId": "fast", "type": "boolean", "value": true}
        ])
    );
    started.agent.reply(
        &new,
        &json!({
            "sessionId": SESSION,
            "configOptions": session_config("plan", "high", true)
        }),
    );
    let events = started.until(is_ready);
    assert!(events.iter().any(|event| matches!(
        event,
        LiveEvent::Acp(AcpEvent::Options(options)) if options.iter().any(|option| option.id.0 == "fast" && option.current.0 == krad_domain::SWITCH_ON)
    )));
    order(&started, Order::Send(Prompt::from("hello")));
    let prompt = started.agent.expect("session/prompt");
    assert_eq!(prompt["params"]["sessionId"], SESSION);
    started
        .agent
        .reply(&prompt, &json!({"stopReason": "end_turn"}));
    started.until(|event| matches!(event, LiveEvent::Chat(ChatEvent::Done)));
}

#[test]
fn initial_config_options_are_not_sent_without_the_options_capability() {
    let mut started = start_choosing(&fresh(), None, early_wanted());
    started.agent.initialized(&json!({}), &json!([]));
    let new = started.agent.expect("session/new");
    assert!(new["params"].get("configOptions").is_none());
    started.agent.reply(
        &new,
        &json!({
            "sessionId": SESSION,
            "configOptions": session_config("default", "low", false)
        }),
    );
    started.until(is_ready);
}

#[test]
fn an_early_model_choice_rides_in_initial_config_options_when_it_is_a_config_option() {
    let mut started = start_wanting(&fresh(), Some(AcpModelId("opus".to_owned())));
    started
        .agent
        .initialized(&json!({"sessionCapabilities": {"options": {}}}), &json!([]));
    let options = started.agent.expect("session/options");
    assert_eq!(options["params"], json!({"cwd": CWD}));
    started.agent.reply(
        &options,
        &json!({
            "configOptions": [
                {"id": "mode", "name": "Mode", "category": "mode", "type": "select",
                 "currentValue": "default",
                 "options": [{"value": "default", "name": "Default"}]},
                {"id": "model", "name": "Model", "category": "model", "type": "select",
                 "currentValue": "sonnet",
                 "options": [{"value": "sonnet", "name": "Sonnet"}, {"value": "opus", "name": "Opus"}]}
            ]
        }),
    );
    let new = started.agent.expect("session/new");
    assert_eq!(
        new["params"]["configOptions"],
        json!([{"configId": "model", "value": "opus"}])
    );
    started.agent.reply(
        &new,
        &json!({
            "sessionId": SESSION,
            "configOptions": [
                {"id": "mode", "name": "Mode", "category": "mode", "type": "select",
                 "currentValue": "default",
                 "options": [{"value": "default", "name": "Default"}]},
                {"id": "model", "name": "Model", "category": "model", "type": "select",
                 "currentValue": "opus",
                 "options": [{"value": "sonnet", "name": "Sonnet"}, {"value": "opus", "name": "Opus"}]}
            ]
        }),
    );
    started.until(is_ready);
    order(&started, Order::Send(Prompt::from("hello")));
    let prompt = started.agent.expect("session/prompt");
    assert_eq!(prompt["params"]["sessionId"], SESSION);
    started
        .agent
        .reply(&prompt, &json!({"stopReason": "end_turn"}));
    started.until(|event| matches!(event, LiveEvent::Chat(ChatEvent::Done)));
}

#[test]
fn a_model_that_is_not_a_config_option_keeps_the_later_fallback() {
    let mut started = start_wanting(&fresh(), Some(AcpModelId("opus".to_owned())));
    started
        .agent
        .initialized(&json!({"sessionCapabilities": {"options": {}}}), &json!([]));
    let options = started.agent.expect("session/options");
    started.agent.reply(
        &options,
        &json!({
            "configOptions": [
                {"id": "mode", "name": "Mode", "category": "mode", "type": "select",
                 "currentValue": "default",
                 "options": [{"value": "default", "name": "Default"}]}
            ]
        }),
    );
    let new = started.agent.expect("session/new");
    assert!(new["params"].get("configOptions").is_none());
    started.agent.reply(
        &new,
        &json!({
            "sessionId": SESSION,
            "models": {
                "currentModelId": "sonnet",
                "availableModels": [
                    {"modelId": "sonnet", "name": "Sonnet"},
                    {"modelId": "opus", "name": "Opus"}
                ]
            }
        }),
    );
    started.until(is_ready);
    let set = started.agent.expect("session/set_model");
    assert_eq!(
        set["params"],
        json!({"sessionId": SESSION, "modelId": "opus"})
    );
    started.agent.reply(&set, &json!({}));
    let events = started.until(|event| matches!(event, LiveEvent::Chat(ChatEvent::Model(_))));
    assert!(matches!(
        events.last(),
        Some(LiveEvent::Chat(ChatEvent::Model(name))) if name == "Opus"
    ));
}

#[test]
fn an_empty_wanted_set_does_not_ask_for_options_before_the_session() {
    let mut started = start_choosing(&fresh(), None, AcpWanted::default());
    started
        .agent
        .initialized(&json!({"sessionCapabilities": {"options": {}}}), &json!([]));
    let new = started.agent.expect("session/new");
    assert!(new["params"].get("configOptions").is_none());
    started.agent.reply(&new, &json!({"sessionId": SESSION}));
    started.until(is_ready);
}

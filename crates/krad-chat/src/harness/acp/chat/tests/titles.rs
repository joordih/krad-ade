use serde_json::json;

use super::fake::{order, start, Started, SESSION};
use super::{fresh, is_ready};
use crate::live::control::{AcpEvent, LiveEvent};
use crate::live::{AcpOrder, Order};

fn opened(capabilities: &serde_json::Value) -> Started {
    let mut started = start(&fresh());
    started.agent.initialized(capabilities, &json!([]));
    let new = started.agent.expect("session/new");
    started.agent.reply(&new, &json!({"sessionId": SESSION}));
    started.until(is_ready);
    started
}

fn title_order(started: &Started, title: &str, request: u64) {
    order(
        started,
        Order::Acp(AcpOrder::Title {
            title: title.to_owned(),
            request,
        }),
    );
}

#[test]
fn a_user_rename_asks_the_agent_and_reports_the_stored_title() {
    let mut started = opened(&json!({"sessionCapabilities": {"title": {}}}));
    title_order(&started, "Investigate OAuth timeout", 7);
    let set = started.agent.expect("session/set_title");
    assert_eq!(
        set["params"],
        json!({"sessionId": SESSION, "title": "Investigate OAuth timeout"})
    );
    started
        .agent
        .reply(&set, &json!({"title": "Investigate OAuth timeout"}));
    assert_eq!(
        started.event(),
        LiveEvent::Acp(AcpEvent::Titled {
            request: 7,
            outcome: Ok("Investigate OAuth timeout".to_owned()),
        })
    );
}

#[test]
fn the_agent_s_normalised_title_is_what_comes_back() {
    let mut started = opened(&json!({"sessionCapabilities": {"title": {}}}));
    title_order(&started, "  Fix   the race  ", 1);
    let set = started.agent.expect("session/set_title");
    started.agent.reply(&set, &json!({"title": "Fix the race"}));
    assert_eq!(
        started.event(),
        LiveEvent::Acp(AcpEvent::Titled {
            request: 1,
            outcome: Ok("Fix the race".to_owned()),
        })
    );
}

#[test]
fn a_refused_title_is_not_a_chat_error() {
    let mut started = opened(&json!({"sessionCapabilities": {"title": {}}}));
    title_order(&started, "bad", 2);
    let set = started.agent.expect("session/set_title");
    started.agent.fail(&set, -32602, "Invalid title");
    let event = started.event();
    assert!(
        matches!(
            event,
            LiveEvent::Acp(AcpEvent::Titled {
                request: 2,
                outcome: Err(_)
            })
        ),
        "{event:?}"
    );
    assert!(started.agent.sent_nothing());
}

#[test]
fn an_agent_without_the_title_capability_is_not_sent_the_rename() {
    let started = opened(&json!({}));
    title_order(&started, "Ignored", 3);
    assert!(started.agent.sent_nothing());
    assert!(started.events.try_recv().is_err());
}

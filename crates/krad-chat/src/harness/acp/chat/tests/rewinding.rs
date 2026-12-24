use krad_domain::{ChatEvent, RewindId, RewindPoint, RewindScope};
use serde_json::{json, Value};

use super::fake::{order, start, Started, CWD, SESSION};
use super::{fresh, is_ready, prompted, resume_id};
use crate::live::control::LiveEvent;
use crate::live::rewind::{RewindError, RewindRequest, Rewound};
use crate::live::{LiveSession, Order};

const BRANCH: &str = "sess_2";

fn capabilities() -> Value {
    json!({"loadSession": true, "sessionCapabilities": {"resume": {}, "fork": {}}, "_meta": {"antigravity": {}}})
}

fn message(id: &str, text: &str) -> Value {
    json!({"sessionUpdate": "agent_message_chunk", "messageId": id, "content": {"type": "text", "text": text}})
}

fn is_done(event: &LiveEvent) -> bool {
    matches!(event, LiveEvent::Chat(ChatEvent::Done))
}

fn turn(started: &mut Started, text: &str, id: &str) -> RewindPoint {
    let prompt = prompted(started, text);
    started.agent.update(&message(id, "ok"));
    started
        .agent
        .reply(&prompt, &json!({"stopReason": "end_turn"}));
    point_in(&started.until(is_done))
}

fn point_in(events: &[LiveEvent]) -> RewindPoint {
    events
        .iter()
        .find_map(|event| match event {
            LiveEvent::Chat(ChatEvent::Prompted(point)) => Some(point.clone()),
            _ => None,
        })
        .unwrap_or_else(|| unreachable!("the prompt has a point to rewind to: {events:?}"))
}

fn opened() -> Started {
    let mut started = start(&fresh());
    started.agent.initialized(&capabilities(), &json!([]));
    let new = started.agent.expect("session/new");
    started.agent.reply(&new, &json!({"sessionId": SESSION}));
    started.until(is_ready);
    started
}

fn after(id: &str) -> RewindPoint {
    RewindPoint::Message(RewindId::from(id))
}

fn rewind(started: &Started, point: RewindPoint, scope: RewindScope) {
    order(
        started,
        Order::Rewind(RewindRequest {
            point,
            scope,
            home: None,
        }),
    );
}

fn outcome(started: &Started) -> Result<Rewound, RewindError> {
    let events = started.until(|event| matches!(event, LiveEvent::Rewound(_)));
    match events.into_iter().last() {
        Some(LiveEvent::Rewound(outcome)) => outcome,
        other => unreachable!("expected the rewind to end, got {other:?}"),
    }
}

#[test]
fn a_rewind_branches_after_the_last_answer_it_keeps_and_goes_on_there() {
    let mut started = opened();
    assert_eq!(turn(&mut started, "one", "step-5"), RewindPoint::Prompt(0));
    assert_eq!(turn(&mut started, "two", "step-9"), after("step-5"));
    rewind(&started, after("step-5"), RewindScope::Conversation);
    let fork = started.agent.expect("session/fork");
    assert_eq!(
        fork["params"],
        json!({"sessionId": SESSION, "cwd": CWD, "mcpServers": [],
            "_meta": {"jetbrains": {"air": {"fork": {"messageId": "step-5"}}}}})
    );
    started.agent.reply(&fork, &json!({"sessionId": BRANCH}));
    assert_eq!(outcome(&started), Ok(Rewound::InPlace));
    let prompt = prompted(&mut started, "two, better");
    assert_eq!(prompt["params"]["sessionId"], BRANCH);
    started
        .agent
        .reply(&prompt, &json!({"stopReason": "end_turn"}));
    assert_eq!(point_in(&started.until(is_done)), after("step-5"));
}

#[test]
fn rewinding_to_the_first_message_starts_a_new_session() {
    let mut started = opened();
    let first = turn(&mut started, "one", "step-5");
    rewind(&started, first, RewindScope::Conversation);
    assert!(matches!(
        outcome(&started),
        Ok(Rewound::Restart(LiveSession::Start(_)))
    ));
}

#[test]
fn a_refused_branch_leaves_the_conversation_where_it_was() {
    let mut started = opened();
    turn(&mut started, "one", "step-5");
    rewind(&started, after("gone"), RewindScope::Conversation);
    let fork = started.agent.expect("session/fork");
    started.agent.fail(&fork, -32602, "unknown message");
    assert!(matches!(outcome(&started), Err(RewindError::Refused(_))));
    assert_eq!(
        prompted(&mut started, "two")["params"]["sessionId"],
        SESSION
    );
}

#[test]
fn a_running_turn_and_a_restore_of_files_are_not_rewound() {
    let mut started = opened();
    rewind(&started, after("x"), RewindScope::ConversationAndFiles);
    assert_eq!(outcome(&started), Err(RewindError::KeepsFiles));
    prompted(&mut started, "one");
    rewind(&started, after("x"), RewindScope::Conversation);
    assert_eq!(outcome(&started), Err(RewindError::Busy));
}

#[test]
fn a_reopened_chat_learns_where_to_rewind_before_it_sends_its_message() {
    let mut started = start(&LiveSession::Resume(resume_id(SESSION)));
    started.agent.initialized(&capabilities(), &json!([]));
    let load = started.agent.expect("session/load");
    started.agent.update(&message("step-5", "old answer"));
    started.agent.reply(&load, &json!({}));
    started.until(is_ready);
    assert_eq!(turn(&mut started, "two", "step-9"), after("step-5"));
}

#[test]
fn a_forked_chat_branches_the_whole_session_and_loads_the_copy() {
    let mut started = start(&LiveSession::Fork(resume_id(SESSION)));
    started.agent.initialized(&capabilities(), &json!([]));
    let fork = started.agent.expect("session/fork");
    assert_eq!(
        fork["params"],
        json!({"sessionId": SESSION, "cwd": CWD, "mcpServers": []})
    );
    started.agent.reply(&fork, &json!({"sessionId": BRANCH}));
    let load = started.agent.expect("session/load");
    assert_eq!(load["params"]["sessionId"], BRANCH);
    started.agent.reply(&load, &json!({}));
    let events = started.until(is_ready);
    assert!(events.iter().any(
        |event| matches!(event, LiveEvent::Chat(ChatEvent::Session(id)) if id.as_str() == BRANCH)
    ));
}
#[test]
fn a_fork_forgets_the_terminals_watched_for_the_old_session() {
    use std::time::{Duration, Instant};

    let scratch = std::env::temp_dir().join(format!(
        "krad-acp-fork-watch-{}-{}",
        std::process::id(),
        krad_domain::new_uuid()
    ));
    std::fs::create_dir_all(&scratch)
        .unwrap_or_else(|error| unreachable!("no scratch folder: {error}"));
    let mut started = start(&fresh());
    started.agent.initialized(&capabilities(), &json!([]));
    let new = started.agent.expect("session/new");
    started.agent.reply(&new, &json!({"sessionId": SESSION}));
    started.until(is_ready);
    let prompt = prompted(&mut started, "one");
    started.agent.ask(
        "create-watch",
        "terminal/create",
        &json!({"sessionId": SESSION, "command": "sh", "args": ["-c", "sleep 0.8; printf stale"], "cwd": scratch}),
    );
    let created = started.agent.next();
    let terminal = created["result"]["terminalId"].clone();
    started.agent.update(&json!({
        "sessionUpdate": "tool_call", "toolCallId": "t1",
        "title": "slow", "kind": "execute", "status": "in_progress",
        "content": [{"type": "terminal", "terminalId": terminal}]
    }));
    started.agent.update(&message("step-5", "ok"));
    started
        .agent
        .reply(&prompt, &json!({"stopReason": "end_turn"}));
    started.until(is_done);
    rewind(&started, after("step-5"), RewindScope::Conversation);
    let fork = started.agent.expect("session/fork");
    started.agent.reply(&fork, &json!({"sessionId": BRANCH}));
    assert_eq!(outcome(&started), Ok(Rewound::InPlace));
    let deadline = Instant::now() + Duration::from_millis(1200);
    let mut stale = false;
    while Instant::now() < deadline {
        match started.events.recv_timeout(Duration::from_millis(50)) {
            Ok(LiveEvent::Chat(ChatEvent::ToolOutput { output, .. }))
                if output.text.contains("stale") =>
            {
                stale = true;
                break;
            }
            Ok(_) | Err(_) => {}
        }
    }
    assert!(
        !stale,
        "the old session's terminal output was published after the fork"
    );
    std::fs::remove_dir_all(&scratch).unwrap_or_default();
}

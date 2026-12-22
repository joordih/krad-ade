use super::worker::{
    led_runtime, main_environment, open_lead_chat, spawned, start, until, Folder, RECORDED_ANSWER,
};
use super::{answered, call_from, TestResult, ENVIRONMENT, LEAD, MEMBER};
use futures::executor::block_on;
use krad_agents::{Request, Response};
use krad_chat::new_session_id;
use krad_domain::{
    ChatMessage, EnvironmentEdit, EnvironmentName, NodeEdit, PermissionMode, Speaker,
    WorkerOutcome, WorkerReport,
};
use krad_protocol::{AgentRef, Command, EventKind, Scope};
use krad_runtime::RuntimeHandle;
use std::error::Error;

fn lead() -> AgentRef {
    AgentRef {
        environment: EnvironmentName::new(ENVIRONMENT.to_owned()),
        terminal: LEAD,
    }
}

fn folder() -> Result<Folder, Box<dyn Error>> {
    let folder =
        Folder(std::env::temp_dir().join(format!("krad-report-{}", new_session_id().as_str())));
    std::fs::create_dir_all(&folder.0)?;
    Ok(folder)
}

fn reports_in(message: &ChatMessage) -> Vec<WorkerReport> {
    if message.speaker == Speaker::User {
        WorkerReport::parse(&message.text)
    } else {
        Vec::new()
    }
}

fn reports_heard(runtime: &RuntimeHandle) -> Result<usize, Box<dyn Error>> {
    Ok(block_on(runtime.snapshot(Scope::Runtime))?
        .chats
        .into_iter()
        .filter(|chat| chat.tail.chat == lead())
        .flat_map(|chat| chat.tail.messages)
        .map(|message| reports_in(&message).len())
        .sum())
}

#[test]
fn a_chat_is_woken_with_the_answer_of_the_subagent_it_started() -> TestResult {
    let folder = folder()?;
    let runtime = led_runtime(&folder)?;
    open_lead_chat(&runtime, PermissionMode::Auto)?;
    let mut events = runtime.subscribe();
    let worker = spawned(&runtime)?;
    until(&mut events, |kind| {
        let EventKind::ChatMessageAdded { chat, message, .. } = kind else {
            return false;
        };
        let reports = reports_in(message);
        *chat == lead()
            && reports.len() == 1
            && reports[0].worker == worker
            && reports[0].outcome == WorkerOutcome::Finished
            && reports[0].reply == RECORDED_ANSWER
            && reports[0].ran_on.starts_with("Claude Code")
    })?;
    until(
        &mut events,
        |kind| matches!(kind, EventKind::ChatState { chat, state } if *chat == lead() && !state.working),
    )?;
    assert_eq!(reports_heard(&runtime)?, 1);
    assert_eq!(main_environment(&runtime)?.owed_reports().count(), 0);
    assert!(main_environment(&runtime)?
        .nodes
        .iter()
        .any(|node| node.id == worker));
    Ok(())
}

#[test]
fn a_subagent_the_user_closes_is_told_as_closed() -> TestResult {
    let folder = folder()?;
    let runtime = led_runtime(&folder)?;
    open_lead_chat(&runtime, PermissionMode::Auto)?;
    let mut events = runtime.subscribe();
    let worker = spawned(&runtime)?;
    let close: Command = (
        EnvironmentName::new(ENVIRONMENT.to_owned()),
        EnvironmentEdit::from(NodeEdit::Close { terminal: worker }),
    )
        .into();
    block_on(runtime.send(runtime.next_request(), close))?;
    until(&mut events, |kind| {
        matches!(kind, EventKind::ChatMessageAdded { chat, message, .. }
            if *chat == lead() && reports_in(message).len() == 1)
    })
}

#[test]
fn a_chat_that_is_not_open_owes_nobody_a_report() -> TestResult {
    let folder = folder()?;
    let runtime = led_runtime(&folder)?;
    let worker = spawned(&runtime)?;
    let waited = answered(call_from(
        &runtime,
        MEMBER,
        Request::Wait {
            target: worker.0,
            timeout_secs: 10,
        },
    )?)?;
    assert!(matches!(waited, Response::Settled { .. }), "{waited:?}");
    assert_eq!(reports_heard(&runtime)?, 0);
    Ok(())
}

#[test]
fn a_report_owed_when_the_app_closed_reaches_the_lead_when_it_is_back() -> TestResult {
    let folder = folder()?;
    let before = led_runtime(&folder)?;
    open_lead_chat(&before, PermissionMode::Auto)?;
    let mut events = before.subscribe();
    let worker = spawned(&before)?;
    until(&mut events, |kind| {
        matches!(kind, EventKind::ChatState { chat, state }
            if chat.terminal == worker && state.working)
    })?;
    let mut kept = main_environment(&before)?;
    drop(events);
    drop(before);
    for lead in kept
        .sessions
        .iter_mut()
        .filter_map(|kept| kept.lead.as_mut())
    {
        for owed in &mut lead.workers {
            owed.reports_to = Some(LEAD);
        }
    }
    for node in kept.nodes.iter_mut().filter(|node| node.id == worker) {
        node.resume = Some(new_session_id().as_str().parse()?);
    }
    let after = start(kept)?;
    assert_eq!(main_environment(&after)?.owed_reports().count(), 1);
    let mut events = after.subscribe();
    open_lead_chat(&after, PermissionMode::Auto)?;
    until(&mut events, |kind| {
        let EventKind::ChatMessageAdded { chat, message, .. } = kind else {
            return false;
        };
        let reports = reports_in(message);
        *chat == lead() && reports.len() == 1 && reports[0].outcome == WorkerOutcome::Closed
    })?;
    assert_eq!(main_environment(&after)?.owed_reports().count(), 0);
    let sent = answered(call_from(
        &after,
        LEAD,
        Request::Send {
            to: worker.0,
            body: "Go on".to_owned(),
        },
    )?)?;
    assert_eq!(sent, Response::Submitted { terminal: worker.0 });
    until(&mut events, |kind| {
        matches!(kind, EventKind::ChatMessageAdded { chat, message, .. }
            if *chat == lead()
                && reports_in(message)
                    .iter()
                    .any(|report| report.outcome == WorkerOutcome::Finished))
    })
}

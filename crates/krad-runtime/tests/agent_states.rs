#![cfg(unix)]

#[path = "support/feed.rs"]
mod feed;

use feed::TestFeed;
use futures::executor::block_on;
use krad_agents::{call, Caller, Request, Response, TerminalHandle};
use krad_domain::{
    AgentPreset, AgentState, AttentionKind, BlockKind, EnvironmentData, EnvironmentName,
    ProgramState, RuntimeState, StateReason, TerminalId, TerminalNode,
};
use krad_protocol::{
    AgentRef, AgentStateChanged, Command, EventKind, Reply, Scope, TerminalCommand,
    TerminalProgramStatus, Typing,
};
use krad_runtime::{
    BusSetup, EnvironmentsSetup, Runtime, RuntimeHandle, RuntimeSetup, TerminalLaunch,
    TerminalPlace,
};
use std::error::Error;
use std::time::Duration;

type TestResult = Result<(), Box<dyn Error>>;

const ENVIRONMENT: &str = "main";
const AGENT: TerminalId = TerminalId(1);
const SHELL: &str = "/bin/sh";
const WAIT: Duration = Duration::from_secs(10);
const QUIET: Duration = Duration::from_millis(200);
const BLOCKED: &str = r"printf '\033]7501;state=blocked:kind=permission:progress=40\033\\'";
const CLEARED: &str = r"printf '\033]7501;state=clear\033\\'";
const FAILED: &str = r"printf '\033]7501;state=error\033\\'";

fn agent() -> AgentRef {
    AgentRef {
        environment: EnvironmentName::new(ENVIRONMENT.to_owned()),
        terminal: AGENT,
    }
}

fn environment() -> Result<EnvironmentData, serde_json::Error> {
    let mut data = EnvironmentData::empty(EnvironmentName::new(ENVIRONMENT.to_owned()));
    let group = data.add_group(std::env::temp_dir(), None);
    let mut node: TerminalNode = serde_json::from_value(
        serde_json::json!({"id": AGENT.0, "title": "agent", "state": "Idle"}),
    )?;
    node.group = Some(group);
    node.harness = Some(AgentPreset::ClaudeCode);
    data.nodes = vec![node];
    Ok(data)
}

fn shell() -> TerminalLaunch {
    TerminalLaunch {
        program: SHELL.to_owned(),
        args: Vec::new(),
        cwd: None,
        vars: vec![("PS1".to_owned(), "$ ".to_owned())],
        place: TerminalPlace::Here,
        harness: Some(AgentPreset::ClaudeCode),
        prefill: Vec::new(),
        typed: None,
        tap: None,
    }
}

fn start() -> Result<(RuntimeHandle, TestFeed), Box<dyn Error>> {
    let runtime = Runtime::start(RuntimeSetup {
        bus: Some(BusSetup::default()),
        environments: EnvironmentsSetup {
            state: RuntimeState {
                environments: vec![environment()?],
                ..RuntimeState::default()
            },
            file: None,
        },
        ..RuntimeSetup::default()
    })?;
    let (feed, _) = TestFeed::follow(&runtime)?;
    drop(runtime.open_terminal(agent(), shell()));
    Ok((runtime, feed))
}

fn until<T>(
    feed: &TestFeed,
    pick: impl FnMut(EventKind) -> Option<T>,
) -> Result<T, Box<dyn Error>> {
    feed.until(WAIT, None, pick)?
        .ok_or_else(|| "the awaited event never came".into())
}

fn changed_to(feed: &TestFeed, wanted: AgentState) -> Result<AgentStateChanged, Box<dyn Error>> {
    until(feed, |kind| match kind {
        EventKind::AgentStateChanged(changed) if changed.state == wanted => Some(changed),
        _ => None,
    })
}

fn node_state(runtime: &RuntimeHandle) -> Result<Option<AgentState>, Box<dyn Error>> {
    let snapshot = block_on(runtime.snapshot(Scope::Runtime))?;
    Ok(snapshot
        .environments
        .into_iter()
        .flat_map(|data| data.nodes)
        .find(|node| node.id == AGENT)
        .map(|node| node.state))
}

fn hook(runtime: &RuntimeHandle, event: &str) -> Result<Response, Box<dyn Error>> {
    let endpoint = &runtime.bus().ok_or("no bus")?.endpoint;
    let caller = Caller::Terminal(TerminalHandle {
        environment: ENVIRONMENT.to_owned(),
        terminal: AGENT.0,
    });
    let request = Request::Hook {
        harness: AgentPreset::ClaudeCode,
        event: event.to_owned(),
        tool: None,
        detail: None,
        resume: None,
        mode: None,
    };
    Ok(call(
        &endpoint.address.to_string(),
        &endpoint.token,
        &caller,
        request,
    )?)
}

fn run(runtime: &RuntimeHandle, line: &str) -> TestResult {
    let typed = Command::Terminal(TerminalCommand::Type {
        terminal: agent(),
        typing: Typing::Submit {
            text: line.to_owned(),
        },
    });
    assert_eq!(
        block_on(runtime.send(runtime.next_request(), typed))?,
        Reply::Accepted
    );
    Ok(())
}

fn seen(runtime: &RuntimeHandle) -> TestResult {
    let seen = Command::Terminal(TerminalCommand::Seen { terminal: agent() });
    assert_eq!(
        block_on(runtime.send(runtime.next_request(), seen))?,
        Reply::Accepted
    );
    Ok(())
}

#[test]
fn hooks_set_the_state_in_the_runtime_and_looking_clears_a_finished_turn() -> TestResult {
    let (runtime, feed) = start()?;
    hook(&runtime, "UserPromptSubmit")?;
    let working = changed_to(&feed, AgentState::Working)?;
    assert_eq!(working.agent, agent());
    assert_eq!(node_state(&runtime)?, Some(AgentState::Working));
    hook(&runtime, "Stop")?;
    let finished = until(&feed, |kind| match kind {
        EventKind::AttentionRaised(notice) => Some(notice.kind),
        _ => None,
    })?;
    assert_eq!(finished, AttentionKind::Finished);
    changed_to(&feed, AgentState::Done)?;
    seen(&runtime)?;
    changed_to(&feed, AgentState::Idle)?;
    assert_eq!(node_state(&runtime)?, Some(AgentState::Idle));
    Ok(())
}

#[test]
fn a_program_s_own_status_wins_over_its_hooks_until_it_clears() -> TestResult {
    let (runtime, feed) = start()?;
    hook(&runtime, "UserPromptSubmit")?;
    changed_to(&feed, AgentState::Working)?;
    run(&runtime, BLOCKED)?;
    let status = until(&feed, |kind| match kind {
        EventKind::TerminalProgramStatus(TerminalProgramStatus { records, .. })
            if !records.is_empty() =>
        {
            Some(records)
        }
        _ => None,
    })?;
    assert_eq!(status[0].state, ProgramState::Blocked);
    assert_eq!(status[0].kind, Some(BlockKind::Permission));
    let blocked = changed_to(&feed, AgentState::WaitingForInput)?;
    assert_eq!(blocked.reason, Some(StateReason::PermissionPending));

    let listed = hook(&runtime, "Stop")?;
    assert_eq!(listed, Response::Noted);
    let moved = feed.until(QUIET, None, |kind| match kind {
        EventKind::AgentStateChanged(changed) if changed.agent == agent() => Some(changed.state),
        _ => None,
    })?;
    assert_eq!(moved, None);
    assert_eq!(node_state(&runtime)?, Some(AgentState::WaitingForInput));

    run(&runtime, CLEARED)?;
    changed_to(&feed, AgentState::Idle)?;
    hook(&runtime, "UserPromptSubmit")?;
    changed_to(&feed, AgentState::Working)?;
    Ok(())
}

#[test]
fn a_failed_program_reads_as_done_with_its_reason_on_the_bus() -> TestResult {
    let (runtime, feed) = start()?;
    run(&runtime, FAILED)?;
    let failed = changed_to(&feed, AgentState::Done)?;
    assert_eq!(failed.reason, Some(StateReason::ProgramFailed));
    let endpoint = &runtime.bus().ok_or("no bus")?.endpoint;
    let listed = call(
        &endpoint.address.to_string(),
        &endpoint.token,
        &Caller::Client,
        Request::List,
    )?;
    let Response::Agents(agents) = listed else {
        return Err(format!("not a listing: {listed:?}").into());
    };
    let shown = agents
        .iter()
        .find(|shown| shown.terminal == AGENT.0)
        .ok_or("the agent is not listed")?;
    assert_eq!(
        shown.state,
        krad_domain::TerminalState::Running(AgentState::Done)
    );
    Ok(())
}

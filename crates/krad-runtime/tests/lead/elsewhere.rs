use super::worker::{lead_environment, start_all, until, Folder, RECORDED_ANSWER};
use super::{answered, call_as, TestResult, LEAD};
use futures::executor::block_on;
use krad_agents::{
    Caller, CloseOrder, CloseTarget, ErrorCode, Request, Response, TerminalHandle, WhenWorking,
    WorktreeFate,
};
use krad_chat::new_session_id;
use krad_domain::{
    AcpWanted, AgentPreset, EnvironmentData, EnvironmentName, Host, LiveSession, PermissionMode,
    TerminalId, WorkerOutcome, WorkerReport,
};
use krad_protocol::{AgentRef, ChatCommand, ChatOpen, Command, EventKind, Scope};
use krad_runtime::RuntimeHandle;
use std::error::Error;
use std::path::Path;
use std::sync::Once;

const HOME: &str = "main";
const AWAY: &str = "Build server";
const FAKE_SSH_DIR: &str = "tests/fixtures/fake-ssh";
const TASK: &str = "Run the slow tests";
const GONE: &str = "the environment is gone";

fn place(environment: &str) -> EnvironmentName {
    EnvironmentName::new(environment.to_owned())
}

fn chat(environment: &str, terminal: TerminalId) -> AgentRef {
    AgentRef {
        environment: place(environment),
        terminal,
    }
}

fn ask(
    runtime: &RuntimeHandle,
    from: &AgentRef,
    to: &str,
    request: Request,
) -> Result<Response, Box<dyn Error>> {
    let caller = Caller::Terminal(TerminalHandle {
        environment: from.environment.as_str().to_owned(),
        terminal: from.terminal.as_u64(),
    });
    let elsewhere = Request::Elsewhere {
        environment: to.to_owned(),
        request: Box::new(request),
    };
    answered(call_as(runtime, caller, elsewhere)?)
}

fn spawn() -> Request {
    Request::Spawn {
        agent: Some(AgentPreset::ClaudeCode),
        worktree: None,
        title: None,
        task: TASK.to_owned(),
        model: None,
    }
}

fn is_refused(response: &Response, code: ErrorCode) -> bool {
    matches!(response, Response::Error(error) if error.code == code)
}

fn data(runtime: &RuntimeHandle, name: &str) -> Result<EnvironmentData, Box<dyn Error>> {
    block_on(runtime.snapshot(Scope::Runtime))?
        .environments
        .into_iter()
        .find(|data| data.name.as_str() == name)
        .ok_or_else(|| GONE.into())
}

fn open(runtime: &RuntimeHandle, lead: &AgentRef) -> TestResult {
    let start = Command::Chat(ChatCommand::Open {
        chat: lead.clone(),
        start: Box::new(ChatOpen {
            harness: AgentPreset::ClaudeCode,
            model: None,
            effort: None,
            permission_mode: Some(PermissionMode::Auto),
            mcp_servers: None,
            acp: AcpWanted::default(),
            session: LiveSession::Start(new_session_id()),
            messages: Vec::new(),
            notices: Vec::new(),
        }),
    });
    block_on(runtime.send(runtime.next_request(), start))?;
    Ok(())
}

fn environments(folder: &Folder) -> Result<[EnvironmentData; 2], Box<dyn Error>> {
    let project = folder.0.join("api");
    let copy = folder.0.join("server").join("api");
    std::fs::create_dir_all(&project)?;
    std::fs::create_dir_all(&copy)?;
    let mut home = lead_environment(&project)?;
    if let Some(node) = home.nodes.first_mut() {
        node.harness = Some(AgentPreset::ClaudeCode);
    }
    let mut away = lead_environment(&copy)?;
    away.name = place(AWAY);
    Ok([home, away])
}

fn folder() -> Folder {
    Folder(std::env::temp_dir().join(format!("krad-away-{}", new_session_id().as_str())))
}

#[test]
fn a_chat_directs_a_subagent_in_another_environment_and_hears_its_answer() -> TestResult {
    let folder = folder();
    let runtime = start_all(environments(&folder)?.into())?;
    let lead = chat(HOME, LEAD);
    open(&runtime, &lead)?;
    let mut events = runtime.subscribe();
    let Response::Spawned { terminal } = ask(&runtime, &lead, "build server", spawn())? else {
        return Err("the subagent did not start".into());
    };
    let worker = chat(AWAY, TerminalId(terminal));
    until(&mut events, |kind| {
        let EventKind::ChatMessageAdded { chat, message, .. } = kind else {
            return false;
        };
        let reports = WorkerReport::parse(&message.text);
        *chat == lead
            && reports.len() == 1
            && reports[0].outcome == WorkerOutcome::Finished
            && reports[0].reply == RECORDED_ANSWER
            && reports[0].ran_on.ends_with(AWAY)
    })?;
    let home = data(&runtime, HOME)?;
    let (owner, away) = home
        .away_worker(&worker.environment, worker.terminal)
        .ok_or("the chat forgot its subagent")?;
    assert_eq!((owner, away.owes_report), (LEAD, false));
    assert!(home.worker(worker.terminal).is_none());
    let read = Request::Read {
        target: terminal,
        lines: 20,
    };
    assert!(matches!(
        ask(&runtime, &lead, AWAY, read.clone())?,
        Response::Screen(tail) if tail.contains(RECORDED_ANSWER)
    ));
    let foreign = Request::Read {
        target: LEAD.as_u64(),
        lines: 20,
    };
    assert!(is_refused(
        &ask(&runtime, &lead, AWAY, foreign)?,
        ErrorCode::NotFound
    ));
    assert!(is_refused(
        &ask(&runtime, &worker, HOME, spawn())?,
        ErrorCode::Forbidden
    ));
    let close = Request::Close(CloseOrder {
        target: CloseTarget::Agent(terminal),
        when_working: WhenWorking::CancelTurn,
        worktree: WorktreeFate::Keep,
    });
    assert!(matches!(
        ask(&runtime, &lead, AWAY, close)?,
        Response::Closed(_)
    ));
    assert!(data(&runtime, AWAY)?
        .nodes
        .iter()
        .all(|node| node.id != worker.terminal));
    assert!(is_refused(
        &ask(&runtime, &lead, AWAY, read)?,
        ErrorCode::NotFound
    ));
    Ok(())
}

#[test]
fn a_chat_on_a_server_cannot_start_subagents_on_this_computer() -> TestResult {
    let folder = folder();
    let [home, mut away] = environments(&folder)?;
    away.host = Host::Ssh {
        destination: "nowhere.invalid".parse()?,
    };
    let runtime = start_all(vec![home, away])?;
    let refused = ask(&runtime, &chat(AWAY, LEAD), HOME, spawn())?;
    assert!(is_refused(&refused, ErrorCode::Forbidden), "{refused:?}");
    assert_eq!(data(&runtime, HOME)?.nodes.len(), 1);
    Ok(())
}

#[test]
fn an_unknown_environment_or_project_names_what_there_is() -> TestResult {
    let folder = folder();
    let [home, mut away] = environments(&folder)?;
    for group in &mut away.groups {
        "other".clone_into(&mut group.name);
        group.root.set_file_name("other");
    }
    let runtime = start_all(vec![home, away])?;
    let lead = chat(HOME, LEAD);
    let unknown = ask(&runtime, &lead, "laptop", spawn())?;
    assert!(matches!(&unknown, Response::Error(error)
        if error.code == ErrorCode::NotFound && error.message.contains(AWAY)));
    let elsewhere = ask(&runtime, &lead, AWAY, spawn())?;
    assert!(matches!(&elsewhere, Response::Error(error)
        if error.code == ErrorCode::NotFound && error.message.contains("other")));
    Ok(())
}

fn use_fake_ssh() -> TestResult {
    static FAKE_SSH: Once = Once::new();
    let mut search = vec![Path::new(env!("CARGO_MANIFEST_DIR")).join(FAKE_SSH_DIR)];
    search.extend(
        std::env::var_os("PATH")
            .iter()
            .flat_map(std::env::split_paths),
    );
    let path = std::env::join_paths(search)?;
    FAKE_SSH.call_once(|| std::env::set_var("PATH", path));
    Ok(())
}

#[test]
fn a_server_that_cannot_be_reached_is_tried_and_says_why() -> TestResult {
    use_fake_ssh()?;
    let folder = folder();
    let [home, mut away] = environments(&folder)?;
    away.host = Host::Ssh {
        destination: "refuses.invalid".parse()?,
    };
    let runtime = start_all(vec![home, away])?;
    let lead = chat(HOME, LEAD);
    open(&runtime, &lead)?;
    for _ in 0..2 {
        let answer = ask(&runtime, &lead, AWAY, spawn())?;
        assert!(
            matches!(&answer, Response::Error(error)
                if error.code == ErrorCode::Failed && error.message.contains("refused")),
            "{answer:?}"
        );
    }
    let kept = data(&runtime, HOME)?;
    assert!(kept
        .sessions
        .iter()
        .filter_map(|session| session.lead.as_ref())
        .all(|lead| lead.away.is_empty()));
    assert_eq!(data(&runtime, AWAY)?.nodes.len(), 1);
    Ok(())
}

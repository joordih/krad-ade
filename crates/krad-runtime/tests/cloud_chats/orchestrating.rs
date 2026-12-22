use futures::executor::block_on;
use krad_agents::{
    call, Caller, CloseOrder, CloseTarget, ErrorCode, Request, Response, TerminalHandle,
    WhenWorking, WorktreeFate, WorktreeOutcome,
};
use krad_domain::{
    AgentPreset, CloudPlacement, EnvironmentEdit, EnvironmentName, SessionEdit, SessionId,
    SessionLead, TerminalId,
};
use krad_protocol::{AgentAct, AgentCommand, AgentRef, Command, EventKind, Reply};
use krad_runtime::{TeamEvent, TeamRequest, TeamRole};
use std::error::Error;
use std::process::Command as Process;
use std::sync::atomic::AtomicBool;
use std::sync::mpsc::channel;
use std::sync::Arc;
use std::time::Duration;

use super::cloud::{environment_data, send, TestResult};
use super::scenarios::{open_cloud_chat, sent, settled_with, CloudChat, PROMPT};

const BRANCH: &str = "fix-rotation";
const CLEAN_BRANCH: &str = "read-rotation";
const TASK: &str = "Find why the rotation races";
const NOT_IN_CLOUD: &str = "the chat runs in no cloud worktree";
const NO_BUS: &str = "the runtime serves no bus";
const LEFTOVER: &str = "leftover.txt";
const TEAM_WAIT: Duration = Duration::from_secs(60);
const TEAM_WORKERS: usize = 3;

fn placement(cloud: &CloudChat, terminal: TerminalId) -> Result<CloudPlacement, Box<dyn Error>> {
    let data = environment_data(&cloud.started.runtime)?;
    data.session_of(terminal)
        .and_then(|session| data.session(session)?.cloud.clone())
        .ok_or_else(|| NOT_IN_CLOUD.into())
}

fn branch_at(placement: &CloudPlacement) -> Result<String, Box<dyn Error>> {
    let read = Process::new("git")
        .arg("-C")
        .arg(&placement.worktree)
        .args(["branch", "--show-current"])
        .output()?;
    Ok(String::from_utf8(read.stdout)?.trim().to_owned())
}

fn start_worker(
    cloud: &mut CloudChat,
    lead: SessionId,
    branch: &str,
    known: &[&AgentRef],
) -> Result<AgentRef, Box<dyn Error>> {
    let start = Command::Agent(AgentCommand {
        environment: cloud.id.environment.clone(),
        lead,
        act: AgentAct::StartWorker {
            agent: AgentPreset::ClaudeCode,
            worktree: Some(branch.to_owned()),
            task: TASK.to_owned(),
        },
    });
    assert_eq!(send(&cloud.started.runtime, start)?, Reply::Accepted);
    let EventKind::ChatOpened { chat: worker, .. } = cloud.chats.until(
        |event| matches!(event, EventKind::ChatOpened { chat, .. } if !known.contains(&chat)),
    )?
    else {
        return Err(NOT_IN_CLOUD.into());
    };
    cloud
        .chats
        .until_chat(&worker, |mirror| settled_with(mirror, 1))?;
    Ok(worker)
}

pub fn a_cloud_lead_gives_a_worker_its_own_worktree_on_the_runner() -> TestResult {
    let mut cloud = open_cloud_chat("cw")?;
    let runtime = cloud.started.runtime.clone();
    let lead = cloud.id.clone();
    let session = environment_data(&runtime)?
        .session_of(lead.terminal)
        .ok_or(NOT_IN_CLOUD)?;
    let made_lead: Command = (
        EnvironmentName::new(lead.environment.as_str().to_owned()),
        EnvironmentEdit::from(SessionEdit::MakeLead {
            session,
            lead: SessionLead {
                terminal: Some(lead.terminal),
                ..SessionLead::new(AgentPreset::ClaudeCode, None)
            },
        }),
    )
        .into();
    assert_eq!(send(&runtime, made_lead)?, Reply::Accepted);
    let worker = start_worker(&mut cloud, session, BRANCH, &[&lead])?;
    let (leads, works) = (
        placement(&cloud, lead.terminal)?,
        placement(&cloud, worker.terminal)?,
    );
    assert_ne!(leads.worktree, works.worktree);
    assert_eq!(leads.repo_dir, works.repo_dir);
    assert_eq!(branch_at(&works)?, BRANCH);
    assert_eq!(branch_at(&leads)?, leads.branch);
    let clean = start_worker(&mut cloud, session, CLEAN_BRANCH, &[&lead, &worker])?;
    let cleaned = placement(&cloud, clean.terminal)?;
    std::fs::write(works.worktree.join(LEFTOVER), TASK)?;
    let caller = Caller::Terminal(TerminalHandle {
        environment: lead.environment.as_str().to_owned(),
        terminal: lead.terminal.as_u64(),
    });
    let removed = |target: TerminalId| -> Result<WorktreeOutcome, Box<dyn Error>> {
        let order = CloseOrder {
            target: CloseTarget::Agent(target.as_u64()),
            when_working: WhenWorking::CancelTurn,
            worktree: WorktreeFate::Remove,
        };
        let endpoint = &runtime.bus().ok_or(NO_BUS)?.endpoint;
        let address = endpoint.address.to_string();
        match call(&address, &endpoint.token, &caller, Request::Close(order))? {
            Response::Closed(mut closed) => closed
                .pop()
                .and_then(|closed| closed.worktree)
                .map(|left| left.outcome)
                .ok_or_else(|| NOT_IN_CLOUD.into()),
            other => Err(format!("{other:?}").into()),
        }
    };
    assert!(matches!(
        removed(worker.terminal)?,
        WorktreeOutcome::Refused(error) if error.code == ErrorCode::WorktreeNotClean
    ));
    assert!(works.worktree.is_dir());
    assert_eq!(removed(clean.terminal)?, WorktreeOutcome::Removed);
    assert!(!cleaned.worktree.exists());
    assert!(leads.worktree.is_dir());
    Ok(())
}

pub fn a_team_runs_in_a_cloud_session() -> TestResult {
    let mut cloud = open_cloud_chat("ct")?;
    let runtime = cloud.started.runtime.clone();
    let chat: AgentRef = cloud.id.clone();
    assert_eq!(send(&runtime, sent(&chat, PROMPT))?, Reply::Accepted);
    cloud
        .chats
        .until_chat(&chat, |mirror| settled_with(mirror, 1))?;
    let role = || TeamRole {
        agent: AgentPreset::ClaudeCode,
        model: None,
        effort: None,
    };
    let (events, heard) = channel();
    let request = TeamRequest {
        chat: chat.clone(),
        leader: role(),
        planner: role(),
        coder: role(),
        reviewer: role(),
        task: TASK.to_owned(),
        events,
        cancel: Arc::new(AtomicBool::new(false)),
    };
    assert_eq!(block_on(runtime.orchestrate(request))?, Reply::Accepted);
    let mut workers = Vec::new();
    loop {
        match heard.recv_timeout(TEAM_WAIT)? {
            TeamEvent::Worker(worker) => workers.push(worker),
            TeamEvent::Finished(result) => {
                result?;
                break;
            }
        }
    }
    assert_eq!(workers.len(), TEAM_WORKERS);
    let leads = placement(&cloud, chat.terminal)?;
    for worker in workers {
        assert_eq!(placement(&cloud, worker)?.worktree, leads.worktree);
    }
    Ok(())
}

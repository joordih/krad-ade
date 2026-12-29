use futures::channel::oneshot;
use krad_agents::{ErrorCode, Response};
use krad_domain::{
    chat_worker_brief, parse_wsl_path, worker_brief, AcpSettings, AgentPreset, CloudPlacement,
    Effort, EnvironmentData, GroupId, ModelId, NodeKind, PermissionMode, SessionId, TerminalId,
    WorkerSpawn,
};
use krad_protocol::AgentRef;

use super::runs_as_subagent;
use crate::harnesses::launches::cli_name;

const NOT_A_LEAD_ANYMORE: &str = "This chat is no longer its session's lead";
const NO_LEAD_GROUP: &str = "The lead's session belongs to no group, so it cannot start workers";
const NO_GROUP: &str = "Run spawn from a terminal that belongs to a group";
const NOT_A_WORKER: &str = "That agent cannot work as a worker";
const UNKNOWN_ACP_AGENT: &str = "is not an ACP agent; add it in Settings, ACP agents. There are";
const ID_SEPARATOR: &str = ", ";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum WorkerAsker {
    Lead(SessionId),
    Caller(TerminalId),
}

#[derive(Debug)]
pub(crate) struct PendingWorker {
    pub(crate) spawn: WorkerSpawn,
    pub(crate) preset: AgentPreset,
    pub(crate) brief: String,
    pub(crate) mode: Option<PermissionMode>,
    pub(crate) effort: Option<Effort>,
    pub(crate) model: Option<ModelId>,
    pub(crate) cloud: Option<CloudPlacement>,
    pub(crate) report_to: Option<AgentRef>,
    pub(crate) reply: oneshot::Sender<Response>,
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) struct SpawnPlan {
    pub(crate) group: GroupId,
    pub(crate) spawn: WorkerSpawn,
    pub(crate) brief: String,
    pub(crate) mode_of: Option<TerminalId>,
    pub(crate) cloud: Option<CloudPlacement>,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct WorkerWish<'a> {
    pub(crate) preset: AgentPreset,
    pub(crate) worktree: Option<&'a str>,
    pub(crate) title: Option<&'a str>,
    pub(crate) task: &'a str,
    pub(crate) effort: Option<Effort>,
    pub(crate) model: Option<&'a ModelId>,
}

impl<'a> WorkerWish<'a> {
    pub(crate) fn name(&self) -> &'a str {
        self.title.unwrap_or(self.task)
    }
}

pub(crate) struct WorkerOrder<'a> {
    pub(crate) asker: WorkerAsker,
    pub(crate) wish: WorkerWish<'a>,
}

fn refused(code: ErrorCode, message: impl Into<String>) -> Response {
    Response::error(code, message)
}

#[must_use]
pub(crate) fn lead_terminal(data: &EnvironmentData, lead: SessionId) -> Option<TerminalId> {
    data.lead(lead).and_then(|led| led.terminal)
}

fn lead_plan(
    data: &EnvironmentData,
    lead: SessionId,
    wish: WorkerWish<'_>,
) -> Result<SpawnPlan, Response> {
    let session = data
        .session(lead)
        .filter(|session| session.lead.is_some())
        .ok_or_else(|| refused(ErrorCode::Forbidden, NOT_A_LEAD_ANYMORE))?;
    let group = session
        .group
        .filter(|group| data.group(*group).is_some())
        .ok_or_else(|| refused(ErrorCode::Forbidden, NO_LEAD_GROUP))?;
    Ok(SpawnPlan {
        group,
        spawn: WorkerSpawn {
            lead: Some(lead),
            led_by: None,
            task: wish.name().to_owned(),
        },
        brief: chat_worker_brief(wish.task),
        mode_of: lead_terminal(data, lead),
        cloud: session.cloud.clone(),
    })
}

fn caller_plan(
    data: &EnvironmentData,
    caller: TerminalId,
    wish: WorkerWish<'_>,
) -> Result<SpawnPlan, Response> {
    let group = data
        .group_of(caller)
        .ok_or_else(|| refused(ErrorCode::Unsupported, NO_GROUP))?;
    let from_chat = data
        .nodes
        .iter()
        .any(|node| node.id == caller && node.kind == NodeKind::Chat);
    let brief = if from_chat {
        chat_worker_brief(wish.task)
    } else {
        let in_wsl = parse_wsl_path(&group.root).is_some();
        worker_brief(caller.as_u64(), cli_name(in_wsl), wish.task)
    };
    let session = data
        .session_of(caller)
        .and_then(|session| data.session(session));
    let cloud = session.and_then(|session| session.cloud.clone());
    let led = session.filter(|session| from_chat && session.lead.is_some());
    let task = match led {
        Some(_) => wish.name().to_owned(),
        None => wish.title.map_or_default(str::to_owned),
    };
    Ok(SpawnPlan {
        group: group.id,
        spawn: WorkerSpawn {
            lead: led.map(|session| session.id),
            led_by: led.map(|_| caller),
            task,
        },
        brief,
        mode_of: Some(caller),
        cloud,
    })
}

pub(crate) fn plan_worker(
    data: &EnvironmentData,
    acp: &AcpSettings,
    order: &WorkerOrder<'_>,
) -> Result<SpawnPlan, Response> {
    can_work(acp, order.wish.preset)?;
    let wish = order.wish;
    let plan = match order.asker {
        WorkerAsker::Lead(lead) => lead_plan(data, lead, wish),
        WorkerAsker::Caller(caller) => caller_plan(data, caller, wish),
    }?;
    match wish.preset.unavailable_in_cloud() {
        Some(reason) if plan.cloud.is_some() => Err(refused(ErrorCode::Unsupported, reason)),
        _ => Ok(plan),
    }
}

fn known_agents(acp: &AcpSettings) -> String {
    acp.all_agents()
        .iter()
        .map(|agent| agent.id.as_str())
        .collect::<Vec<_>>()
        .join(ID_SEPARATOR)
}

pub(crate) fn can_work(acp: &AcpSettings, preset: AgentPreset) -> Result<(), Response> {
    if let Some(agent) = preset
        .acp_agent()
        .filter(|agent| acp.agent(*agent).is_none())
    {
        return Err(refused(
            ErrorCode::NotFound,
            format!("{agent} {UNKNOWN_ACP_AGENT}: {}", known_agents(acp)),
        ));
    }
    if !runs_as_subagent(preset) {
        return Err(refused(ErrorCode::Unsupported, NOT_A_WORKER));
    }
    Ok(())
}

#[cfg(test)]
mod tests;

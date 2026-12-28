use futures::channel::oneshot;
use krad_agents::{ErrorCode, Incoming, Response};
use krad_domain::{
    AgentPreset, AgentState, ChatBookmarks, ChatCheckpoints, ChatChoice, ChatUsage,
    EnvironmentName, GroupId, NodeKind, TerminalId, TerminalNode, TextScale, WorkerSurface,
};
use krad_protocol::AgentRef;
use std::collections::HashMap;

use crate::chats::{runs_in_runtime, Launch};

mod closing;
mod naming;
mod spawning;

pub use crate::repo::removal::removal_outcome;
pub(crate) use crate::repo::removal::{
    remove_settled, LeadRemovals, Removal, RemovalPlace, WORKTREE_IN_USE,
};
pub use closing::{closed_target, refusal_error};
pub(crate) use naming::{harness_offering, harnesses_to_list, named_model, WantedModel};
pub(crate) use spawning::{
    can_work, lead_terminal, plan_worker, PendingWorker, SpawnPlan, WorkerAsker, WorkerOrder,
    WorkerWish,
};

const WORKER_FAILED: &str = "The worker could not start";
const WORKER_CLOSED_EARLY: &str = "The worker was closed before it started";

#[must_use]
pub(crate) fn runs_as_worker(agent: AgentPreset) -> bool {
    agent.worker_surface() == WorkerSurface::Chat && runs_in_runtime(agent)
}

#[must_use]
pub(crate) fn runs_as_subagent(agent: AgentPreset) -> bool {
    runs_as_worker(agent) || agent == AgentPreset::Gateway
}

#[must_use]
pub(crate) fn worker_node(
    id: TerminalId,
    label: &str,
    agent: AgentPreset,
    group: Option<GroupId>,
) -> TerminalNode {
    TerminalNode {
        id,
        title: TerminalNode::first_title(label, id),
        state: AgentState::Idle,
        harness: Some(agent),
        resume: None,
        group,
        text_scale: TextScale::default(),
        kind: NodeKind::Chat,
        file: None,
        extension: None,
        bookmarks: ChatBookmarks::default(),
        usage: ChatUsage::default(),
        checkpoints: ChatCheckpoints::default(),
        choice: ChatChoice::default(),
        cloud: None,
    }
}

#[derive(Debug, Default)]
pub(crate) struct Workers {
    launches: HashMap<AgentRef, oneshot::Sender<Response>>,
    waiters: Vec<(AgentRef, oneshot::Sender<Response>)>,
    owed: Vec<OwedReport>,
    pub(crate) held: Vec<HeldSpawn>,
}

#[derive(Debug)]
pub(crate) struct HeldSpawn {
    pub(crate) incoming: Incoming,
    pub(crate) place: EnvironmentName,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct OwedReport {
    pub(crate) worker: AgentRef,
    pub(crate) to: AgentRef,
    pub(crate) task: String,
    pub(crate) ran_on: String,
    pub(crate) origin: OwedSince,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum OwedSince {
    ThisRun,
    EarlierRun,
}

impl Workers {
    pub(crate) fn launching(&mut self, worker: AgentRef, reply: oneshot::Sender<Response>) {
        self.launches.insert(worker, reply);
    }

    pub(crate) fn is_launching(&self, worker: &AgentRef) -> bool {
        self.launches.contains_key(worker)
    }

    pub(crate) fn follow(&mut self, launch: impl Fn(&AgentRef) -> Launch) -> Vec<AgentRef> {
        let decided: Vec<(AgentRef, Launch)> = self
            .launches
            .keys()
            .map(|worker| (worker.clone(), launch(worker)))
            .filter(|(_, launch)| *launch != Launch::Pending)
            .collect();
        decided
            .into_iter()
            .filter_map(|(worker, launch)| {
                let reply = self.launches.remove(&worker)?;
                let (response, failed) = match launch {
                    Launch::Started => (
                        Response::Spawned {
                            terminal: worker.terminal.as_u64(),
                        },
                        None,
                    ),
                    Launch::Failed(error) => (
                        Response::error(ErrorCode::Failed, format!("{WORKER_FAILED}: {error}")),
                        Some(worker),
                    ),
                    Launch::Pending => return None,
                };
                if reply.send(response).is_err() {
                    tracing::trace!("the lead left before its worker started");
                }
                failed
            })
            .collect()
    }

    pub(crate) fn owe(&mut self, report: OwedReport) {
        self.forget_owed(&report.worker);
        self.owed.push(report);
    }

    pub(crate) fn owed(&self) -> &[OwedReport] {
        &self.owed
    }

    pub(crate) fn forget_owed(&mut self, worker: &AgentRef) -> Option<OwedReport> {
        let at = self.owed.iter().position(|owed| owed.worker == *worker)?;
        Some(self.owed.remove(at))
    }

    pub(crate) fn wait(&mut self, target: AgentRef, reply: oneshot::Sender<Response>) {
        self.waiters.push((target, reply));
    }

    pub(crate) fn settle(&mut self, answer: impl Fn(&AgentRef) -> Option<Response>) {
        self.waiters.retain(|(_, reply)| !reply.is_canceled());
        let (done, waiting): (Vec<_>, Vec<_>) = std::mem::take(&mut self.waiters)
            .into_iter()
            .map(|(target, reply)| (answer(&target), target, reply))
            .partition(|(response, _, _)| response.is_some());
        self.waiters = waiting
            .into_iter()
            .map(|(_, target, reply)| (target, reply))
            .collect();
        for (response, _, reply) in done {
            let Some(response) = response else {
                continue;
            };
            if reply.send(response).is_err() {
                tracing::trace!("a waiter left before its target settled");
            }
        }
    }

    pub(crate) fn closed(&mut self, worker: &AgentRef) {
        let Some(reply) = self.launches.remove(worker) else {
            return;
        };
        let closed = Response::error(ErrorCode::Failed, WORKER_CLOSED_EARLY);
        if reply.send(closed).is_err() {
            tracing::trace!("the lead left before its worker closed");
        }
    }
}

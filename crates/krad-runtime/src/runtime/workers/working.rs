use futures::channel::oneshot;
use krad_agents::{
    Caller, CloseOrder, CloseTarget, ErrorCode, Incoming, Request, Response, WorktreeFate,
};
use krad_domain::{AgentPreset, AgentState, EnvironmentName, TerminalId, WhenWorking};
use krad_protocol::AgentRef;

use super::closing::LeadClose;
use super::spawning::NOT_A_SPAWN;
use crate::chats::Launch;
use crate::runtime::Runtime;
use crate::workers::{refusal_error, WorkerWish};

pub(in crate::runtime) fn reply_with(reply: oneshot::Sender<Response>, response: Response) {
    if reply.send(response).is_err() {
        tracing::trace!("a lead left before its answer");
    }
}

pub(in crate::runtime) fn agent(environment: &EnvironmentName, terminal: TerminalId) -> AgentRef {
    AgentRef {
        environment: environment.clone(),
        terminal,
    }
}

impl Runtime {
    pub(in crate::runtime) fn answer_for_leads(&mut self, incoming: Incoming) -> Option<Incoming> {
        if let (Caller::Terminal(caller), Request::Spawn { .. }) =
            (&incoming.from, &incoming.request)
        {
            let caller = AgentRef {
                environment: EnvironmentName::new(caller.environment.clone()),
                terminal: TerminalId(caller.terminal),
            };
            self.spawn_from_terminal(&caller, &incoming.request, incoming.reply);
            return None;
        }
        let Caller::Lead(lead) = &incoming.from else {
            return Some(incoming);
        };
        let lead = lead.clone();
        match &incoming.request {
            Request::Spawn { .. } => {
                let own = self
                    .asking_agent(&incoming.from)
                    .and_then(|asker| self.own_harness(&asker));
                let place = EnvironmentName::new(lead.environment.clone());
                match self.wished(&place, own, &incoming.request) {
                    Ok(wish) => self.spawn_worker(&lead, wish, incoming.reply),
                    Err(response) => reply_with(incoming.reply, response),
                }
                None
            }
            Request::Close(order) => {
                let order = *order;
                match self.close_as_lead(&lead, order) {
                    LeadClose::Removing(plans) => {
                        let environment = EnvironmentName::new(lead.environment.clone());
                        self.close_removing(&environment, &plans, incoming.reply);
                        None
                    }
                    LeadClose::Refused(refusal) => {
                        reply_with(incoming.reply, Response::Error(refusal_error(refusal)));
                        None
                    }
                    LeadClose::Closed(closed) => {
                        reply_with(incoming.reply, Response::Closed(closed));
                        None
                    }
                }
            }
            Request::CloseSession { session } => {
                let session = *session;
                let order = CloseOrder {
                    target: CloseTarget::Session(session),
                    when_working: WhenWorking::CancelTurn,
                    worktree: WorktreeFate::Keep,
                };
                match self.close_as_lead(&lead, order) {
                    LeadClose::Removing(_) => Some(incoming),
                    LeadClose::Refused(refusal) => {
                        reply_with(incoming.reply, Response::Error(refusal_error(refusal)));
                        None
                    }
                    LeadClose::Closed(_) => {
                        reply_with(incoming.reply, Response::SessionClosed { session });
                        None
                    }
                }
            }
            _ => Some(incoming),
        }
    }

    pub(super) fn wished<'a>(
        &self,
        place: &EnvironmentName,
        own: Option<AgentPreset>,
        request: &'a Request,
    ) -> Result<WorkerWish<'a>, Response> {
        let Request::Spawn {
            agent,
            worktree,
            title,
            task,
            model,
        } = request
        else {
            return Err(Response::error(ErrorCode::Unsupported, NOT_A_SPAWN));
        };
        Ok(WorkerWish {
            preset: self.spawned_harness(place, own, (*agent, model.as_ref()))?,
            worktree: worktree.as_deref(),
            title: title.as_deref(),
            task,
            effort: None,
            model: model.as_ref(),
        })
    }

    pub(in crate::runtime) fn follow_workers(&mut self) {
        let (chats, hosts) = (&self.chats, &self.hosts);
        let launch = |worker: &AgentRef| match chats.launch(worker) {
            Launch::Pending => chats
                .start_failure(worker)
                .or_else(|| hosts.unreachable(&worker.environment))
                .map_or(Launch::Pending, |reason| Launch::Failed(reason.to_owned())),
            launch => launch,
        };
        for failed in self.workers.follow(launch) {
            self.report_collected(&failed);
            self.forget_away(&failed);
            self.close_worker(&failed, true);
        }
    }

    pub(in crate::runtime) fn is_busy(
        &self,
        environment: &EnvironmentName,
        terminal: TerminalId,
    ) -> bool {
        let worker = agent(environment, terminal);
        let working = self
            .environments
            .data(environment)
            .and_then(|data| data.nodes.iter().find(|node| node.id == terminal))
            .is_some_and(|node| {
                matches!(
                    node.state,
                    AgentState::Working | AgentState::WaitingForInput
                )
            });
        working || self.chats.is_busy(&worker) || self.workers.is_launching(&worker)
    }
}

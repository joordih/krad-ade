use futures::channel::oneshot;
use krad_agents::{ErrorCode, LeadHandle, Request, Response};
use krad_chat::{new_session_id, LiveSession};
use krad_domain::{
    worker_mode, AgentPreset, EnvironmentData, EnvironmentName, GroupId, Host, ModelId, ModelOffer,
    NodeEdit, NodeKind, NodePlace, Prompt, SessionEdit, SessionId, SessionLead, TerminalId,
};
use krad_protocol::AgentRef;
use std::borrow::Cow;

use super::working::{agent, reply_with};
use crate::chats::{ChatBrief, ChatRole, ChatStart};
use crate::environments::UNKNOWN_ENVIRONMENT;
use crate::runtime::Runtime;
use crate::workers::{
    harness_offering, lead_terminal, named_model, plan_worker, runs_as_subagent, worker_node,
    PendingWorker, SpawnPlan, WorkerAsker, WorkerOrder, WorkerWish,
};

pub(super) const NOT_A_SPAWN: &str = "Only a spawn starts a subagent";
const NAME_A_HARNESS: &str = "Name the harness the subagent runs on";

pub(super) struct SpawnRefused {
    pub(super) reply: oneshot::Sender<Response>,
    pub(super) response: Response,
}

pub(super) fn subagent_harnesses(own: Option<AgentPreset>) -> impl Iterator<Item = AgentPreset> {
    let others = AgentPreset::NATIVE
        .into_iter()
        .map(AgentPreset::as_subagent)
        .filter(move |harness| {
            Some(*harness) != own && *harness != AgentPreset::Gateway && runs_as_subagent(*harness)
        });
    own.into_iter().chain(others)
}

impl Runtime {
    pub(super) fn spawn_from_terminal(
        &mut self,
        caller: &AgentRef,
        request: &Request,
        reply: oneshot::Sender<Response>,
    ) {
        let own = self.own_harness(caller);
        let wish = self
            .wished(&caller.environment, own, request)
            .and_then(|wish| self.spawn_allowed(caller, wish).map(|()| wish));
        let wish = match wish {
            Ok(wish) => wish,
            Err(response) => {
                reply_with(reply, response);
                return;
            }
        };
        match self.adopted_lead(caller) {
            Some(lead) => self.spawn_worker(&lead, wish, reply),
            None => self.spawn_for_caller(caller, wish, reply),
        }
    }

    pub(super) fn spawn_worker(
        &mut self,
        lead: &LeadHandle,
        wish: WorkerWish<'_>,
        reply: oneshot::Sender<Response>,
    ) {
        if let Err(refused) = self.start_worker(lead, wish, reply) {
            reply_with(refused.reply, refused.response);
        }
    }

    fn spawn_allowed(&self, caller: &AgentRef, wish: WorkerWish<'_>) -> Result<(), Response> {
        let data = self
            .environments
            .data(&caller.environment)
            .ok_or_else(|| Response::error(ErrorCode::NotFound, UNKNOWN_ENVIRONMENT))?;
        let order = WorkerOrder {
            asker: WorkerAsker::Caller(caller.terminal),
            wish,
        };
        plan_worker(data, &self.settings.current.acp, &order)?;
        self.worker_model(data, wish).map(drop)
    }

    pub(super) fn own_harness(&self, asker: &AgentRef) -> Option<AgentPreset> {
        let data = self.environments.data(&asker.environment)?;
        let node = data.nodes.iter().find(|node| node.id == asker.terminal)?;
        node.harness.filter(|harness| runs_as_subagent(*harness))
    }

    pub(super) fn spawned_harness(
        &self,
        place: &EnvironmentName,
        own: Option<AgentPreset>,
        (named, model): (Option<AgentPreset>, Option<&ModelId>),
    ) -> Result<AgentPreset, Response> {
        if let Some(named) = named {
            return Ok(named.as_subagent());
        }
        let data = self
            .environments
            .data(place)
            .ok_or_else(|| Response::error(ErrorCode::NotFound, UNKNOWN_ENVIRONMENT))?;
        let Some(model) = model else {
            return own.ok_or_else(|| Response::error(ErrorCode::NotFound, NAME_A_HARNESS));
        };
        let listings: Vec<_> = subagent_harnesses(own)
            .map(|harness| (harness, self.subagent_offers(&data.host, harness)))
            .collect();
        let listings: Vec<_> = listings
            .iter()
            .map(|(harness, offers)| (*harness, offers.as_ref()))
            .collect();
        let gateway = if own == Some(AgentPreset::Gateway) {
            Cow::default()
        } else {
            self.subagent_offers(&data.host, AgentPreset::Gateway)
        };
        harness_offering(model, &listings, &gateway)
            .map_err(|message| Response::error(ErrorCode::NotFound, message))
    }

    pub(super) fn subagent_offers(
        &self,
        host: &Host,
        harness: AgentPreset,
    ) -> Cow<'_, [ModelOffer]> {
        if harness == AgentPreset::Gateway {
            return self.gateway.offers().cloned().collect::<Vec<_>>().into();
        }
        self.models.offers(host, harness).into()
    }

    pub(super) fn worker_model(
        &self,
        data: &EnvironmentData,
        wish: WorkerWish<'_>,
    ) -> Result<Option<ModelId>, Response> {
        let offers = self.subagent_offers(&data.host, wish.preset);
        wish.model
            .map(|model| named_model(model, &offers))
            .transpose()
            .map_err(|message| Response::error(ErrorCode::NotFound, message))
    }

    pub(super) fn adopted_lead(&mut self, caller: &AgentRef) -> Option<LeadHandle> {
        let data = self.environments.data(&caller.environment)?;
        let node = data
            .nodes
            .iter()
            .find(|node| node.id == caller.terminal && node.kind == NodeKind::Chat)?;
        let session = data.session(data.session_of(caller.terminal)?)?;
        if session.lead.is_some() || session.group.is_none() {
            return None;
        }
        let (session, lead) = (
            session.id,
            SessionLead::spawned_by(caller.terminal, node.harness?),
        );
        self.environments.edit(
            caller.environment.clone(),
            &SessionEdit::MakeLead { session, lead }.into(),
            None,
            &mut self.outbox,
        );
        Some(LeadHandle {
            environment: caller.environment.as_str().to_owned(),
            session: session.as_u64(),
            chat: None,
        })
    }

    pub(super) fn start_worker(
        &mut self,
        lead: &LeadHandle,
        wish: WorkerWish<'_>,
        reply: oneshot::Sender<Response>,
    ) -> Result<(), SpawnRefused> {
        let environment = EnvironmentName::new(lead.environment.clone());
        let order = WorkerOrder {
            asker: WorkerAsker::Lead(SessionId(lead.session)),
            wish,
        };
        self.spawn_ordered(&environment, &order, reply)
    }

    pub(super) fn spawn_for_caller(
        &mut self,
        caller: &AgentRef,
        wish: WorkerWish<'_>,
        reply: oneshot::Sender<Response>,
    ) {
        let order = WorkerOrder {
            asker: WorkerAsker::Caller(caller.terminal),
            wish,
        };
        if let Err(refused) = self.spawn_ordered(&caller.environment, &order, reply) {
            reply_with(refused.reply, refused.response);
        }
    }

    fn spawn_ordered(
        &mut self,
        environment: &EnvironmentName,
        order: &WorkerOrder<'_>,
        reply: oneshot::Sender<Response>,
    ) -> Result<(), SpawnRefused> {
        let Some(data) = self.environments.data(environment) else {
            let response = Response::error(ErrorCode::NotFound, UNKNOWN_ENVIRONMENT);
            return Err(SpawnRefused { reply, response });
        };
        let plan = match plan_worker(data, &self.settings.current.acp, order) {
            Ok(plan) => plan,
            Err(response) => return Err(SpawnRefused { reply, response }),
        };
        let model = match self.worker_model(data, order.wish) {
            Ok(model) => model,
            Err(response) => return Err(SpawnRefused { reply, response }),
        };
        let SpawnPlan {
            group,
            spawn,
            brief,
            mode_of,
            cloud,
        } = plan;
        let report_to = match order.asker {
            WorkerAsker::Lead(lead) => lead_terminal(data, lead),
            WorkerAsker::Caller(caller) => Some(caller),
        }
        .map(|asker| agent(environment, asker))
        .filter(|asker| self.chats.is_open(asker));
        let mode =
            mode_of.and_then(|terminal| self.chats.permission_mode(&agent(environment, terminal)));
        let pending = PendingWorker {
            spawn,
            preset: order.wish.preset,
            brief,
            mode,
            model,
            effort: order.wish.effort,
            cloud,
            report_to,
            reply,
        };
        match order.wish.worktree {
            Some(name) => self.spawn_in_worktree(environment, group, name, pending),
            None => self.open_worker(environment, pending, group),
        }
        Ok(())
    }

    pub(super) fn open_worker(
        &mut self,
        environment: &EnvironmentName,
        pending: PendingWorker,
        group: GroupId,
    ) {
        let Some(data) = self.environments.data(environment) else {
            reply_with(
                pending.reply,
                Response::error(ErrorCode::NotFound, UNKNOWN_ENVIRONMENT),
            );
            return;
        };
        let PendingWorker {
            spawn,
            preset,
            brief,
            mode,
            model,
            effort,
            cloud,
            report_to,
            reply,
        } = pending;
        let id = TerminalId(data.next_id);
        let opened_session = data.next_session_id();
        let label = self.settings.current.acp.harness_name(preset);
        let task = spawn.task.clone();
        let mut node = worker_node(id, &label, preset, Some(group));
        node.choice.model.clone_from(&model);
        node.choice.effort = effort;
        let opened = NodeEdit::Open {
            node: Box::new(node),
            place: NodePlace::Worker {
                session: opened_session,
                spawn,
                cloud,
            },
        };
        self.environments
            .edit(environment.clone(), &opened.into(), None, &mut self.outbox);
        let worker = agent(environment, id);
        if let Some(to) = report_to {
            self.note_away(&worker, &to, &task);
            self.owe_report(&worker, to, &task);
        }
        let start = ChatStart {
            harness: preset,
            brief: ChatBrief {
                model,
                effort,
                permission_mode: worker_mode(mode, preset),
                mcp_servers: None,
                role: ChatRole::Agent,
                ..ChatBrief::default()
            },
            prepared: None,
            session: LiveSession::Start(new_session_id()),
            messages: Vec::new(),
            queued: vec![Prompt::from(brief)],
            notices: Vec::new(),
        };
        tracing::info!(worker = id.as_u64(), "a worker started in the runtime");
        self.open_chat(&worker, start);
        self.workers.launching(worker, reply);
    }
}

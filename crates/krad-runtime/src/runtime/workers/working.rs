use futures::channel::oneshot;
use krad_agents::{
    Caller, CloseOrder, CloseTarget, Closed, ErrorCode, Incoming, LeadHandle, Request, Response,
    WorktreeFate, WorktreeLeft, WorktreeOutcome,
};
use krad_chat::{new_session_id, LiveSession};
use krad_domain::{
    worker_mode, AgentPreset, AgentState, ClosePlan, CloseRefusal, CloseSubject, EnvironmentData,
    EnvironmentName, GroupId, ModelId, NodeEdit, NodeKind, NodePlace, Prompt, SessionEdit,
    SessionId, SessionLead, TerminalId, WhenWorking,
};
use krad_protocol::AgentRef;

use crate::chats::{ChatBrief, ChatRole, ChatStart, Launch};
use crate::environments::UNKNOWN_ENVIRONMENT;
use crate::runtime::Runtime;
use crate::workers::{
    closed_target, harness_offering, lead_terminal, named_model, plan_worker, refusal_error,
    runs_as_worker, worker_node, PendingWorker, SpawnPlan, WorkerAsker, WorkerOrder, WorkerWish,
};

const NOT_A_SPAWN: &str = "Only a spawn starts a subagent";
const NAME_A_HARNESS: &str = "Name the harness the subagent runs on";

pub(super) enum LeadClose {
    Removing(Vec<ClosePlan>),
    Refused(CloseRefusal),
    Closed(Vec<Closed>),
}

pub(super) struct SpawnRefused {
    pub(super) reply: oneshot::Sender<Response>,
    pub(super) response: Response,
}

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

    fn spawn_from_terminal(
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

    fn spawn_worker(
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
        node.harness.filter(|harness| runs_as_worker(*harness))
    }

    fn spawned_harness(
        &self,
        place: &EnvironmentName,
        own: Option<AgentPreset>,
        (named, model): (Option<AgentPreset>, Option<&ModelId>),
    ) -> Result<AgentPreset, Response> {
        if let Some(named) = named {
            return Ok(named);
        }
        let data = self
            .environments
            .data(place)
            .ok_or_else(|| Response::error(ErrorCode::NotFound, UNKNOWN_ENVIRONMENT))?;
        let Some(model) = model else {
            return own.ok_or_else(|| Response::error(ErrorCode::NotFound, NAME_A_HARNESS));
        };
        let others = AgentPreset::NATIVE
            .into_iter()
            .filter(|harness| Some(*harness) != own && runs_as_worker(*harness));
        let listings: Vec<_> = own
            .into_iter()
            .chain(others)
            .map(|harness| (harness, self.models.offers(&data.host, harness)))
            .collect();
        harness_offering(model, &listings)
            .map_err(|message| Response::error(ErrorCode::NotFound, message))
    }

    pub(super) fn worker_model(
        &self,
        data: &EnvironmentData,
        wish: WorkerWish<'_>,
    ) -> Result<Option<ModelId>, Response> {
        let offers = self.models.offers(&data.host, wish.preset);
        wish.model
            .map(|model| named_model(model, offers))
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

    pub(in crate::runtime) fn follow_workers(&mut self) {
        let (chats, hosts) = (&self.chats, &self.hosts);
        let launch = |worker: &AgentRef| match chats.launch(worker) {
            Launch::Pending => hosts
                .unreachable(&worker.environment)
                .map_or(Launch::Pending, |reason| Launch::Failed(reason.to_owned())),
            launch => launch,
        };
        for failed in self.workers.follow(launch) {
            self.report_collected(&failed);
            self.forget_away(&failed);
            self.close_worker(&failed, true);
        }
    }

    pub(in crate::runtime) fn stop_worker(&mut self, worker: &AgentRef) {
        self.workers.closed(worker);
        self.chats.close(worker, &mut self.outbox);
        self.terminals.close(worker);
        self.stop_cloud_node(worker);
    }

    pub(in crate::runtime) fn close_worker(&mut self, worker: &AgentRef, forget: bool) {
        self.stop_worker(worker);
        let environment = worker.environment.clone();
        if forget {
            let forgotten = NodeEdit::ForgetWorker {
                terminal: worker.terminal,
            };
            self.environments.edit(
                environment.clone(),
                &forgotten.into(),
                None,
                &mut self.outbox,
            );
        }
        let closed = NodeEdit::Close {
            terminal: worker.terminal,
        };
        self.environments
            .edit(environment, &closed.into(), None, &mut self.outbox);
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

    fn close_plans(
        &self,
        environment: &EnvironmentName,
        lead: SessionId,
        order: CloseOrder,
    ) -> Result<Vec<ClosePlan>, CloseRefusal> {
        let data = self
            .environments
            .data(environment)
            .ok_or(CloseRefusal::Unknown)?;
        let busy = |terminal| self.is_busy(environment, terminal);
        let subjects = match order.target {
            CloseTarget::Agent(terminal) => vec![CloseSubject::Worker(TerminalId(terminal))],
            CloseTarget::Session(session) => vec![CloseSubject::Session(SessionId(session))],
            CloseTarget::AllIdle => data
                .idle_workers(lead, busy)
                .into_iter()
                .map(CloseSubject::Worker)
                .collect(),
        };
        subjects
            .into_iter()
            .map(|subject| data.plan_close(lead, subject, order.when_working, busy))
            .collect()
    }

    pub(super) fn close_as_lead(&mut self, lead: &LeadHandle, order: CloseOrder) -> LeadClose {
        let environment = EnvironmentName::new(lead.environment.clone());
        let plans = match self.close_plans(&environment, SessionId(lead.session), order) {
            Ok(plans) => plans,
            Err(refusal) => return LeadClose::Refused(refusal),
        };
        let removes = order.worktree == WorktreeFate::Remove
            && plans
                .iter()
                .any(|plan| plan.worktree.is_some() || plan.cloud.is_some());
        if removes {
            return LeadClose::Removing(plans);
        }
        LeadClose::Closed(
            plans
                .iter()
                .map(|plan| self.close_planned(&environment, plan))
                .collect(),
        )
    }

    pub(in crate::runtime) fn close_planned(
        &mut self,
        environment: &EnvironmentName,
        plan: &ClosePlan,
    ) -> Closed {
        tracing::info!(subject = ?plan.subject, "lead closes in the runtime");
        let local = plan.worktree.and_then(|group| {
            let data = self.environments.data(environment)?;
            Some(data.group(group)?.root.clone())
        });
        let on_runner = plan
            .cloud
            .as_ref()
            .map(|cloud| cloud.placement.worktree.clone());
        let worktree = on_runner.or(local).map(|path| WorktreeLeft {
            path,
            outcome: WorktreeOutcome::Kept,
        });
        if let CloseSubject::Session(session) = plan.subject {
            let archived = if self.settings.current.archive_retention.keeps() {
                SessionEdit::Archive {
                    session,
                    at: self.clock.wall(),
                }
            } else {
                SessionEdit::Leave { session }
            };
            self.environments.edit(
                environment.clone(),
                &archived.into(),
                None,
                &mut self.outbox,
            );
        }
        for terminal in &plan.cancel {
            self.chats
                .stop_turn(&agent(environment, *terminal), &mut self.outbox);
        }
        for terminal in &plan.terminals {
            self.report_collected(&agent(environment, *terminal));
            self.close_worker(&agent(environment, *terminal), false);
        }
        if let CloseSubject::Session(session) = plan.subject {
            self.environments.edit(
                environment.clone(),
                &SessionEdit::Close { session }.into(),
                None,
                &mut self.outbox,
            );
        }
        Closed {
            target: closed_target(plan.subject),
            worktree,
        }
    }
}

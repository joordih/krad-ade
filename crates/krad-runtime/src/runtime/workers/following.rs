use futures::channel::oneshot;
use krad_agents::{Caller, Incoming, Request, Response, TerminalState};
use krad_chat::LiveSession;
use krad_domain::{
    conversation_lines, worker_mode, AgentPreset, AgentState, ChatChoice, CloseSubject,
    EnvironmentName, NodeEdit, NodePlace, PermissionMode, Prompt, ResumeId, SessionId, TerminalId,
    WhenWorking, WorkerSpawn,
};
use krad_protocol::AgentRef;

use crate::bus::closed_worker_infos;
use crate::chats::{runs_in_runtime, ChatBrief, ChatRole, ChatStart};
use crate::runtime::Runtime;
use crate::workers::worker_node;

fn reply_with(reply: oneshot::Sender<Response>, response: Response) {
    if reply.send(response).is_err() {
        tracing::trace!("a bus caller left before its answer");
    }
}

fn agent(environment: &EnvironmentName, terminal: TerminalId) -> AgentRef {
    AgentRef {
        environment: environment.clone(),
        terminal,
    }
}

fn resumed_worker(
    (harness, resume, choice): (AgentPreset, ResumeId, ChatChoice),
    permission_mode: Option<PermissionMode>,
    body: String,
) -> ChatStart {
    ChatStart {
        harness,
        brief: ChatBrief {
            model: choice.model,
            effort: choice.effort,
            permission_mode,
            role: ChatRole::Agent,
            ..ChatBrief::default()
        },
        prepared: None,
        session: LiveSession::Resume(resume),
        messages: Vec::new(),
        queued: vec![Prompt::from(body)],
        notices: Vec::new(),
    }
}

impl Runtime {
    pub(in crate::runtime) fn list_all(&self, incoming: Incoming) -> Option<Incoming> {
        if !matches!(incoming.request, Request::ListAll) {
            return Some(incoming);
        }
        let bus = self.bus.as_ref()?;
        let agents = match &incoming.from {
            Caller::Terminal(terminal) => {
                let environment = EnvironmentName::new(terminal.environment.clone());
                let mut agents = bus.agents_in(&terminal.environment, Some(terminal.terminal));
                agents.extend(
                    self.environments
                        .data(&environment)
                        .map_or_else(Vec::new, closed_worker_infos),
                );
                agents
            }
            Caller::Client => {
                let mut agents = bus.every_agent();
                agents.extend(
                    self.environments
                        .snapshot()
                        .iter()
                        .flat_map(closed_worker_infos),
                );
                agents
            }
            Caller::Lead(_) | Caller::Git(_) => return Some(incoming),
        };
        reply_with(incoming.reply, Response::Agents(agents));
        None
    }

    pub(in crate::runtime) fn answer_on_chats(&mut self, incoming: Incoming) -> Option<Incoming> {
        let (environment, lead) = match &incoming.from {
            Caller::Terminal(terminal) => (terminal.environment.clone(), None),
            Caller::Lead(lead) => (lead.environment.clone(), Some(SessionId(lead.session))),
            Caller::Git(_) | Caller::Client => return Some(incoming),
        };
        let environment = EnvironmentName::new(environment);
        match incoming.request.clone() {
            Request::Read { target, lines } => {
                self.read_chat(&environment, lead, (TerminalId(target), lines), incoming)
            }
            Request::Send { to, body } => match lead {
                Some(lead) => {
                    self.send_to_worker(&environment, lead, (TerminalId(to), body), incoming)
                }
                None => Some(incoming),
            },
            _ => Some(incoming),
        }
    }

    pub(in crate::runtime) fn settled_state(&self, target: &AgentRef) -> Option<TerminalState> {
        if self.terminals.knows(target) && !self.chats.is_open(target) {
            return self.terminal_settled(target);
        }
        let state = self
            .environments
            .data(&target.environment)
            .and_then(|data| data.nodes.iter().find(|node| node.id == target.terminal))
            .map_or(AgentState::Idle, |node| node.state);
        let busy = self.chats.is_busy(target)
            || self.workers.is_launching(target)
            || state == AgentState::Working;
        (!busy).then_some(TerminalState::Running(state))
    }

    fn read_chat(
        &mut self,
        environment: &EnvironmentName,
        lead: Option<SessionId>,
        (target, lines): (TerminalId, usize),
        incoming: Incoming,
    ) -> Option<Incoming> {
        let chat = agent(environment, target);
        let Some(messages) = self.chats.tail(&chat) else {
            return Some(incoming);
        };
        let all = conversation_lines(messages);
        let tail = all[all.len().saturating_sub(lines)..].join("\n");
        let finished = matches!(
            self.settled_state(&chat),
            Some(TerminalState::Running(AgentState::Idle | AgentState::Done))
        );
        if finished && self.is_reader(&incoming.from, &chat) {
            self.report_collected(&chat);
        }
        if let (Some(lead), true) = (lead, finished) {
            self.close_finished_worker(environment, lead, target);
        }
        reply_with(incoming.reply, Response::Screen(tail));
        None
    }

    pub(in crate::runtime) fn close_finished_worker(
        &mut self,
        environment: &EnvironmentName,
        lead: SessionId,
        terminal: TerminalId,
    ) {
        let plan = self.environments.data(environment).and_then(|data| {
            data.plan_close(
                lead,
                CloseSubject::Worker(terminal),
                WhenWorking::Refuse,
                |_| false,
            )
            .ok()
        });
        if let Some(plan) = plan {
            self.close_planned(environment, &plan);
        }
    }

    fn send_to_worker(
        &mut self,
        environment: &EnvironmentName,
        lead: SessionId,
        (target, body): (TerminalId, String),
        incoming: Incoming,
    ) -> Option<Incoming> {
        let chat = agent(environment, target);
        let owned = self
            .environments
            .data(environment)
            .and_then(|data| data.worker(target))
            .filter(|(owner, _)| *owner == lead);
        let Some((_, worker)) = owned else {
            if !self.chats.is_open(&chat) {
                return Some(incoming);
            }
            self.with_chat_work(|chats, work| chats.send_prompt(&chat, Prompt::from(body), work));
            reply_with(
                incoming.reply,
                Response::Submitted {
                    terminal: target.as_u64(),
                },
            );
            return None;
        };
        let task = worker.task.clone();
        if worker.session.is_some() {
            if self.chats.is_open(&chat) {
                self.with_chat_work(|chats, work| {
                    chats.send_prompt(&chat, Prompt::from(body), work);
                });
            } else {
                let lead = self
                    .environments
                    .data(environment)
                    .and_then(|data| data.chat_leading(target))
                    .map(|lead| agent(environment, lead));
                if !self.wake_worker(&chat, lead.as_ref(), body) {
                    return Some(incoming);
                }
            }
        } else if !self.reopen_worker(environment, lead, target, body) {
            return Some(incoming);
        }
        if let Some(to) = self
            .environments
            .data(environment)
            .and_then(|data| data.chat_leading(target))
            .map(|to| agent(environment, to))
            .filter(|to| self.chats.is_open(to))
        {
            self.owe_report(&chat, to, &task);
        }
        reply_with(
            incoming.reply,
            Response::Submitted {
                terminal: target.as_u64(),
            },
        );
        None
    }

    pub(super) fn wake_worker(
        &mut self,
        chat: &AgentRef,
        lead: Option<&AgentRef>,
        body: String,
    ) -> bool {
        let Some(data) = self.environments.data(&chat.environment) else {
            return false;
        };
        let node = data.nodes.iter().find(|node| node.id == chat.terminal);
        let Some((harness, resume, choice)) = node
            .filter(|node| node.cloud.is_none())
            .and_then(|node| Some((node.harness?, node.resume.clone()?, node.choice.clone())))
            .filter(|(harness, ..)| harness.acp_agent().is_none() && runs_in_runtime(*harness))
        else {
            return false;
        };
        let mode = choice.mode.or_else(|| {
            let lead_mode = lead.and_then(|lead| self.chats.permission_mode(lead));
            worker_mode(lead_mode, harness)
        });
        tracing::info!(
            worker = chat.terminal.as_u64(),
            "a lead woke its idle worker in the runtime"
        );
        self.open_chat(chat, resumed_worker((harness, resume, choice), mode, body));
        true
    }

    fn reopen_worker(
        &mut self,
        environment: &EnvironmentName,
        lead: SessionId,
        terminal: TerminalId,
        body: String,
    ) -> bool {
        let Some(data) = self.environments.data(environment) else {
            return false;
        };
        let Some((_, worker)) = data.worker(terminal) else {
            return false;
        };
        let (Some(reopen), task) = (worker.reopen.clone(), worker.task.clone()) else {
            return false;
        };
        let mode = reopen.choice.mode.or_else(|| {
            let lead_mode = data
                .chat_leading(terminal)
                .and_then(|terminal| self.chats.permission_mode(&agent(environment, terminal)));
            worker_mode(lead_mode, reopen.harness)
        });
        let local = data
            .session(lead)
            .is_some_and(|session| session.cloud.is_none());
        let runs_here =
            local && reopen.harness.acp_agent().is_none() && runs_in_runtime(reopen.harness);
        let Some(group) = reopen
            .group
            .filter(|group| runs_here && data.group(*group).is_some())
        else {
            return false;
        };
        let session = data.next_session_id();
        let label = self.settings.current.acp.harness_name(reopen.harness);
        let mut node = worker_node(terminal, &label, reopen.harness, Some(group));
        node.choice = reopen.choice.clone();
        let opened = NodeEdit::Open {
            node: Box::new(node),
            place: NodePlace::Worker {
                session,
                spawn: WorkerSpawn {
                    lead: Some(lead),
                    led_by: None,
                    task,
                },
                cloud: None,
            },
        };
        let resumed = NodeEdit::ResumeWorker {
            terminal,
            resume: reopen.resume.clone(),
        };
        for edit in [opened, resumed] {
            self.environments
                .edit(environment.clone(), &edit.into(), None, &mut self.outbox);
        }
        let start = resumed_worker((reopen.harness, reopen.resume, reopen.choice), mode, body);
        tracing::info!(
            worker = terminal.as_u64(),
            "a lead reopened its worker in the runtime"
        );
        self.open_chat(&agent(environment, terminal), start);
        true
    }

    pub(in crate::runtime) fn keep_chat_resumes(&mut self) {
        for (chat, resume, prompted) in self.chats.resumes() {
            self.environments
                .keep_chat_resume(chat, resume, prompted, &mut self.outbox);
        }
    }

    pub(in crate::runtime) fn settle_waiters(&mut self) {
        let mut workers = std::mem::take(&mut self.workers);
        workers.settle(|target| self.wait_answer(target));
        self.workers = workers;
    }
}

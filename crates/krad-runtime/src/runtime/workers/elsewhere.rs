use futures::channel::oneshot;
use krad_agents::{
    Caller, CloseTarget, Closed, ClosedTarget, ErrorCode, Request, Response, TerminalState,
    WhenWorking,
};
use krad_domain::{
    chat_worker_brief, conversation_lines, AgentState, AwayWorker, EnvironmentData,
    EnvironmentName, GroupId, NodeKind, Prompt, SessionEdit, TerminalGroup, TerminalId,
    WorkerSpawn,
};
use krad_protocol::AgentRef;

use super::working::{agent, reply_with};
use crate::runtime::Runtime;
use crate::workers::{can_work, PendingWorker, WorkerWish};

const ONLY_CHATS_HERE: &str =
    "Only a chat on this computer can start and direct subagents in another environment";
const NO_HOPS: &str =
    "A subagent started from another environment cannot start its own in a third one";
const NOT_YOURS: &str = "That is not a subagent you started in that environment";
const NOT_ELSEWHERE: &str =
    "Only spawn, list, wait, read, send and close work in another environment";
const NO_LEAD: &str = "This chat belongs to no project, so it cannot start subagents";
const CLOSED: &str = "That subagent is closed; its conversation stays in its environment's archive";
const STILL_WORKS: &str = "It is still working; close it with --force to stop it";
const UNKNOWN: &str = "is not an environment of this app. It has";
const NO_PROJECT: &str = "has no project like this one. Open it there first; it has";
const NOTHING: &str = "none";

type Asked = (Caller, Request, oneshot::Sender<Response>);

fn names<'a>(names: impl Iterator<Item = &'a str>) -> String {
    let listed = names.collect::<Vec<_>>().join(", ");
    if listed.is_empty() {
        NOTHING.to_owned()
    } else {
        listed
    }
}

fn folder(group: &TerminalGroup) -> Option<&std::ffi::OsStr> {
    group.root.file_name()
}

fn same_project(home: &TerminalGroup, there: &EnvironmentData) -> Result<GroupId, Response> {
    there
        .groups
        .iter()
        .find(|group| group.name.eq_ignore_ascii_case(&home.name))
        .or_else(|| {
            there
                .groups
                .iter()
                .find(|group| folder(group).is_some() && folder(group) == folder(home))
        })
        .map(|group| group.id)
        .ok_or_else(|| {
            let known = names(there.groups.iter().map(|group| group.name.as_str()));
            let place = there.name.as_str();
            Response::error(
                ErrorCode::NotFound,
                format!("{place} {NO_PROJECT}: {known}"),
            )
        })
}

impl Runtime {
    pub(in crate::runtime) fn answer_elsewhere(
        &mut self,
        from: Caller,
        request: Request,
        reply: oneshot::Sender<Response>,
    ) -> Option<Asked> {
        let Request::Elsewhere {
            environment,
            request,
        } = request
        else {
            return Some((from, request, reply));
        };
        let planned = self
            .asker_here(&from)
            .and_then(|asker| Ok((self.environment_named(&environment)?, asker)));
        let (place, asker) = match planned {
            Ok(planned) => planned,
            Err(refusal) => {
                reply_with(reply, refusal);
                return None;
            }
        };
        if place == asker.environment {
            return Some((from, *request, reply));
        }
        if let Request::Spawn { .. } = *request {
            if let Err((reply, refusal)) = self.spawn_away(&asker, &place, &request, reply) {
                reply_with(reply, refusal);
            }
            return None;
        }
        self.direct_away(&asker, &place, *request, reply);
        None
    }

    fn asker_here(&self, from: &Caller) -> Result<AgentRef, Response> {
        let refused = |message| Response::error(ErrorCode::Forbidden, message);
        let asker = self
            .asking_agent(from)
            .ok_or_else(|| refused(ONLY_CHATS_HERE))?;
        let here = self.environments.data(&asker.environment).filter(|data| {
            let is_chat = data
                .nodes
                .iter()
                .any(|node| node.id == asker.terminal && node.kind == NodeKind::Chat);
            let in_cloud = data
                .session_of(asker.terminal)
                .and_then(|session| data.session(session))
                .is_some_and(|session| session.cloud.is_some());
            data.host.is_local() && is_chat && !in_cloud
        });
        if here.is_none() {
            return Err(refused(ONLY_CHATS_HERE));
        }
        let is_away = self.environments.iter().any(|data| {
            data.away_worker(&asker.environment, asker.terminal)
                .is_some()
        });
        if is_away {
            return Err(refused(NO_HOPS));
        }
        Ok(asker)
    }

    pub(super) fn environment_named(&self, name: &str) -> Result<EnvironmentName, Response> {
        let name = name.trim();
        let known = || self.environments.iter().map(|data| data.name.as_str());
        known()
            .find(|known| *known == name)
            .or_else(|| known().find(|known| known.eq_ignore_ascii_case(name)))
            .map(|known| EnvironmentName::new(known.to_owned()))
            .ok_or_else(|| {
                let listed = names(known());
                Response::error(ErrorCode::NotFound, format!("{name} {UNKNOWN}: {listed}"))
            })
    }

    fn spawn_away(
        &mut self,
        asker: &AgentRef,
        place: &EnvironmentName,
        request: &Request,
        reply: oneshot::Sender<Response>,
    ) -> Result<(), (oneshot::Sender<Response>, Response)> {
        let wish = match self.wished(place, self.own_harness(asker), request) {
            Ok(wish) => wish,
            Err(refusal) => return Err((reply, refusal)),
        };
        let (group, model) = match self.planned_away(asker, place, wish) {
            Ok(planned) => planned,
            Err(refusal) => return Err((reply, refusal)),
        };
        self.adopted_lead(asker);
        let leads = self
            .environments
            .data(&asker.environment)
            .is_some_and(|data| data.session_to_lead(asker.terminal).is_some());
        if !leads {
            return Err((reply, Response::error(ErrorCode::Unsupported, NO_LEAD)));
        }
        self.reach_host(place);
        let pending = PendingWorker {
            spawn: WorkerSpawn {
                lead: None,
                led_by: None,
                task: wish.name().to_owned(),
            },
            preset: wish.preset,
            brief: chat_worker_brief(wish.task),
            mode: self.chats.permission_mode(asker),
            effort: None,
            model,
            cloud: None,
            report_to: Some(asker.clone()),
            reply,
        };
        match wish.worktree {
            Some(name) => self.spawn_in_worktree(place, group, name, pending),
            None => self.open_worker(place, pending, group),
        }
        Ok(())
    }

    fn planned_away(
        &self,
        asker: &AgentRef,
        place: &EnvironmentName,
        wish: WorkerWish<'_>,
    ) -> Result<(GroupId, Option<krad_domain::ModelId>), Response> {
        can_work(&self.settings.current.acp, wish.preset)?;
        let unsupported = || Response::error(ErrorCode::Unsupported, NO_LEAD);
        let home = self
            .environments
            .data(&asker.environment)
            .and_then(|data| data.group_of(asker.terminal))
            .ok_or_else(unsupported)?;
        let there = self.environments.data(place).ok_or_else(unsupported)?;
        Ok((same_project(home, there)?, self.worker_model(there, wish)?))
    }

    fn reach_host(&mut self, place: &EnvironmentName) {
        if let Some(command) = self.hosts.wake_command(place) {
            self.execute_host(command);
        }
    }

    pub(super) fn forget_away(&mut self, worker: &AgentRef) {
        let owner = self.environments.iter().find_map(|data| {
            let (lead, _) = data.away_worker(&worker.environment, worker.terminal)?;
            Some((data.name.clone(), data.session_led_by(lead)?))
        });
        let Some((environment, session)) = owner else {
            return;
        };
        let forgotten = SessionEdit::ForgetAway {
            session,
            environment: worker.environment.clone(),
            terminal: worker.terminal,
        };
        self.environments
            .edit(environment, &forgotten.into(), None, &mut self.outbox);
    }

    pub(super) fn note_away(&mut self, worker: &AgentRef, to: &AgentRef, task: &str) {
        if worker.environment == to.environment {
            return;
        }
        let led = self.environments.data(&to.environment).and_then(|data| {
            let session = data.session_to_lead(to.terminal)?;
            Some((session, data.lead(session)?.terminal))
        });
        let Some((session, first)) = led else {
            return;
        };
        let noted = SessionEdit::NoteAway {
            session,
            worker: AwayWorker {
                environment: worker.environment.clone(),
                terminal: worker.terminal,
                task: task.to_owned(),
                owes_report: false,
                led_by: Some(to.terminal).filter(|chat| first != Some(*chat)),
            },
        };
        self.environments.edit(
            to.environment.clone(),
            &noted.into(),
            None,
            &mut self.outbox,
        );
    }

    fn away_task(&self, asker: &AgentRef, worker: &AgentRef) -> Option<String> {
        let data = self.environments.data(&asker.environment)?;
        let (lead, away) = data.away_worker(&worker.environment, worker.terminal)?;
        (lead == asker.terminal).then(|| away.task.clone())
    }

    fn direct_away(
        &mut self,
        asker: &AgentRef,
        place: &EnvironmentName,
        request: Request,
        reply: oneshot::Sender<Response>,
    ) {
        let target = match &request {
            Request::List => return reply_with(reply, self.list_away(asker, place)),
            Request::Wait { target, .. } | Request::Read { target, .. } => *target,
            Request::Send { to, .. } => *to,
            Request::Close(order) => match order.target {
                CloseTarget::Agent(target) => target,
                _ => return reply_with(reply, not_elsewhere()),
            },
            _ => return reply_with(reply, not_elsewhere()),
        };
        let worker = agent(place, TerminalId(target));
        let Some(task) = self.away_task(asker, &worker) else {
            let refusal = Response::error(ErrorCode::NotFound, NOT_YOURS);
            return reply_with(reply, refusal);
        };
        let answer = match request {
            Request::Wait { .. } => match self.wait_answer(&worker) {
                Some(answer) => answer,
                None => return self.workers.wait(worker, reply),
            },
            Request::Read { lines, .. } => self.read_away(&worker, lines),
            Request::Send { body, .. } => self.send_away(asker, &worker, &task, body),
            Request::Close(order) => self.close_away(&worker, order.when_working),
            _ => not_elsewhere(),
        };
        reply_with(reply, answer);
    }

    fn list_away(&self, asker: &AgentRef, place: &EnvironmentName) -> Response {
        let known = self
            .bus
            .as_ref()
            .map_or_else(Vec::new, |bus| bus.agents_in(place.as_str(), None));
        Response::Agents(
            known
                .into_iter()
                .filter(|info| {
                    let worker = agent(place, TerminalId(info.terminal));
                    self.away_task(asker, &worker).is_some()
                })
                .collect(),
        )
    }

    fn read_away(&mut self, worker: &AgentRef, lines: usize) -> Response {
        let Some(messages) = self.chats.tail(worker) else {
            return Response::error(ErrorCode::NotFound, CLOSED);
        };
        let all = conversation_lines(messages);
        let tail = all[all.len().saturating_sub(lines)..].join("\n");
        let has_finished = matches!(
            self.settled_state(worker),
            Some(TerminalState::Running(AgentState::Idle | AgentState::Done))
        );
        if has_finished {
            self.report_collected(worker);
        }
        Response::Screen(tail)
    }

    fn send_away(
        &mut self,
        asker: &AgentRef,
        worker: &AgentRef,
        task: &str,
        body: String,
    ) -> Response {
        self.reach_host(&worker.environment);
        if self.chats.is_open(worker) {
            self.with_chat_work(|chats, work| {
                chats.send_prompt(worker, Prompt::from(body), work);
            });
        } else if !self.wake_worker(worker, Some(asker), body) {
            return Response::error(ErrorCode::NotFound, CLOSED);
        }
        self.owe_report(worker, asker.clone(), task);
        Response::Submitted {
            terminal: worker.terminal.as_u64(),
        }
    }

    fn close_away(&mut self, worker: &AgentRef, when_working: WhenWorking) -> Response {
        let is_working = self.is_busy(&worker.environment, worker.terminal);
        if is_working && when_working == WhenWorking::Refuse {
            return Response::error(ErrorCode::Busy, STILL_WORKS);
        }
        self.report_collected(worker);
        self.close_worker(worker, false);
        Response::Closed(vec![Closed {
            target: ClosedTarget::Agent(worker.terminal.as_u64()),
            worktree: None,
        }])
    }
}

fn not_elsewhere() -> Response {
    Response::error(ErrorCode::Unsupported, NOT_ELSEWHERE)
}

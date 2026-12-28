use super::Fold;
use crate::features::{chat::WorkerKind, subagents::Subagent};
use krad_domain::{
    model_label, worker_session_name, AgentState, AwayWorker, ChatMessage, EnvironmentData,
    EnvironmentName, GroupId, ModelId, Speaker, TerminalNode, Worker, DEFAULT_CHAT_HARNESS,
};
use krad_protocol::{AgentRef, ChatState, ChatSummary, HistoryAsk, HistoryCursor};
use std::{collections::HashMap, time::SystemTime};

pub(super) const WORKING: &str = "Working";
const STARTING: &str = "Starting";
pub(super) const ANSWER_WANTED: &str = "Waiting for an answer";
const INPUT_WANTED: &str = "Waiting for input";
const IDLE: &str = "Idle";
const DONE: &str = "Done";
const CLOSED: &str = "Closed";
const MAX_LINE_CHARS: usize = 160;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Turn {
    since: SystemTime,
    until: Option<SystemTime>,
}

#[derive(Default)]
pub(super) struct Turns {
    turns: HashMap<AgentRef, Turn>,
    lines: HashMap<AgentRef, String>,
}

fn answer_line(message: &ChatMessage) -> Option<String> {
    if message.speaker != Speaker::Assistant || message.running {
        return None;
    }
    let line = message
        .text
        .lines()
        .map(str::trim)
        .find(|line| !line.is_empty())?;
    Some(line.chars().take(MAX_LINE_CHARS).collect())
}

impl Turns {
    pub(super) fn replace(&mut self, chat: &ChatSummary) {
        self.state(&chat.tail.chat, &chat.state);
        if let Some(line) = chat.tail.messages.iter().rev().find_map(answer_line) {
            self.lines.insert(chat.tail.chat.clone(), line);
        }
    }

    pub(super) fn state(&mut self, chat: &AgentRef, state: &ChatState) {
        if !state.working {
            self.closed(chat);
            return;
        }
        let running = self.turns.get(chat).filter(|turn| turn.until.is_none());
        let since = state
            .working_since
            .or_else(|| running.map(|turn| turn.since))
            .unwrap_or_else(SystemTime::now);
        self.turns.insert(chat.clone(), Turn { since, until: None });
    }

    pub(super) fn closed(&mut self, chat: &AgentRef) {
        if let Some(turn) = self.turns.get_mut(chat) {
            turn.until.get_or_insert_with(SystemTime::now);
        }
    }

    pub(super) fn message(&mut self, chat: &AgentRef, message: &ChatMessage) {
        if let Some(line) = answer_line(message) {
            self.lines.insert(chat.clone(), line);
        }
    }

    pub(super) fn forget(&mut self, environment: &EnvironmentName) {
        self.turns
            .retain(|chat, _| chat.environment != *environment);
        self.lines
            .retain(|chat, _| chat.environment != *environment);
    }
}

impl Fold {
    pub(super) fn leads<'a>(
        &'a self,
        env: &'a EnvironmentData,
    ) -> impl Iterator<Item = (AgentRef, Vec<Subagent>)> + 'a {
        let led = env
            .sessions
            .iter()
            .filter_map(|session| Some((session.group, session.lead.as_ref()?)));
        led.flat_map(move |(group, lead)| {
            lead.chats().into_iter().map(move |terminal| {
                let subagents = lead
                    .workers_of(terminal)
                    .map(|worker| self.subagent(env, group, worker))
                    .chain(
                        lead.away_of(terminal)
                            .filter_map(|away| self.away_subagent(away)),
                    )
                    .collect();
                let chat = AgentRef {
                    environment: env.name.clone(),
                    terminal,
                };
                (chat, subagents)
            })
        })
    }

    fn away_subagent(&self, away: &AwayWorker) -> Option<Subagent> {
        let env = self
            .environments
            .iter()
            .find(|env| env.name == away.environment)?;
        let session = env.session_of(away.terminal);
        let group = session.and_then(|id| env.session(id)?.group);
        let worker = Worker {
            terminal: away.terminal,
            session,
            task: away.task.clone(),
            reopen: None,
            reports_to: None,
            led_by: None,
            spent: krad_domain::Spend::default(),
        };
        Some(Subagent {
            place: Some(env.name.as_str().to_owned()),
            ..self.subagent(env, group, &worker)
        })
    }

    fn subagent(&self, env: &EnvironmentData, group: Option<GroupId>, worker: &Worker) -> Subagent {
        let chat = AgentRef {
            environment: env.name.clone(),
            terminal: worker.terminal,
        };
        let node = env.nodes.iter().find(|node| node.id == worker.terminal);
        let state = self.chats.get(&chat);
        let reopen = worker.reopen.as_ref();
        let choice = node
            .map(|node| &node.choice)
            .or_else(|| reopen.map(|reopen| &reopen.choice));
        let asked = self.asks.get(&chat).is_some_and(|asks| !asks.is_empty());
        let (kind, status) = match (worker.session, state, node.map(|node| node.state)) {
            (None, _, _) => (WorkerKind::Done, CLOSED.to_owned()),
            (_, Some(state), _) => chat_status(state, asked),
            (_, None, Some(state)) => node_status(state),
            (_, None, None) => (WorkerKind::Waiting, STARTING.to_owned()),
        };
        let turn = self.turns.turns.get(&chat);
        let resting = node
            .filter(|_| worker.session.is_some() && state.is_none())
            .and_then(|node| resting_history(env, node));
        Subagent {
            place: None,
            session: worker.session,
            name: worker_session_name(&worker.task),
            harness: state
                .map(|state| state.harness)
                .or_else(|| node.and_then(|node| node.harness))
                .or_else(|| reopen.map(|reopen| reopen.harness))
                .map_or_else(String::new, |preset| preset.display_name().to_owned()),
            kind,
            status,
            model: state
                .and_then(|state| {
                    state
                        .chosen_model
                        .as_ref()
                        .map(ModelId::as_str)
                        .or(state.model.as_deref())
                })
                .or_else(|| choice?.model.as_ref().map(ModelId::as_str))
                .map_or_else(String::new, model_label),
            effort: state
                .and_then(|state| state.effort)
                .or_else(|| choice?.effort),
            line: self.turns.lines.get(&chat).cloned().unwrap_or_default(),
            since: turn.map(|turn| turn.since),
            until: turn.and_then(|turn| turn.until),
            is_live: state.is_some(),
            history: resting.or_else(|| {
                reopen.map(|reopen| HistoryAsk {
                    chat: worker.terminal,
                    harness: reopen.harness,
                    resume: reopen.resume.clone(),
                    root: reopen
                        .group
                        .or(group)
                        .and_then(|group| Some(env.group(group)?.root.clone())),
                    cursor: HistoryCursor::default(),
                })
            }),
            chat,
        }
    }
}

fn resting_history(env: &EnvironmentData, node: &TerminalNode) -> Option<HistoryAsk> {
    Some(HistoryAsk {
        chat: node.id,
        harness: node.harness.unwrap_or(DEFAULT_CHAT_HARNESS),
        resume: node.resume.clone()?,
        root: env.group_of(node.id).map(|group| group.root.clone()),
        cursor: HistoryCursor::default(),
    })
}

fn chat_status(state: &ChatState, asked: bool) -> (WorkerKind, String) {
    if let Some(problem) = &state.problem {
        return (WorkerKind::Error, problem.clone());
    }
    if asked {
        return (WorkerKind::Waiting, ANSWER_WANTED.to_owned());
    }
    if state.working {
        return (WorkerKind::Running, WORKING.to_owned());
    }
    if !state.alive {
        return (WorkerKind::Waiting, STARTING.to_owned());
    }
    (WorkerKind::Done, IDLE.to_owned())
}

fn node_status(state: AgentState) -> (WorkerKind, String) {
    match state {
        AgentState::Working => (WorkerKind::Running, WORKING.to_owned()),
        AgentState::WaitingForInput => (WorkerKind::Waiting, INPUT_WANTED.to_owned()),
        AgentState::Idle => (WorkerKind::Done, IDLE.to_owned()),
        AgentState::Done => (WorkerKind::Done, DONE.to_owned()),
    }
}

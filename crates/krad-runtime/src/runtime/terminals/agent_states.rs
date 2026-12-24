use krad_agents::{AgentInfo, AgentKey};
use krad_domain::{
    agent_event, AgentProgress, AgentState, AgentTrack, AppEvent, AttentionKind, AttentionTarget,
    EnvironmentData, NodeEdit, NodeField, NodeKind, ProcessRun, Sight, StateReason, StateReport,
    TerminalNode, TerminalState, WebhookId,
};
use krad_protocol::{
    AgentRef, AgentStateChanged, AttentionCommand, EventKind, HookHeard, HookOrigin,
    TerminalClassified, TerminalProgramStatus, TerminalSummary,
};
use std::collections::{BTreeSet, HashMap, HashSet};

use crate::runtime::Runtime;

const SAID_SEPARATOR: &str = ": ";

#[derive(Debug, Default)]
pub(crate) struct AgentStates {
    tracks: HashMap<AgentRef, AgentTrack>,
}

impl AgentStates {
    pub(crate) fn track(&self, agent: &AgentRef) -> Option<&AgentTrack> {
        self.tracks.get(agent)
    }

    fn keep_only(&mut self, present: &HashSet<AgentRef>) {
        self.tracks.retain(|agent, _| present.contains(agent));
    }
}

#[derive(Debug)]
pub(in crate::runtime) enum Heard {
    Report(StateReport, BTreeSet<WebhookId>),
    ChatTurn,
}

pub(in crate::runtime) fn heard(event: &EventKind) -> Option<(AgentRef, Heard)> {
    let plain =
        |agent: &AgentRef, report| Some((agent.clone(), Heard::Report(report, BTreeSet::new())));
    match event {
        EventKind::TerminalClassified(TerminalClassified { terminal, state }) => {
            plain(terminal, StateReport::Heuristic(*state))
        }
        EventKind::AgentHooked(HookHeard {
            agent,
            state: Some(state),
            origin,
            ..
        }) => {
            let delivered = match origin {
                HookOrigin::Replayed { delivered } => delivered.clone(),
                HookOrigin::Live => BTreeSet::new(),
            };
            Some((
                agent.clone(),
                Heard::Report(StateReport::Hook(*state), delivered),
            ))
        }
        EventKind::OpencodeTerminalState { terminal, state }
        | EventKind::AntigravityTurnState { terminal, state } => {
            plain(terminal, StateReport::Hook(*state))
        }
        EventKind::TerminalEnded(TerminalSummary {
            terminal,
            run: ProcessRun::Exited { .. },
            ..
        }) => plain(terminal, StateReport::Exited),
        EventKind::ChatState { chat, .. }
        | EventKind::ChatAskSettled { chat, .. }
        | EventKind::ChatOpened { chat, .. } => Some((chat.clone(), Heard::ChatTurn)),
        EventKind::ChatAsk(ask) => Some((ask.chat.clone(), Heard::ChatTurn)),
        _ => None,
    }
}

const fn lists_as_agent(node: &TerminalNode) -> bool {
    node.file.is_none() && matches!(node.kind, NodeKind::Terminal | NodeKind::Chat)
}

const fn waiting_reason(kind: AttentionKind) -> Option<StateReason> {
    match kind {
        AttentionKind::Permission => Some(StateReason::PermissionPending),
        AttentionKind::Ask => Some(StateReason::AskPending),
        AttentionKind::Error | AttentionKind::Finished => None,
    }
}

fn node_of<'a>(data: &'a EnvironmentData, agent: &AgentRef) -> Option<&'a TerminalNode> {
    data.nodes.iter().find(|node| node.id == agent.terminal)
}

impl Runtime {
    pub(in crate::runtime) fn decide_agent_states(
        &mut self,
        heard: Vec<(AgentRef, Heard)>,
        any_new_events: bool,
    ) {
        let before = self.outbox.len();
        let program = self.terminals.take_program_reports();
        for (agent, heard) in heard {
            match heard {
                Heard::Report(report, delivered) => {
                    self.decide_agent_state(&agent, report, &delivered);
                }
                Heard::ChatTurn => self.decide_chat_turn(&agent),
            }
        }
        for (agent, report) in program {
            self.decide_agent_state(&agent, report, &BTreeSet::new());
        }
        if any_new_events || self.outbox.len() > before {
            self.sync_agent_directory();
        }
    }

    fn decide_chat_turn(&mut self, agent: &AgentRef) {
        let Some(turn) = self.chats.turn(agent) else {
            return;
        };
        let decided = self.decide_agent_state(
            agent,
            StateReport::Chat(turn.agent_state()),
            &BTreeSet::new(),
        );
        if decided.is_some() && turn.failed && !turn.working {
            self.raise_agent_attention(agent, AttentionKind::Error);
        }
    }

    pub(super) fn agent_seen(&mut self, agent: &AgentRef) {
        self.decide_agent_state(agent, StateReport::Seen, &BTreeSet::new());
    }

    pub(super) fn decide_agent_state(
        &mut self,
        agent: &AgentRef,
        report: StateReport,
        delivered: &BTreeSet<WebhookId>,
    ) -> Option<AgentState> {
        let node = self
            .environments
            .data(&agent.environment)
            .and_then(|data| node_of(data, agent).cloned())?;
        let track = self.agent_states.tracks.entry(agent.clone()).or_default();
        let decision = track.decide(node.state, report);
        let reason = track.reason();
        let said = track
            .leading_record()
            .and_then(|record| record.message.clone());
        if decision.records_changed {
            let records = track.records().sorted();
            self.outbox
                .push(EventKind::TerminalProgramStatus(TerminalProgramStatus {
                    terminal: agent.clone(),
                    records,
                }));
        }
        let next = decision.state?;
        let previous = node.state;
        let edit = NodeEdit::Set {
            terminal: agent.terminal,
            field: NodeField::State(next),
        };
        self.environments.edit(
            agent.environment.clone(),
            &edit.into(),
            None,
            &mut self.outbox,
        );
        self.publish_agent_event(agent, &node, previous, next, delivered);
        let waiting_for = self.front_ask(agent).unwrap_or(AttentionKind::Ask);
        let observe = AttentionCommand::Observe {
            target: AttentionTarget::new(agent.environment.clone(), agent.terminal),
            previous,
            next,
            waiting_for,
            sight: Sight::Unwatched,
            title: said.map_or_else(
                || node.title.clone(),
                |said| format!("{}{SAID_SEPARATOR}{said}", node.title),
            ),
        };
        self.attention.execute(&observe, &mut self.outbox);
        if reason == Some(StateReason::ProgramFailed) {
            self.raise_agent_attention(agent, AttentionKind::Error);
        }
        self.outbox
            .push(EventKind::AgentStateChanged(AgentStateChanged {
                agent: agent.clone(),
                previous,
                state: next,
                reason,
            }));
        Some(next)
    }

    fn publish_agent_event(
        &mut self,
        agent: &AgentRef,
        node: &TerminalNode,
        previous: AgentState,
        next: AgentState,
        delivered: &BTreeSet<WebhookId>,
    ) {
        let Some(event) = agent_event(agent.terminal, node.harness, previous, next) else {
            return;
        };
        let group = self
            .environments
            .data(&agent.environment)
            .and_then(|data| data.group_of(agent.terminal))
            .map(|group| group.id);
        if let (AppEvent::AgentFinished { .. }, Some(group)) = (&event, group) {
            self.git.sweep.note_finished(&agent.environment, group);
        }
        self.events.publish(
            &agent.environment,
            group,
            &event,
            delivered,
            &mut self.outbox,
        );
    }

    pub(in crate::runtime) fn raise_agent_attention(
        &mut self,
        agent: &AgentRef,
        kind: AttentionKind,
    ) {
        let title = self.environments.node_title(agent).unwrap_or_default();
        let raise = AttentionCommand::Raise {
            target: AttentionTarget::new(agent.environment.clone(), agent.terminal),
            kind,
            sight: Sight::Unwatched,
            title,
        };
        self.attention.execute(&raise, &mut self.outbox);
    }

    fn front_ask(&self, agent: &AgentRef) -> Option<AttentionKind> {
        self.bus
            .as_ref()
            .and_then(|bus| bus.front_ask(agent))
            .or_else(|| self.chats.turn(agent).and_then(|turn| turn.waiting))
    }

    fn agent_info(&self, data: &EnvironmentData, node: &TerminalNode) -> AgentInfo {
        let agent = AgentRef {
            environment: data.name.clone(),
            terminal: node.id,
        };
        let alive = self.chats.is_open(&agent) || self.terminals.runs(&agent);
        let program = self
            .agent_states
            .track(&agent)
            .and_then(AgentTrack::leading_record)
            .map_or_default(|record| AgentProgress {
                blocked_kind: record.kind,
                progress: record.progress,
            });
        AgentInfo {
            environment: Some(data.name.as_str().to_owned()),
            terminal: node.id.as_u64(),
            title: node.title.clone(),
            group: data.group_of(node.id).map(|group| group.name.clone()),
            state: if alive {
                TerminalState::Running(node.state)
            } else {
                TerminalState::Exited
            },
            harness: node.harness,
            is_self: false,
            program,
        }
    }

    fn agent_hint(&self, agent: &AgentRef, info: &AgentInfo) -> Option<StateReason> {
        let program = self.agent_states.track(agent).and_then(AgentTrack::reason);
        if info.state != TerminalState::Running(AgentState::WaitingForInput) {
            return program;
        }
        self.front_ask(agent).and_then(waiting_reason).or(program)
    }

    fn sync_agent_directory(&mut self) {
        let present: HashSet<AgentRef> = self
            .environments
            .iter()
            .flat_map(|data| {
                data.nodes.iter().map(|node| AgentRef {
                    environment: data.name.clone(),
                    terminal: node.id,
                })
            })
            .collect();
        self.agent_states.keep_only(&present);
        let Some(bus) = &self.bus else {
            return;
        };
        let mut seen: HashSet<AgentKey> = HashSet::new();
        let mut changed: Vec<(AgentKey, AgentInfo, Option<StateReason>)> = Vec::new();
        for data in self.environments.iter() {
            for node in data.nodes.iter().filter(|node| lists_as_agent(node)) {
                let key = AgentKey::new(data.name.as_str(), node.id.as_u64());
                let info = self.agent_info(data, node);
                seen.insert(key.clone());
                if bus.known_agent(&key) == Some(&info) {
                    continue;
                }
                let agent = AgentRef {
                    environment: data.name.clone(),
                    terminal: node.id,
                };
                let hint = self.agent_hint(&agent, &info);
                changed.push((key, info, hint));
            }
        }
        let gone: Vec<AgentKey> = bus
            .known_keys()
            .into_iter()
            .filter(|key| !seen.contains(key))
            .collect();
        let Some(bus) = &mut self.bus else {
            return;
        };
        for (key, info, hint) in changed {
            bus.observe(&key, Some(info), hint);
        }
        for key in gone {
            let open = self
                .environments
                .iter()
                .any(|data| data.name.as_str() == key.environment);
            let reason = if open {
                StateReason::UserClosed
            } else {
                StateReason::EnvironmentClosed
            };
            bus.observe(&key, None, Some(reason));
        }
    }
}

use krad_chat::{
    antigravity_conversation_in, antigravity_conversations_in, antigravity_turn_state,
};
use krad_domain::{
    AgentPreset, AgentState, NodeEdit, NodeField, NodeKind, ResumeId, TerminalId, TerminalNode,
};
use krad_protocol::{AgentRef, EventKind};
use krad_repo::workplace_home;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use crate::jobs::JobDone;
use crate::runtime::Runtime;

const LOOKUP_GAP: Duration = Duration::from_secs(5);
const TURN_POLL: Duration = Duration::from_secs(2);

#[derive(Debug)]
enum Snapshot {
    Reading,
    Read(Vec<ResumeId>),
}

#[derive(Debug, Default)]
pub(in crate::runtime) struct Antigravity {
    starting: Vec<AgentRef>,
    unresolved: Vec<AgentRef>,
    looking: HashSet<AgentRef>,
    snapshots: HashMap<AgentRef, Snapshot>,
    tried: HashMap<AgentRef, Instant>,
    turns_polled: Option<Instant>,
    reading_turns: HashSet<AgentRef>,
}

fn held_by_another(nodes: &[TerminalNode], id: TerminalId, resume: &ResumeId) -> bool {
    nodes
        .iter()
        .any(|node| node.id != id && node.resume.as_ref() == Some(resume))
}

fn antigravity_home(link: &krad_host::HostLink, root: Option<&Path>) -> Option<PathBuf> {
    workplace_home(link, root)
        .inspect_err(|error| tracing::debug!(%error, "no home folder to look for agy in"))
        .ok()
        .flatten()
}

impl Runtime {
    fn unknown_antigravity_terminal(&self, terminal: &AgentRef) -> bool {
        self.environments
            .data(&terminal.environment)
            .and_then(|data| data.nodes.iter().find(|node| node.id == terminal.terminal))
            .is_some_and(|node| {
                node.harness == Some(AgentPreset::Antigravity)
                    && node.kind == NodeKind::Terminal
                    && node.resume.is_none()
            })
    }

    pub(in crate::runtime) fn note_antigravity_start(&mut self, terminal: AgentRef) {
        self.antigravity.starting.push(terminal);
    }

    fn unresolved_antigravity_turns(&mut self) {
        let mut waiting: Vec<AgentRef> = Vec::new();
        for data in self.environments.iter() {
            for node in &data.nodes {
                let terminal = AgentRef {
                    environment: data.name.clone(),
                    terminal: node.id,
                };
                if node.harness == Some(AgentPreset::Antigravity)
                    && node.kind == NodeKind::Terminal
                    && node.resume.is_none()
                    && self.terminals.runs(&terminal)
                    && self.terminals.state(&terminal) == Some(AgentState::WaitingForInput)
                {
                    waiting.push(terminal);
                }
            }
        }
        for terminal in waiting {
            if self.antigravity.looking.contains(&terminal)
                || self.antigravity.unresolved.contains(&terminal)
            {
                continue;
            }
            self.antigravity.unresolved.push(terminal);
        }
    }

    fn retry_antigravity_lookups(&mut self, now: Instant) {
        let gone: Vec<AgentRef> = self
            .antigravity
            .snapshots
            .keys()
            .filter(|terminal| !self.unknown_antigravity_terminal(terminal))
            .cloned()
            .collect();
        for terminal in gone {
            self.antigravity.snapshots.remove(&terminal);
            self.antigravity.tried.remove(&terminal);
        }
        let due: Vec<AgentRef> = self
            .antigravity
            .snapshots
            .iter()
            .filter(|(_, snapshot)| matches!(snapshot, Snapshot::Read(_)))
            .map(|(terminal, _)| terminal.clone())
            .filter(|terminal| !self.antigravity.looking.contains(terminal))
            .filter(|terminal| {
                self.antigravity
                    .tried
                    .get(terminal)
                    .is_none_or(|tried| now.duration_since(*tried) >= LOOKUP_GAP)
            })
            .collect();
        for terminal in due {
            self.antigravity.tried.insert(terminal.clone(), now);
            self.antigravity.unresolved.push(terminal);
        }
    }

    pub(in crate::runtime) fn tick_antigravity(&mut self, now: Instant) {
        self.unresolved_antigravity_turns();
        self.retry_antigravity_lookups(now);
        for terminal in std::mem::take(&mut self.antigravity.starting) {
            self.snapshot_antigravity_conversations(&terminal);
        }
        for terminal in std::mem::take(&mut self.antigravity.unresolved) {
            self.find_antigravity_conversation(terminal);
        }
        self.poll_antigravity_turns(now);
    }

    fn poll_antigravity_turns(&mut self, now: Instant) {
        let recent = self
            .antigravity
            .turns_polled
            .is_some_and(|polled| now.duration_since(polled) < TURN_POLL);
        if recent {
            return;
        }
        self.antigravity.turns_polled = Some(now);
        let mut watched: Vec<(AgentRef, ResumeId)> = Vec::new();
        for data in self.environments.iter() {
            for node in &data.nodes {
                let terminal = AgentRef {
                    environment: data.name.clone(),
                    terminal: node.id,
                };
                let watched_here = node.harness == Some(AgentPreset::Antigravity)
                    && node.kind == NodeKind::Terminal
                    && self.terminals.runs(&terminal);
                if watched_here && !self.antigravity.reading_turns.contains(&terminal) {
                    if let Some(resume) = node.resume.clone() {
                        watched.push((terminal, resume));
                    }
                }
            }
        }
        for (terminal, resume) in watched {
            self.read_antigravity_turn(&terminal, resume);
        }
    }

    fn read_antigravity_turn(&mut self, terminal: &AgentRef, resume: ResumeId) {
        let Some((root, _)) = self.antigravity_workspace(terminal) else {
            return;
        };
        let Some(link) = self.antigravity_link(terminal) else {
            return;
        };
        self.antigravity.reading_turns.insert(terminal.clone());
        let looked = terminal.clone();
        let spawned = self.jobs.run(move || {
            let state = antigravity_home(&link, root.as_deref()).and_then(|home| {
                antigravity_turn_state(&link, &home, &resume)
                    .inspect_err(|error| tracing::trace!(%error, "agy's transcript is unreadable"))
                    .ok()
                    .flatten()
            });
            JobDone::AntigravityTurn {
                terminal: looked,
                state,
            }
        });
        if let Err(error) = spawned {
            self.antigravity.reading_turns.remove(terminal);
            tracing::warn!(%error, "could not read an agy turn");
        }
    }

    fn antigravity_workspace(&self, terminal: &AgentRef) -> Option<(Option<PathBuf>, PathBuf)> {
        let data = self.environments.data(&terminal.environment)?;
        let root = data
            .group_of(terminal.terminal)
            .map(|group| group.root.clone());
        let workspace = self.terminals.cwd(terminal).or_else(|| root.clone())?;
        Some((root, workspace))
    }

    fn antigravity_link(&self, terminal: &AgentRef) -> Option<krad_host::HostLink> {
        self.environments
            .host_of(&terminal.environment)
            .map(|host| self.hosts.link(&host))
    }

    fn snapshot_antigravity_conversations(&mut self, terminal: &AgentRef) {
        let Some((root, workspace)) = self.antigravity_workspace(terminal) else {
            return;
        };
        let Some(link) = self.antigravity_link(terminal) else {
            return;
        };
        self.antigravity
            .snapshots
            .insert(terminal.clone(), Snapshot::Reading);
        let looked = terminal.clone();
        let spawned = self.jobs.run(move || {
            let present = antigravity_home(&link, root.as_deref()).and_then(|home| {
                antigravity_conversations_in(&link, &home, &workspace)
                    .inspect_err(
                        |error| tracing::debug!(%error, "agy's conversation list is unreadable"),
                    )
                    .ok()
            });
            JobDone::AntigravitySnapshot {
                terminal: looked,
                present,
            }
        });
        if let Err(error) = spawned {
            self.antigravity.snapshots.remove(terminal);
            tracing::warn!(%error, "could not look for agy conversations");
        }
    }

    pub(in crate::runtime) fn antigravity_snapshot(
        &mut self,
        terminal: AgentRef,
        present: Option<Vec<ResumeId>>,
    ) {
        match present {
            Some(present) => {
                self.antigravity
                    .snapshots
                    .insert(terminal, Snapshot::Read(present));
            }
            None => {
                self.antigravity.snapshots.remove(&terminal);
            }
        }
    }

    fn find_antigravity_conversation(&mut self, terminal: AgentRef) {
        let present = match self.antigravity.snapshots.get(&terminal) {
            Some(Snapshot::Reading) => {
                self.antigravity.unresolved.push(terminal);
                return;
            }
            Some(Snapshot::Read(present)) => present.clone(),
            None => return,
        };
        let Some((root, workspace)) = self.antigravity_workspace(&terminal) else {
            return;
        };
        let Some((link, taken)) = self.taken_resumes(&terminal) else {
            return;
        };
        self.antigravity.looking.insert(terminal.clone());
        let looked = terminal.clone();
        let spawned = self.jobs.run(move || {
            let resume = antigravity_home(&link, root.as_deref()).and_then(|home| {
                antigravity_conversation_in(&link, &home, &workspace, &taken, &present)
                    .inspect_err(
                        |error| tracing::debug!(%error, "agy's conversation list is unreadable"),
                    )
                    .ok()
                    .flatten()
            });
            JobDone::AntigravityFound {
                terminal: looked,
                resume,
            }
        });
        if let Err(error) = spawned {
            self.antigravity.looking.remove(&terminal);
            tracing::warn!(%error, "could not look for an agy conversation");
        }
    }

    fn taken_resumes(&self, terminal: &AgentRef) -> Option<(krad_host::HostLink, Vec<ResumeId>)> {
        let data = self.environments.data(&terminal.environment)?;
        let taken = data
            .nodes
            .iter()
            .filter_map(|node| node.resume.clone())
            .collect();
        let link = self.hosts.link(&data.host);
        Some((link, taken))
    }

    pub(in crate::runtime) fn antigravity_found(
        &mut self,
        terminal: &AgentRef,
        resume: Option<ResumeId>,
    ) {
        self.antigravity.looking.remove(terminal);
        let Some(resume) = resume else {
            return;
        };
        self.keep_antigravity_resume(terminal, resume);
    }

    fn keep_antigravity_resume(&mut self, terminal: &AgentRef, resume: ResumeId) {
        let Some(data) = self.environments.data(&terminal.environment) else {
            return;
        };
        if held_by_another(&data.nodes, terminal.terminal, &resume) {
            return;
        }
        let unheld = data
            .nodes
            .iter()
            .any(|node| node.id == terminal.terminal && node.resume.is_none());
        if !unheld {
            return;
        }
        let kept = NodeEdit::Set {
            terminal: terminal.terminal,
            field: NodeField::Resume(Some(resume)),
        };
        self.environments.edit(
            terminal.environment.clone(),
            &kept.into(),
            None,
            &mut self.outbox,
        );
        self.antigravity.snapshots.remove(terminal);
        self.antigravity.tried.remove(terminal);
        tracing::info!(
            terminal = terminal.terminal.as_u64(),
            "agy terminal conversation found"
        );
    }

    pub(in crate::runtime) fn antigravity_turn(
        &mut self,
        terminal: AgentRef,
        state: Option<AgentState>,
    ) {
        self.antigravity.reading_turns.remove(&terminal);
        if let Some(state) = state {
            if self.terminals.runs(&terminal) {
                self.outbox
                    .push(EventKind::AntigravityTurnState { terminal, state });
            }
        }
    }
}

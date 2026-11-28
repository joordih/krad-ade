use gpui_kit::{AppContext as _, Context};
use krad_chat::{
    antigravity_conversation_in, antigravity_conversations_in, antigravity_turn_state,
};
use krad_domain::{
    AgentPreset, AgentState, EnvironmentName, NodeKind, ResumeId, TerminalId, TerminalNode,
};
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::time::{Duration, Instant};

use super::chat::workplace_home;
use super::EnvironmentShell;

type Terminal = (EnvironmentName, TerminalId);

const LOOKUP_GAP: Duration = Duration::from_secs(5);
const TURN_POLL: Duration = Duration::from_secs(2);

enum Snapshot {
    Reading,
    Read(Vec<ResumeId>),
}

#[derive(Default)]
pub(super) struct Antigravity {
    starting: Vec<Terminal>,
    unresolved: Vec<Terminal>,
    looking: HashSet<Terminal>,
    snapshots: HashMap<Terminal, Snapshot>,
    tried: HashMap<Terminal, Instant>,
    turns_polled: Option<Instant>,
    reading_turns: HashSet<Terminal>,
}

fn held_by_another(nodes: &[TerminalNode], id: TerminalId, resume: &ResumeId) -> bool {
    nodes
        .iter()
        .any(|node| node.id != id && node.resume.as_ref() == Some(resume))
}

impl EnvironmentShell {
    fn unknown_antigravity_terminal(&self, env: &EnvironmentName, id: TerminalId) -> bool {
        self.envs
            .get(env)
            .and_then(|live| live.data.nodes.iter().find(|node| node.id == id))
            .is_some_and(|node| {
                node.harness == Some(AgentPreset::Antigravity)
                    && node.kind == NodeKind::Terminal
                    && node.resume.is_none()
            })
    }

    pub(super) fn note_antigravity_start(&mut self, env: &EnvironmentName, id: TerminalId) {
        if self.unknown_antigravity_terminal(env, id) {
            self.antigravity.starting.push((env.clone(), id));
        }
    }

    pub(super) fn note_antigravity_turn(&mut self, env: &EnvironmentName, id: TerminalId) {
        let terminal = (env.clone(), id);
        if self.unknown_antigravity_terminal(env, id)
            && !self.antigravity.looking.contains(&terminal)
        {
            self.antigravity.unresolved.push(terminal);
        }
    }

    pub(super) fn retry_antigravity_lookups(&mut self, now: Instant) {
        let gone: Vec<Terminal> = self
            .antigravity
            .snapshots
            .keys()
            .filter(|(env, id)| !self.unknown_antigravity_terminal(env, *id))
            .cloned()
            .collect();
        for terminal in gone {
            self.antigravity.snapshots.remove(&terminal);
            self.antigravity.tried.remove(&terminal);
        }
        let due: Vec<Terminal> = self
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

    pub(super) fn find_antigravity_conversations(&mut self, cx: &mut Context<Self>) {
        for (env, id) in std::mem::take(&mut self.antigravity.starting) {
            self.snapshot_antigravity_conversations(env, id, cx);
        }
        for (env, id) in std::mem::take(&mut self.antigravity.unresolved) {
            self.find_antigravity_conversation(env, id, cx);
        }
        self.poll_antigravity_turns(cx);
    }

    fn watched_antigravity_terminals(&self) -> Vec<(Terminal, ResumeId)> {
        self.envs
            .iter()
            .flat_map(|(env, live)| {
                live.data.nodes.iter().filter_map(move |node| {
                    let running = live
                        .sessions
                        .get(&node.id)
                        .is_some_and(|session| session.state.is_running());
                    let watched = running
                        && node.harness == Some(AgentPreset::Antigravity)
                        && node.kind == NodeKind::Terminal;
                    let resume = node.resume.clone().filter(|_| watched)?;
                    Some(((env.clone(), node.id), resume))
                })
            })
            .filter(|(terminal, _)| !self.antigravity.reading_turns.contains(terminal))
            .collect()
    }

    fn poll_antigravity_turns(&mut self, cx: &mut Context<Self>) {
        let now = Instant::now();
        let recent = self
            .antigravity
            .turns_polled
            .is_some_and(|polled| now.duration_since(polled) < TURN_POLL);
        if recent {
            return;
        }
        self.antigravity.turns_polled = Some(now);
        for (terminal, resume) in self.watched_antigravity_terminals() {
            self.read_antigravity_turn(terminal, resume, cx);
        }
    }

    fn read_antigravity_turn(
        &mut self,
        terminal: Terminal,
        resume: ResumeId,
        cx: &mut Context<Self>,
    ) {
        let (env, id) = terminal;
        let Some((root, _)) = self.antigravity_workspace(&env, id) else {
            return;
        };
        let link = self.env_link(&env);
        self.antigravity.reading_turns.insert((env.clone(), id));
        let read = cx.background_spawn(async move {
            let home = workplace_home(&link, root.as_deref()).ok().flatten()?;
            antigravity_turn_state(&link, &home, &resume)
                .inspect_err(|error| tracing::trace!(%error, "agy's transcript is unreadable"))
                .ok()
                .flatten()
        });
        cx.spawn(async move |this, cx| {
            let state = read.await;
            this.update(cx, |shell, cx| {
                shell.antigravity.reading_turns.remove(&(env.clone(), id));
                if let Some(state) = state {
                    if shell.apply_antigravity_turn(&env, id, state) {
                        cx.notify();
                    }
                }
            })
            .unwrap_or_default();
        })
        .detach();
    }

    fn apply_antigravity_turn(
        &mut self,
        env: &EnvironmentName,
        id: TerminalId,
        state: AgentState,
    ) -> bool {
        let Some(session) = self
            .envs
            .get_mut(env)
            .and_then(|live| live.sessions.get_mut(&id))
        else {
            return false;
        };
        session.hooked = true;
        self.set_agent_state(env, id, state)
    }

    fn antigravity_workspace(
        &self,
        env: &EnvironmentName,
        id: TerminalId,
    ) -> Option<(Option<PathBuf>, PathBuf)> {
        let live = self.envs.get(env)?;
        let root = live.data.group_of(id).map(|group| group.root.clone());
        let workspace = live
            .sessions
            .get(&id)
            .and_then(|session| session.cwd.clone())
            .map(PathBuf::from)
            .or_else(|| root.clone())?;
        Some((root, workspace))
    }

    fn snapshot_antigravity_conversations(
        &mut self,
        env: EnvironmentName,
        id: TerminalId,
        cx: &mut Context<Self>,
    ) {
        let Some((root, workspace)) = self.antigravity_workspace(&env, id) else {
            return;
        };
        let link = self.env_link(&env);
        let terminal = (env, id);
        self.antigravity
            .snapshots
            .insert(terminal.clone(), Snapshot::Reading);
        let present = cx.background_spawn(async move {
            let home = workplace_home(&link, root.as_deref())
                .inspect_err(|error| tracing::debug!(%error, "no home folder to look for agy in"))
                .ok()
                .flatten()?;
            antigravity_conversations_in(&link, &home, &workspace)
                .inspect_err(
                    |error| tracing::debug!(%error, "agy's conversation list is unreadable"),
                )
                .ok()
        });
        cx.spawn(async move |this, cx| {
            let present = present.await;
            this.update(cx, |shell, _| match present {
                Some(present) => {
                    shell
                        .antigravity
                        .snapshots
                        .insert(terminal, Snapshot::Read(present));
                }
                None => {
                    shell.antigravity.snapshots.remove(&terminal);
                }
            })
            .unwrap_or_default();
        })
        .detach();
    }

    fn find_antigravity_conversation(
        &mut self,
        env: EnvironmentName,
        id: TerminalId,
        cx: &mut Context<Self>,
    ) {
        let terminal = (env, id);
        let present = match self.antigravity.snapshots.get(&terminal) {
            Some(Snapshot::Reading) => {
                self.antigravity.unresolved.push(terminal);
                return;
            }
            Some(Snapshot::Read(present)) => present.clone(),
            None => return,
        };
        let (env, id) = terminal;
        let Some((root, workspace)) = self.antigravity_workspace(&env, id) else {
            return;
        };
        let Some(live) = self.envs.get(&env) else {
            return;
        };
        let taken: Vec<ResumeId> = live
            .data
            .nodes
            .iter()
            .filter_map(|node| node.resume.clone())
            .collect();
        let link = self.env_link(&env);
        self.antigravity.looking.insert((env.clone(), id));
        let found = cx.background_spawn(async move {
            let home = workplace_home(&link, root.as_deref())
                .inspect_err(|error| tracing::debug!(%error, "no home folder to look for agy in"))
                .ok()
                .flatten()?;
            antigravity_conversation_in(&link, &home, &workspace, &taken, &present)
                .inspect_err(
                    |error| tracing::debug!(%error, "agy's conversation list is unreadable"),
                )
                .ok()
                .flatten()
        });
        cx.spawn(async move |this, cx| {
            let found = found.await;
            this.update(cx, |shell, cx| {
                shell.antigravity.looking.remove(&(env.clone(), id));
                if let Some(resume) = found {
                    shell.keep_antigravity_resume(&env, id, resume);
                    cx.notify();
                }
            })
            .unwrap_or_default();
        })
        .detach();
    }

    fn keep_antigravity_resume(&mut self, env: &EnvironmentName, id: TerminalId, resume: ResumeId) {
        let Some(live) = self.envs.get_mut(env) else {
            return;
        };
        if held_by_another(&live.data.nodes, id, &resume) {
            return;
        }
        let Some(node) = live
            .data
            .nodes
            .iter_mut()
            .find(|node| node.id == id)
            .filter(|node| node.resume.is_none())
        else {
            return;
        };
        node.resume = Some(resume);
        self.antigravity.snapshots.remove(&(env.clone(), id));
        self.antigravity.tried.remove(&(env.clone(), id));
        tracing::info!(terminal = id.as_u64(), "agy terminal conversation found");
        self.store();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn node(id: u64, resume: Option<&str>) -> TerminalNode {
        TerminalNode {
            id: TerminalId(id),
            title: format!("Antigravity · {id}"),
            state: AgentState::Idle,
            harness: Some(AgentPreset::Antigravity),
            resume: resume.and_then(|id| ResumeId::try_from(id.to_owned()).ok()),
            group: None,
            text_scale: krad_domain::TextScale::default(),
            kind: NodeKind::Terminal,
            file: None,
            extension: None,
            bookmarks: krad_domain::ChatBookmarks::default(),
            usage: krad_domain::ChatUsage::default(),
            checkpoints: krad_domain::ChatCheckpoints::default(),
            choice: krad_domain::ChatChoice::default(),
        }
    }

    #[test]
    fn a_conversation_another_terminal_already_holds_is_not_taken_again() {
        let held = "8087aee9-72cd-4c6b-92e3-f484610dc053";
        let conversation = ResumeId::try_from(held.to_owned())
            .unwrap_or_else(|_| unreachable!("{held} is a resume id"));
        let nodes = [node(1, Some(held)), node(2, None)];
        assert!(held_by_another(&nodes, TerminalId(2), &conversation));
        assert!(!held_by_another(&nodes, TerminalId(1), &conversation));
        assert!(!held_by_another(
            &[node(2, None)],
            TerminalId(2),
            &conversation
        ));
    }
}

use super::super::Update;
use crate::runtime::profile::Group;
use krad_client::InProcess;
use krad_domain::{
    EnvironmentChange, EnvironmentData, EnvironmentName, GroupId, NodeKind, Session, SessionId,
    TerminalId, TerminalNode,
};
use krad_protocol::{AgentRef, EventKind, Feed, Scope};
use std::collections::{HashMap, HashSet};

#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Shown {
    title: String,
    tabs: Vec<(TerminalId, String)>,
}

#[derive(Default)]
struct Known {
    groups: HashSet<GroupId>,
    nodes: HashSet<TerminalId>,
    open: HashSet<SessionId>,
    sessions: HashMap<SessionId, Shown>,
}

#[derive(Debug)]
pub(crate) struct Changed {
    pub(crate) data: Box<EnvironmentData>,
    pub(crate) projects: Vec<Group>,
    pub(crate) sessions: Vec<Group>,
    pub(crate) closed: Vec<SessionId>,
    pub(crate) closed_tabs: HashSet<TerminalId>,
}

pub(in crate::runtime::bridge) struct Watch {
    known: HashMap<EnvironmentName, Known>,
    is_stale: bool,
}

fn node(env: &EnvironmentData, id: TerminalId) -> Option<&TerminalNode> {
    env.nodes.iter().find(|node| node.id == id)
}

fn project(env: &EnvironmentData, id: Option<GroupId>) -> Group {
    id.and_then(|id| env.group(id))
        .map_or_else(Group::default, |group| Group {
            id: Some(group.id),
            root: group.root.clone(),
            name: group.name.clone(),
            worktree: group.worktree.clone(),
            ..Group::default()
        })
}

fn is_same_tab(old: &TerminalNode, new: &TerminalNode) -> bool {
    old.title == new.title
        && old.kind == new.kind
        && old.harness == new.harness
        && old.group == new.group
        && old.resume == new.resume
        && old.cloud.is_some() == new.cloud.is_some()
}

fn is_same_session(old: &Session, new: &Session) -> bool {
    old.name == new.name
        && old.group == new.group
        && old.cloud.is_some() == new.cloud.is_some()
        && old.tiles().eq(new.tiles())
}

fn changes_tabs(env: &EnvironmentData, change: &EnvironmentChange) -> bool {
    match change {
        EnvironmentChange::Node { node: new, .. } => {
            node(env, new.id).is_none_or(|old| !is_same_tab(old, new))
        }
        EnvironmentChange::Session { session, .. } => env
            .session(session.id)
            .is_none_or(|old| !is_same_session(old, session)),
        EnvironmentChange::Group { group, .. } => env.group(group.id).is_none(),
        EnvironmentChange::NodeRemoved { .. }
        | EnvironmentChange::SessionRemoved { .. }
        | EnvironmentChange::GroupRemoved { .. } => true,
        _ => false,
    }
}

impl Known {
    fn of(env: &EnvironmentData) -> Self {
        Self::shown(env, |_| true)
    }

    fn shown(env: &EnvironmentData, is_ready: impl Fn(&TerminalNode) -> bool) -> Self {
        let sessions = env.sessions.iter().filter_map(|session| {
            let tabs: Vec<_> = session
                .tiles()
                .filter_map(|id| node(env, id))
                .filter(|node| is_ready(node))
                .map(|node| (node.id, node.title.clone()))
                .collect();
            let title = session.name.clone();
            (!tabs.is_empty()).then_some((session.id, Shown { title, tabs }))
        });
        Self {
            groups: env.groups.iter().map(|group| group.id).collect(),
            nodes: env.nodes.iter().map(|node| node.id).collect(),
            open: env.sessions.iter().map(|session| session.id).collect(),
            sessions: sessions.collect(),
        }
    }

    fn holds(&self, id: TerminalId) -> bool {
        self.sessions
            .values()
            .any(|shown| shown.tabs.iter().any(|(tab, _)| *tab == id))
    }

    fn next(&self, env: &EnvironmentData, chats: &HashSet<AgentRef>) -> Self {
        Self::shown(env, |node| {
            node.kind != NodeKind::Chat
                || self.holds(node.id)
                || chats.contains(&AgentRef {
                    environment: env.name.clone(),
                    terminal: node.id,
                })
        })
    }

    fn changed(&self, next: &Self, env: &EnvironmentData) -> Option<Changed> {
        let projects: Vec<_> = env
            .groups
            .iter()
            .filter(|group| !self.groups.contains(&group.id))
            .map(|group| project(env, Some(group.id)))
            .collect();
        let sessions: Vec<_> = env
            .sessions
            .iter()
            .filter_map(|session| {
                let shown = next.sessions.get(&session.id)?;
                (self.sessions.get(&session.id) != Some(shown)).then(|| {
                    let mut group = project(env, session.group);
                    group.read_session(env, session);
                    for read in &mut group.sessions {
                        read.panes
                            .retain(|pane| shown.tabs.iter().any(|(id, _)| *id == pane.id));
                    }
                    group
                })
            })
            .collect();
        let closed: Vec<_> = self.open.difference(&next.open).copied().collect();
        let closed_tabs: HashSet<_> = self.nodes.difference(&next.nodes).copied().collect();
        let is_quiet = projects.is_empty()
            && sessions.is_empty()
            && closed.is_empty()
            && closed_tabs.is_empty();
        (!is_quiet).then(|| Changed {
            data: Box::new(env.clone()),
            projects,
            sessions,
            closed,
            closed_tabs,
        })
    }
}

impl Watch {
    pub(in crate::runtime::bridge) fn initial(environments: &[EnvironmentData]) -> Self {
        Self {
            known: environments
                .iter()
                .map(|env| (env.name.clone(), Known::of(env)))
                .collect(),
            is_stale: false,
        }
    }

    pub(in crate::runtime::bridge) fn observe(&mut self, feed: &Feed, cache: &[EnvironmentData]) {
        self.is_stale |= match feed {
            Feed::Snapshot(_) => true,
            Feed::Event(event) => match &event.kind {
                EventKind::ChatOpened { chat, .. } => self
                    .known
                    .get(&chat.environment)
                    .is_none_or(|known| !known.holds(chat.terminal)),
                EventKind::EnvironmentOpened { .. } | EventKind::EnvironmentClosed { .. } => true,
                EventKind::EnvironmentChanged {
                    environment,
                    changes,
                    ..
                } => cache
                    .iter()
                    .find(|env| env.name == *environment)
                    .is_none_or(|env| changes.iter().any(|change| changes_tabs(env, change))),
                _ => false,
            },
        };
    }

    pub(in crate::runtime::bridge) fn expect(
        &mut self,
        chat: &AgentRef,
        cache: &[EnvironmentData],
    ) {
        self.is_stale |= !cache
            .iter()
            .any(|env| env.name == chat.environment && node(env, chat.terminal).is_some());
    }

    pub(in crate::runtime::bridge) fn poll(
        &mut self,
        client: &InProcess,
        cache: &mut Vec<EnvironmentData>,
        emit: &impl Fn(Update),
    ) {
        if !self.is_stale {
            return;
        }
        let read = client
            .handle()
            .snapshot(Scope::Runtime)
            .wait_timeout(super::WAIT);
        let snapshot = match read {
            Ok(snapshot) => snapshot,
            Err(error) => {
                tracing::warn!(%error, "the sessions could not be read again");
                return;
            }
        };
        self.is_stale = false;
        let chats = snapshot
            .chats
            .into_iter()
            .map(|summary| summary.tail.chat)
            .collect();
        *cache = snapshot.environments;
        self.known
            .retain(|name, _| cache.iter().any(|env| &env.name == name));
        for env in cache.iter() {
            let Some(known) = self.known.get_mut(&env.name) else {
                self.known.insert(env.name.clone(), Known::of(env));
                continue;
            };
            let next = known.next(env, &chats);
            let changed = known.changed(&next, env);
            *known = next;
            if let Some(changed) = changed {
                emit(Update::Sessions(changed));
            }
        }
    }
}

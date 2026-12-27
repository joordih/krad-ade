use super::{Load, Model};
use crate::runtime::{
    bridge::SessionsChanged,
    profile::{Environment, Group, Session},
};
use krad_domain::{EnvironmentData, EnvironmentName, TerminalId};
use krad_protocol::AgentRef;
use std::{collections::HashSet, sync::Arc};

fn place(env: &Environment, group: &Group) -> Option<usize> {
    env.groups
        .iter()
        .position(|kept| kept.id == group.id && kept.root == group.root)
        .or_else(|| {
            env.groups
                .iter()
                .position(|kept| group.id.is_some() && kept.root == group.root)
        })
}

fn find(env: &Environment, session: &Session) -> Option<(usize, usize)> {
    env.groups.iter().enumerate().find_map(|(at, group)| {
        let index = group.sessions.iter().position(|old| old.id == session.id)?;
        Some((at, index))
    })
}

fn refresh(
    old: &mut Session,
    mut new: Session,
    data: &EnvironmentData,
    closed: &HashSet<TerminalId>,
) {
    if new.title.trim().is_empty() {
        new.title.clone_from(&old.title);
    }
    let tabs =
        |session: &Session| -> HashSet<_> { session.panes.iter().map(|pane| pane.id).collect() };
    let before = tabs(old);
    for (at, pane) in old.panes.drain(..).enumerate() {
        let is_here = data
            .session_of(pane.id)
            .is_none_or(|home| Some(home) == new.id);
        if is_here && !closed.contains(&pane.id) && new.panes.iter().all(|kept| kept.id != pane.id)
        {
            new.panes.insert(at.min(new.panes.len()), pane);
        }
    }
    if old.layout.is_some() && before == tabs(&new) {
        new.layout = old.layout.take();
    }
    let is_kept = |id: &TerminalId| new.panes.iter().any(|pane| pane.id == *id);
    let last_chat = old.last_chat.filter(is_kept);
    let focused = old.focused.filter(is_kept);
    new.last_chat = last_chat.or(new.last_chat);
    new.focused = focused.or(new.focused);
    *old = new;
}

fn chats(environment: &EnvironmentName, closed: Vec<TerminalId>) -> Vec<AgentRef> {
    closed
        .into_iter()
        .map(|terminal| AgentRef {
            environment: environment.clone(),
            terminal,
        })
        .collect()
}

fn keep_selected(
    detail: &mut crate::features::session::Model,
    session: &Session,
    selected: Option<(usize, TerminalId)>,
) {
    let is_same =
        |(at, id): (usize, TerminalId)| session.panes.get(at).is_some_and(|pane| pane.id == id);
    if selected.is_some_and(is_same) {
        return;
    }
    let shown = |pane: &crate::runtime::profile::Pane| !detail.hidden.contains(&pane.id);
    let next = session
        .panes
        .iter()
        .position(|pane| selected.is_some_and(|(_, id)| pane.id == id))
        .or_else(|| session.panes.iter().position(shown))
        .or_else(|| (!session.panes.is_empty()).then_some(0));
    if let Some(next) = next {
        detail.hidden.remove(&session.panes[next].id);
        detail.select_pane(next);
    }
}

impl Model {
    pub(super) fn poll_sessions(&mut self) -> bool {
        if !matches!(self.profile, Load::Ready(_)) || self.pane_edits.pending() {
            return false;
        }
        let changes = std::mem::take(&mut self.bridge.sessions);
        let is_changed = !changes.is_empty();
        for change in changes {
            self.take_sessions(change);
        }
        is_changed
    }

    fn take_sessions(&mut self, change: SessionsChanged) {
        let SessionsChanged {
            mut data,
            projects,
            sessions,
            closed,
            closed_tabs,
        } = change;
        let environment = data.name.clone();
        let (kept, gone): (Vec<_>, Vec<_>) = closed_tabs
            .iter()
            .partition(|&&chat| data.archive.holds(chat));
        self.bridge
            .set_chats_aside(chats(&environment, kept), &mut self.chat);
        self.bridge
            .forget_chats(chats(&environment, gone), &mut self.chat);
        for session in closed {
            self.settle_closed(&data, session, &closed_tabs);
        }
        let Load::Ready(profile) = &mut self.profile else {
            return;
        };
        let Some(at) = profile
            .environments
            .iter()
            .position(|env| env.id == environment.as_str())
        else {
            return;
        };
        let is_active = profile.active == at;
        let env = &mut profile.environments[at];
        if *env.archive != data.archive {
            env.archive = Arc::new(std::mem::take(&mut data.archive));
        }
        for project in projects {
            if place(env, &project).is_none() {
                env.groups.push(project);
            }
        }
        self.drop_tabs(at, is_active, &closed_tabs);
        for group in sessions {
            self.take_session(at, is_active, group, &data, &closed_tabs);
        }
    }

    fn drop_tabs(&mut self, at: usize, is_active: bool, closed: &HashSet<TerminalId>) {
        let shown = self.session.filter(|_| is_active);
        let Load::Ready(profile) = &mut self.profile else {
            return;
        };
        for (group, project) in profile.environments[at].groups.iter_mut().enumerate() {
            for (index, session) in project.sessions.iter_mut().enumerate() {
                if session.panes.iter().all(|pane| !closed.contains(&pane.id)) {
                    continue;
                }
                let selected = self
                    .detail
                    .active(session)
                    .and_then(|at| Some((at, session.panes.get(at)?.id)));
                session.panes.retain(|pane| !closed.contains(&pane.id));
                let ids: Vec<_> = session.panes.iter().map(|pane| pane.id).collect();
                if let Some(layout) = &mut session.layout {
                    layout.sync(&ids, &[], None);
                }
                if group == self.group && shown == Some(index) {
                    keep_selected(&mut self.detail, session, selected);
                }
            }
        }
        self.detail.hidden.retain(|id| !closed.contains(id));
    }

    fn take_session(
        &mut self,
        at: usize,
        is_active: bool,
        mut read: Group,
        data: &EnvironmentData,
        closed: &HashSet<TerminalId>,
    ) {
        let shown = self.session.filter(|_| is_active);
        let Load::Ready(profile) = &mut self.profile else {
            return;
        };
        let env = &mut profile.environments[at];
        let Some(mut session) = read.sessions.pop() else {
            return;
        };
        if let Some((group, index)) = find(env, &session) {
            let is_shown = group == self.group && shown == Some(index);
            let old = &mut env.groups[group].sessions[index];
            let selected = self
                .detail
                .active(old)
                .and_then(|at| Some((at, old.panes.get(at)?.id)));
            refresh(old, session, data, closed);
            if is_shown {
                keep_selected(&mut self.detail, old, selected);
            }
            return;
        }
        if session.title.trim().is_empty() {
            if let Some(pane) = session.panes.first() {
                session.title.clone_from(&pane.title);
            }
        }
        let group = place(env, &read).unwrap_or_else(|| {
            if read.id.is_none() {
                "Ungrouped".clone_into(&mut read.name);
            }
            env.groups.push(Group {
                sessions: Vec::new(),
                reviews: Vec::new(),
                ..read
            });
            env.groups.len() - 1
        });
        env.groups[group].sessions.push(session);
        let index = env.groups[group].sessions.len() - 1;
        self.creation.remember_template(env, group, index);
    }
}

#[cfg(test)]
#[path = "../../tests/flows/shell_live_sessions.rs"]
mod tests;

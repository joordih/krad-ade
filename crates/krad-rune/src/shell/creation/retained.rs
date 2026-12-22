use super::{start_chat, Load, Profile, SessionId, State};
use crate::shell::rename;

impl State {
    pub(in crate::shell) fn has_workspace_draft(
        &self,
        id: &str,
        current: &start_chat::Model,
    ) -> bool {
        let tab = self.tab.as_ref();
        (self.owner.as_ref().is_some_and(|(env, _)| env == id)
            && tab.map_or(current, |t| &t.home).has_input())
            || (tab.is_some_and(|t| t.project.0 == id) && current.has_input())
            || self
                .drafts
                .iter()
                .any(|((env, _), d)| env == id && d.has_input())
            || self
                .tab_drafts
                .iter()
                .chain(&self.side_drafts)
                .any(|((env, _), d)| env == id && d.model.has_input())
    }

    pub(in crate::shell) fn forget_workspace(&mut self, id: &str, current: &mut start_chat::Model) {
        self.temporary.retain(|((env, _), _)| env != id);
        self.side_drafts.retain(|(env, _), _| env != id);
        self.tab_drafts.retain(|(env, _), _| env != id);
        self.drafts.retain(|(env, _), _| env != id);
        if let Some(tab) = self.tab.take_if(|t| t.project.0 == id) {
            *current = tab.home;
        }
        if self.owner.take_if(|(env, _)| env == id).is_some() {
            if let Some(tab) = self.tab.as_mut() {
                tab.home = start_chat::Model::default();
            } else {
                *current = start_chat::Model::default();
            }
            self.request = Load::Idle;
        }
    }

    pub(in crate::shell) fn has_project_draft(
        &self,
        project: &crate::runtime::bridge::remove_project::Project,
        current: &start_chat::Model,
    ) -> bool {
        let target = (project.workspace.clone(), project.root.clone());
        let tab = self.tab.as_ref();
        (self.owner.as_ref() == Some(&target) && tab.map_or(current, |t| &t.home).has_input())
            || self
                .drafts
                .get(&target)
                .is_some_and(start_chat::Model::has_input)
            || (tab.is_some_and(|t| t.project == target) && current.has_input())
            || self
                .tab_drafts
                .iter()
                .chain(&self.side_drafts)
                .any(|((env, id), draft)| {
                    *env == project.workspace && project.has_session(*id) && draft.model.has_input()
                })
    }

    pub(in crate::shell) fn forget_project(&mut self, workspace: &str, path: &std::path::Path) {
        self.temporary
            .retain(|((name, root), _)| name != workspace || root != path);
    }

    pub(in crate::shell) fn has_session_draft(
        &self,
        env: &str,
        session: SessionId,
        current: &start_chat::Model,
    ) -> bool {
        let place = (env.to_owned(), session);
        let unsent = |draft: &start_chat::Model| draft.has_input() || draft.voice.busy();
        self.tab
            .as_ref()
            .is_some_and(|tab| tab.place() == place && unsent(current))
            || [&self.tab_drafts, &self.side_drafts]
                .iter()
                .any(|drafts| drafts.get(&place).is_some_and(|draft| unsent(&draft.model)))
    }

    pub(in crate::shell) fn forget_session(
        &mut self,
        env: &str,
        session: SessionId,
        current: &mut start_chat::Model,
    ) {
        let place = (env.to_owned(), session);
        if let Some(tab) = self.tab.take_if(|tab| tab.place() == place) {
            *current = tab.home;
        }
        self.tab_drafts.remove(&place);
        self.side_drafts.remove(&place);
        self.temporary
            .retain(|((name, _), saved)| name != env || saved.id != Some(session));
    }

    pub(in crate::shell) fn forget_shell(
        &mut self,
        env: &str,
        session: SessionId,
        terminal: krad_domain::TerminalId,
    ) {
        for ((name, _), saved) in &mut self.temporary {
            if name == env && saved.id == Some(session) {
                saved.panes.retain(|pane| pane.id != terminal);
                rename::refresh_detail(saved);
            }
        }
    }

    pub(in crate::shell) fn rename(
        &mut self,
        name: &str,
        id: SessionId,
        pane: Option<krad_domain::TerminalId>,
        title: &str,
    ) {
        for ((environment, _), session) in &mut self.temporary {
            if environment == name && session.id == Some(id) {
                rename::update_title(session, pane, title);
            }
        }
    }
    pub(in crate::shell) fn resize_text(
        &mut self,
        environment: &str,
        id: krad_domain::TerminalId,
        scale: krad_domain::TextScale,
    ) {
        if let Some(pane) = self
            .temporary
            .iter_mut()
            .filter(|((name, _), _)| name == environment)
            .flat_map(|(_, session)| &mut session.panes)
            .find(|p| p.id == id)
        {
            pane.text_scale = scale;
        }
    }

    pub(in crate::shell) fn remember_layout(
        &mut self,
        env: &str,
        id: SessionId,
        layout: &krad_domain::SessionPanes,
    ) {
        for ((name, _), session) in &mut self.temporary {
            if name == env && session.id == Some(id) {
                session.layout = Some(Box::new(layout.clone()));
            }
        }
    }

    pub(in crate::shell) fn remember_template(
        &mut self,
        env: &crate::runtime::profile::Environment,
        group: usize,
        index: usize,
    ) {
        let project = (env.id.clone(), env.groups[group].root.clone());
        self.temporary
            .push((project, env.groups[group].sessions[index].clone()));
    }

    pub(in crate::shell) fn restore(&self, profile: &mut Profile) {
        for ((name, root), session) in &self.temporary {
            if let Some(group) = profile
                .environments
                .iter_mut()
                .find(|env| env.local && env.id == *name)
                .and_then(|env| env.groups.iter_mut().find(|group| group.root == *root))
            {
                if let Some(saved) = group
                    .sessions
                    .iter_mut()
                    .find(|saved| session.id.is_some() && saved.id == session.id)
                {
                    for (at, pane) in session.panes.iter().enumerate() {
                        if saved.panes.iter().all(|kept| kept.id != pane.id) {
                            saved.panes.insert(at.min(saved.panes.len()), pane.clone());
                        }
                    }
                } else if !group
                    .sessions
                    .iter()
                    .flat_map(|saved| &saved.panes)
                    .any(|p| session.panes.iter().any(|new| new.id == p.id))
                {
                    group.sessions.push(session.clone());
                }
            }
        }
    }
}

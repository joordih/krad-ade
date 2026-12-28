mod draft;
mod editor;
mod handoff;
mod retained;
mod terminal;
use super::{Load, Model, Page, Profile};
use crate::{
    features::chat::start as start_chat,
    runtime::bridge::Created,
    runtime::profile::{Pane, Session},
};
use krad_domain::SessionId;
use rune::Tx;
use std::{collections::HashMap, path::PathBuf};

type Project = (String, PathBuf);
type Place = (String, SessionId);

struct SavedDraft {
    model: start_chat::Model,
    visible: bool,
}

struct Tab {
    project: Project,
    session: SessionId,
    home: start_chat::Model,
    inline: bool,
    side: bool,
}

impl Tab {
    fn place(&self) -> Place {
        (self.project.0.clone(), self.session)
    }
}

#[derive(Default)]
pub(super) struct State {
    switch: Option<Box<handoff::Switch>>,
    editor_request: Load<Created>,
    editor_source: Option<(SessionId, Option<krad_protocol::AgentRef>)>,
    request: Load<Created>,
    pub(super) fork: Load<Created>,
    pub(super) fork_source: Option<krad_protocol::AgentRef>,
    first: Option<(String, Vec<crate::features::chat::Offer>)>,
    terminal: terminal::Terminal,
    viewed_terminal: Option<(Project, Option<SessionId>)>,
    viewed_panel: Option<(Project, SessionId)>,
    owner: Option<Project>,
    drafts: HashMap<Project, start_chat::Model>,
    tab: Option<Tab>,
    tab_drafts: HashMap<Place, SavedDraft>,
    side_drafts: HashMap<Place, SavedDraft>,
    temporary: Vec<(Project, Session)>,
}

impl State {
    pub(in crate::shell) fn keep_temporary(
        &mut self,
        project: (String, PathBuf),
        session: Session,
    ) {
        self.temporary.push((project, session));
    }
    pub(super) fn switching(&self) -> bool {
        self.switch.is_some()
    }

    pub(super) fn inline(&self) -> bool {
        self.tab.as_ref().is_some_and(|tab| tab.inline)
    }

    pub(super) fn pending(&self) -> bool {
        matches!(self.editor_request, Load::Pending(_))
            || matches!(self.request, Load::Pending(_))
            || matches!(self.fork, Load::Pending(_))
            || matches!(self.terminal.request, Load::Pending(_))
    }
    pub(super) fn problem(&self) -> Option<&str> {
        if let Load::Failed(message) = &self.request {
            Some(message)
        } else {
            None
        }
    }
}
impl Model {
    pub(super) fn sync_new_chat(&mut self) -> bool {
        if (self.page != Page::NewChat && self.creation.switch.is_none())
            || !self.can_create_chat()
            || self.creation.pending()
        {
            return false;
        }
        let Some(env) = self.environment().map(|e| e.id.clone()) else {
            return false;
        };
        let changed = self
            .bridge
            .sync_workspace_defaults(&env, &mut self.start_chat);
        self.bridge
            .request_workspace_models(env, self.start_chat.harness);
        changed
    }

    pub(super) fn can_create(&self) -> bool {
        self.bridge.connected()
            && self.environment().is_some_and(|env| env.local)
            && self.group().is_some_and(|group| group.root.is_absolute())
    }
    pub(super) fn can_create_chat(&self) -> bool {
        self.can_create()
            || (self.environment().is_some_and(|env| self.ssh_ready(env))
                && self
                    .group()
                    .is_some_and(|group| krad_domain::is_rooted(&group.root)))
    }
    fn target(&self) -> Option<Project> {
        Some((self.environment()?.id.clone(), self.group()?.root.clone()))
    }
    pub(crate) fn new_chat(&mut self, tx: &mut Tx) {
        self.cancel_switch();
        if self.creation.pending() {
            return;
        }
        let Some(target) = self.target() else { return };
        self.leave_tab();
        if self.creation.owner.as_ref() != Some(&target) {
            if let Some(old) = self.creation.owner.replace(target.clone()) {
                self.creation
                    .drafts
                    .insert(old, std::mem::take(&mut self.start_chat));
            }
            self.start_chat = self.creation.drafts.remove(&target).unwrap_or_default();
            self.creation.request = Load::Idle;
        }
        self.navigate(Page::NewChat);
        tx.focus("new-chat-draft", false);
    }
    pub(crate) fn compose_tab(&mut self, tx: &mut Tx) {
        self.begin_tab(tx, false, None);
    }

    pub(crate) fn new_chat_tab(&mut self, tx: &mut Tx) {
        self.begin_tab(tx, true, None);
    }
    pub(crate) fn ask_in_side_chat(&mut self, text: &str, tx: &mut Tx) {
        self.begin_tab(tx, true, Some(text));
    }
    fn begin_tab(&mut self, tx: &mut Tx, inline: bool, quote: Option<&str>) {
        self.cancel_switch();
        if self.creation.pending() || !self.can_create_chat() || self.bridge.read_only() {
            return;
        }
        let Some(project) = self.target() else { return };
        let Some(session) = self
            .selected()
            .and_then(|index| self.group()?.sessions.get(index))
            .filter(|session| {
                session.placement.is_none() && session.panes.iter().all(|pane| !pane.cloud)
            })
            .and_then(|session| session.id)
        else {
            return;
        };
        let place = (project.0.clone(), session);
        self.leave_tab();
        let home = std::mem::take(&mut self.start_chat);
        let side = quote.is_some();
        let saved = if side {
            self.creation.side_drafts.remove(&place)
        } else {
            self.creation.tab_drafts.remove(&place)
        };
        self.start_chat = saved.map_or_else(
            || {
                let mut draft = start_chat::Model::default();
                if let Some((agent, model)) = self
                    .chat_key()
                    .and_then(|key| self.bridge.current_model(&key))
                {
                    draft.follow_chat(agent, model);
                }
                draft
            },
            |saved| saved.model,
        );
        self.creation.request = Load::Idle;
        if let Some(text) = quote {
            crate::features::chat::append_quote(&mut self.start_chat.draft, text);
        }
        self.creation.tab = Some(Tab {
            project,
            session,
            home,
            inline,
            side,
        });
        self.navigate(Page::NewChat);
        tx.focus("new-chat-draft", false);
    }
    fn find_tab(&mut self, project: &Project, session: SessionId) -> Option<(usize, usize)> {
        let Load::Ready(profile) = &self.profile else {
            return None;
        };
        let workspace = profile
            .environments
            .iter()
            .position(|env| env.id == project.0)?;
        let env = &profile.environments[workspace];
        let group = env.groups.iter().position(|g| g.root == project.1)?;
        let index = env.groups[group]
            .sessions
            .iter()
            .position(|saved| saved.id == Some(session))?;
        if workspace != profile.active {
            self.select_environment(workspace);
        }
        Some((group, index))
    }
    pub(crate) fn create_chat(&mut self) {
        if self.creation.switch.is_some() {
            self.submit_switch();
            return;
        }
        if self.page != Page::NewChat
            || !self.can_create_chat()
            || self.creation.pending()
            || !self.start_chat.can_start(false)
        {
            return;
        }
        let Some((name, root)) = self.target() else {
            return;
        };

        let harness = self.start_chat.harness;
        let (offers, _) = self.bridge.workspace_models(&name, harness);
        let choice = self.start_chat.chat_choice(offers);
        let project = (name.clone(), root.clone());
        let target = self
            .creation
            .tab
            .as_ref()
            .map_or(self.creation.owner.as_ref(), |tab| Some(&tab.project));
        if target != Some(&project) || self.bridge.read_only() {
            return;
        }
        let text = self
            .start_chat
            .skill_message(&self.skill_settings(), self.start_chat.outgoing_text());
        let offers = self.start_chat.take_images();
        let text = if offers.is_empty() {
            Some(text)
        } else {
            self.creation.first = Some((text, offers));
            None
        };
        if let Some(tab) = &self.creation.tab {
            self.creation.request =
                self.bridge
                    .add_chat(name, root, tab.session, harness, choice, text);
        } else {
            self.creation.request = self.bridge.create(name, root, harness, choice, text);
        }
        self.restore_failed_images();
    }
    fn restore_failed_images(&mut self) {
        if matches!(self.creation.request, Load::Failed(_)) {
            if let Some((_, offers)) = self.creation.first.take() {
                self.start_chat.restore_images(offers);
            }
        }
    }
    pub(super) fn poll_creation(&mut self, tx: &mut Tx) -> bool {
        if self.creation.editor_request.poll(tx) {
            self.finish_editor_chat(tx);
            return true;
        }
        if !self.creation.request.poll(tx) {
            return false;
        }
        if !matches!(self.creation.request, Load::Ready(_)) {
            self.restore_failed_images();
            return true;
        }
        let Load::Ready(mut created) = std::mem::take(&mut self.creation.request) else {
            return true;
        };
        let identity = krad_protocol::AgentRef {
            environment: created.data.name.clone(),
            terminal: created.id,
        };
        if let Some((text, offers)) = self.creation.first.take() {
            self.bridge
                .send_first(&mut self.chat, &identity, text, offers);
        } else if let Some((text, message)) = created.rejected.take() {
            self.bridge.recover(identity, text, message);
        }
        if let Some(session) = created.session {
            self.place_tab(&created, session, tx);
            return true;
        }
        self.start_chat = start_chat::Model::default();
        let Load::Ready(profile) = &mut self.profile else {
            return true;
        };
        let Some(env) = profile
            .environments
            .iter_mut()
            .find(|env| env.id == created.data.name.as_str())
        else {
            return true;
        };
        let Some((group, index)) = env.insert_chat(&created.data, created.id) else {
            self.creation.request =
                Load::Failed("Chat created but not available in this project.".into());
            return true;
        };
        let project = (env.id.clone(), env.groups[group].root.clone());
        self.creation
            .temporary
            .push((project.clone(), env.groups[group].sessions[index].clone()));
        if self.page == Page::NewChat && self.target() == Some(project) {
            self.navigate(Page::Session);
            self.open_session(index);
        }
        true
    }
}

impl Model {
    fn place_tab(&mut self, created: &Created, session: SessionId, tx: &mut Tx) {
        let name = created.data.name.as_str();
        if let Some(tab) = self
            .creation
            .tab
            .take_if(|tab| tab.project.0 == name && tab.session == session)
        {
            self.start_chat = tab.home;
        }
        let Some((project, pane)) = self.insert_tab(created, session) else {
            self.creation.request =
                Load::Failed("Chat created but not available in this session.".into());
            return;
        };
        if self.page != Page::NewChat || self.target().as_ref() != Some(&project) {
            return;
        }
        self.navigate(Page::Session);
        if let Some((group, index)) = self.find_tab(&project, session) {
            self.open_in_group(group, index);
            self.detail.select_pane(pane);
            tx.focus("chat-draft", false);
        }
    }
    pub(super) fn insert_tab(
        &mut self,
        created: &Created,
        session: SessionId,
    ) -> Option<(Project, usize)> {
        let data = &created.data;
        let Load::Ready(profile) = &mut self.profile else {
            return None;
        };
        let env = profile
            .environments
            .iter_mut()
            .find(|env| env.matches_workspace(data))?;
        let read = data.session(session)?;
        let root = data.group(read.group?)?.root.clone();
        let node = data.nodes.iter().find(|node| node.id == created.id)?;
        let position = crate::runtime::profile::tab_order(read)
            .into_iter()
            .position(|id| id == created.id)?;
        let mut groups = env.groups.iter_mut().filter(|group| group.root == root);
        let group = groups.next().filter(|_| groups.next().is_none())?;
        let saved = group
            .sessions
            .iter_mut()
            .find(|saved| saved.id == Some(session))?;
        let at = if let Some(at) = saved.panes.iter().position(|kept| kept.id == node.id) {
            at
        } else {
            let at = position.min(saved.panes.len());
            saved
                .panes
                .insert(at, Pane::from_node(data, read, node, &root));
            at
        };
        if read.panes.panes.len() > 1 {
            saved.layout = Some(Box::new(read.panes.clone()));
        }
        if node.kind == krad_domain::NodeKind::Chat {
            saved.last_chat = Some(created.id);
            saved.focused = Some(created.id);
        }
        let project = (env.id.clone(), root);
        let copy = saved.clone();
        match self
            .creation
            .temporary
            .iter_mut()
            .find(|(kept, temp)| *kept == project && temp.id == Some(session))
        {
            Some((_, temp)) => *temp = copy,
            None => self.creation.temporary.push((project.clone(), copy)),
        }
        Some((project, at))
    }
    pub(super) fn poll_companions(&mut self) -> bool {
        let Load::Ready(profile) = &mut self.profile else {
            return false;
        };
        let (changed, opened) = self
            .bridge
            .poll_companions(&mut self.kraddies, !profile.kraddies.is_empty());
        let Some((data, id)) = opened else {
            return changed;
        };
        let Some((workspace, env)) = profile
            .environments
            .iter_mut()
            .enumerate()
            .find(|(_, env)| env.id == data.name.as_str())
        else {
            return changed;
        };
        let Some((group, index)) = env.insert_chat(&data, id) else {
            self.kraddies
                .apply(crate::features::kraddies::adapter::Update::Failed(
                    "Chat opened outside a local project.".into(),
                ));
            return true;
        };
        self.creation.temporary.push((
            (env.id.clone(), env.groups[group].root.clone()),
            env.groups[group].sessions[index].clone(),
        ));
        if matches!(self.page, Page::Kraddie | Page::Automations) {
            self.select_environment(workspace);
            self.open_in_group(group, index);
        }
        true
    }
}

#[cfg(test)]
#[path = "../../tests/flows/shell_creation/suite.rs"]
mod tests;

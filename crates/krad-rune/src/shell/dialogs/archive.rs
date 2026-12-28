mod agent_sessions;
mod management;
use super::super::{Load, Menu, Model};
use crate::{
    runtime::bridge::Created,
    runtime::mutations::archive::{unsupported, Selection, Target},
    runtime::profile::{Group, Profile},
};
use krad_domain::{AcpAgentId, AcpSessionList, Archive, GroupId};
pub(in crate::shell) use management::CANCEL;
use rune::{TextEdit, Tx};
use std::{cell::OnceCell, cmp::Reverse, rc::Rc, sync::Arc};

pub(in crate::shell) const OPEN: &str = "Open project archive";
pub(in crate::shell) const FIND: &str = "Search archive";
const CHANGED: &str = "The archive changed. Refresh the workspace and try again.";

#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub(in crate::shell) enum View {
    #[default]
    Archive,
    AgentSessions,
}

#[derive(Clone, Copy)]
pub(in crate::shell) enum Row {
    Session(usize),
    Chat(usize),
}

impl Row {
    pub(in crate::shell) fn key(self, source: &Archive) -> Option<String> {
        match self {
            Self::Session(i) => {
                let saved = source.sessions.get(i)?;
                Some(format!("closed-session-{}", saved.id.as_u64()))
            }
            Self::Chat(i) => {
                let saved = source.chats.get(i)?;
                Some(format!("closed-chat-{}", saved.chat.terminal.as_u64()))
            }
        }
    }

    pub(in crate::shell) fn closed(self, source: &Archive) -> std::time::SystemTime {
        match self {
            Self::Session(i) => source.sessions[i].closed,
            Self::Chat(i) => source.chats[i].closed,
        }
    }

    pub(in crate::shell) fn detail(self, source: &Archive) -> (&str, &str, Option<Target>) {
        match self {
            Self::Session(i) => {
                let saved = &source.sessions[i];
                if let Some(reason) = unsupported(saved) {
                    return (&saved.name, reason, None);
                }
                (&saved.name, "Session", Some(Target::Session(saved.id)))
            }
            Self::Chat(i) => {
                let saved = &source.chats[i];
                (
                    &saved.chat.title,
                    &saved.session_name,
                    Some(Target::Chat(saved.chat.terminal)),
                )
            }
        }
    }
}

#[derive(Default)]
pub(in crate::shell) struct Sheet {
    pub(in crate::shell) query: TextEdit,
    project: Option<(String, GroupId)>,
    rail: Option<krad_domain::SessionId>,
    source: std::sync::Weak<Archive>,
    rows: OnceCell<Rc<[Row]>>,
    request: Load<Created>,
    pub(in crate::shell) confirmation: Option<management::Confirmation>,
    change: Load<Box<krad_domain::EnvironmentData>>,
    origin: Option<String>,
    pub(in crate::shell) view: View,
    pub(in crate::shell) agent: Option<AcpAgentId>,
    pub(in crate::shell) sessions: Load<AcpSessionList>,
    pub(in crate::shell) opening: Load<Created>,
    pub(in crate::shell) deleting: Load<()>,
}

impl Sheet {
    pub(in crate::shell) fn pending(&self) -> bool {
        matches!(self.request, Load::Pending(_))
            || matches!(self.change, Load::Pending(_))
            || matches!(self.opening, Load::Pending(_))
            || matches!(self.deleting, Load::Pending(_))
    }
    pub(in crate::shell) fn edit(&mut self) -> &mut TextEdit {
        self.rows.take();
        &mut self.query
    }
    pub(in crate::shell) fn error(&self) -> Option<&str> {
        if let Load::Failed(reason) = &self.change {
            return Some(reason);
        }
        if let Load::Failed(reason) = &self.request {
            return Some(reason);
        }
        if let Load::Failed(reason) = &self.opening {
            return Some(reason);
        }
        if let Load::Failed(reason) = &self.deleting {
            return Some(reason);
        }
        if self.view == View::AgentSessions {
            if let Load::Failed(reason) = &self.sessions {
                return Some(reason);
            }
        }
        None
    }

    fn results(&self, source: &Archive, group: GroupId) -> Rc<[Row]> {
        Rc::clone(
            self.rows
                .get_or_init(|| closed(source, group, self.query.text.trim()).into()),
        )
    }
}

pub(in crate::shell) fn closed(source: &Archive, group: GroupId, filter: &str) -> Vec<Row> {
    let sessions = source
        .sessions
        .iter()
        .enumerate()
        .filter(|(_, s)| s.group == group && s.matches(filter))
        .map(|(i, s)| (Reverse(s.closed), Row::Session(i)));
    let chats = source
        .chats
        .iter()
        .enumerate()
        .filter(|(_, c)| c.group == group && c.matches(filter))
        .map(|(i, c)| (Reverse(c.closed), Row::Chat(i)));
    let mut rows: Vec<_> = sessions.chain(chats).collect();
    rows.sort_by_key(|row| row.0);
    rows.into_iter().map(|(_, row)| row).collect()
}

impl Model {
    pub(in crate::shell) fn rail_menu(
        &mut self,
        group: krad_domain::GroupId,
        id: krad_domain::SessionId,
        x: f32,
        y: f32,
        tx: &mut Tx,
    ) {
        let Some(env) = self.environment() else {
            return;
        };
        if self.archive.pending() || self.rename.pending() {
            return;
        }
        self.archive = Sheet {
            project: Some((env.id.clone(), group)),
            rail: Some(id),
            source: Arc::downgrade(&env.archive),
            origin: tx.focused().map(str::to_owned),
            ..Sheet::default()
        };
        if self.close_target(true).is_some() {
            self.chat.close_popovers();
            self.detail.close_menu();
            self.menu = Menu::Rail { x, y };
            tx.focus("Archive session", false);
        }
    }

    fn archive_project(&self) -> Option<(&crate::runtime::profile::Environment, &Group, GroupId)> {
        if self.archive.rail.is_none() {
            let group = self.archive_group()?;
            let (env, project) = self.shown_project()?;
            return self.can_reopen().then_some((env, project, group));
        }
        let (name, id) = self.archive.project.as_ref()?;
        let env = self.environment()?;
        if env.id != *name
            || !self.bridge.connected()
            || self.bridge.read_only()
            || self.archive.pending()
            || !Arc::ptr_eq(&env.archive, &self.archive.source.upgrade()?)
        {
            return None;
        }
        let project = env
            .groups
            .iter()
            .find(|group| group.id == Some(*id) && krad_domain::is_rooted(&group.root))?;
        Some((env, project, *id))
    }

    pub(in crate::shell) fn close_target(
        &self,
        rail: bool,
    ) -> Option<&crate::runtime::profile::Session> {
        if !rail {
            return self.tab_session();
        }
        let id = self.archive.rail?;
        let (_, project, _) = self.archive_project()?;
        project.sessions.iter().find(|session| {
            session.id == Some(id)
                && session.placement.is_none()
                && !session.panes.iter().any(|p| p.cloud)
        })
    }

    pub(in crate::shell) fn has_archive(&self) -> bool {
        self.group().is_some_and(|g| g.id.is_some())
    }

    pub(in crate::shell) fn choose_archive(&mut self, origin: Option<String>) -> bool {
        let Some((env, group)) = self.environment().zip(self.group().and_then(|g| g.id)) else {
            return false;
        };
        if self.archive.pending() {
            return false;
        }
        self.archive = Sheet {
            project: Some((env.id.clone(), group)),
            source: Arc::downgrade(&env.archive),
            origin,
            ..Sheet::default()
        };
        true
    }

    pub(crate) fn open_archive(&mut self, tx: &mut Tx) {
        if !self.choose_archive(tx.focused().map(str::to_owned)) {
            return;
        }
        self.menu = Menu::Archive;
        self.search = None;
        tx.focus(FIND, false);
    }

    pub(in crate::shell) fn dismiss_archive(&mut self, tx: &mut Tx) {
        if self.cancel_confirmation(tx) {
            return;
        }
        self.menu = Menu::Closed;
        self.archive.rows.take();
        if !self.archive.pending() {
            self.archive.request = Load::Idle;
        }
        self.archive.sessions = Load::Idle;
        if !matches!(self.archive.opening, Load::Pending(_)) {
            self.archive.opening = Load::Idle;
        }
        if !matches!(self.archive.deleting, Load::Pending(_)) {
            self.archive.deleting = Load::Idle;
        }
        if let Some(key) = self.archive.origin.take() {
            tx.focus(key, false);
        }
    }

    fn archive_group(&self) -> Option<GroupId> {
        let (name, group) = self.archive.project.as_ref()?;
        let env = self.environment()?;
        (env.id == *name
            && self.group()?.id == Some(*group)
            && Arc::ptr_eq(&env.archive, &self.archive.source.upgrade()?))
        .then_some(*group)
    }

    pub(in crate::shell) fn archive_rows(&self) -> Option<(Arc<Archive>, Rc<[Row]>)> {
        let group = self.archive_group()?;
        let source = &self.environment()?.archive;
        Some((Arc::clone(source), self.archive.results(source, group)))
    }

    fn shown_project(&self) -> Option<(&crate::runtime::profile::Environment, &Group)> {
        self.environment()
            .zip(self.group())
            .filter(|(_, group)| krad_domain::is_rooted(&group.root))
    }

    pub(in crate::shell) fn can_reopen(&self) -> bool {
        self.bridge.connected()
            && !self.bridge.read_only()
            && self.shown_project().is_some()
            && !self.archive.pending()
    }

    pub(in crate::shell) fn reopen(&mut self, target: Target) {
        if !matches!(self.menu, Menu::Archive | Menu::Chats)
            || self.archive.confirmation.is_some()
            || !self.can_reopen()
        {
            return;
        }
        let Some(group) = self.archive_group() else {
            return;
        };
        let Some((env, project)) = self.shown_project() else {
            return;
        };
        let selection = Selection {
            source: Arc::clone(&env.archive),
            group,
            target,
        };
        self.archive.request = self
            .bridge
            .reopen(env.id.clone(), project.root.clone(), selection);
    }

    pub(in crate::shell) fn archive_error(&self) -> Option<&str> {
        if self.menu == Menu::Archive {
            None
        } else {
            self.archive.error()
        }
    }

    pub(in crate::shell) fn poll_archive(&mut self, tx: &mut Tx) -> bool {
        let mut changed = false;
        if self.archive.change.poll(tx) {
            self.finish_change(tx);
            changed = true;
        }
        if self.archive.request.poll(tx) {
            changed = true;
            if matches!(self.archive.request, Load::Ready(_)) {
                self.finish_reopen(tx);
            }
        }
        if self.archive.sessions.poll(tx) {
            changed = true;
        }
        if self.archive.deleting.poll(tx) {
            changed = true;
            if matches!(self.archive.deleting, Load::Ready(())) {
                self.finish_agent_delete(tx);
            }
        }
        if self.archive.opening.poll(tx) {
            changed = true;
            if matches!(self.archive.opening, Load::Ready(_)) {
                self.finish_agent_open(tx);
            }
        }
        changed
    }

    fn finish_reopen(&mut self, tx: &mut Tx) {
        let Load::Ready(opened) = std::mem::take(&mut self.archive.request) else {
            return;
        };
        let active =
            matches!(self.menu, Menu::Archive | Menu::Chats) && self.archive_group().is_some();
        let Load::Ready(profile) = &mut self.profile else {
            return;
        };
        let Some((group, index, pane)) = install(profile, opened) else {
            self.archive.request = Load::Failed(CHANGED.to_owned());
            return;
        };
        self.archive = Sheet::default();
        if active {
            self.open_in_group(group, index);
            self.menu = Menu::Closed;
            if let Some(shown) = self.tab_session().and_then(|s| s.panes.get(pane)) {
                let id = shown.id;
                self.detail.hidden.remove(&id);
            }
            self.keep_session_open(index);
            self.detail.select_pane(pane);
            if self.chat_key().is_some() {
                tx.focus("chat-draft", false);
            } else {
                self.focus_open_tab(tx);
            }
        }
    }
}

fn install(profile: &mut Profile, mut opened: Created) -> Option<(usize, usize, usize)> {
    let data = &mut opened.data;
    let env = profile
        .environments
        .iter_mut()
        .find(|e| e.id == data.name.as_str())?;
    let lead = data.active_session?;
    let workers = data.open_workers(lead);
    let restored = std::iter::once(Some(lead))
        .chain(workers.iter().map(|&id| data.session_of(id)))
        .map(|id| {
            let session = data.session(id?)?;
            let root = &data.group(session.group?)?.root;
            let group = env
                .groups
                .iter()
                .position(|g| g.id == session.group && g.root == *root)?;
            let mut project = Group {
                root: root.clone(),
                ..Group::default()
            };
            project.read_session(data, session);
            Some((group, project.sessions.pop()?))
        })
        .collect::<Option<Vec<_>>>()?;
    let (selected, pane) = restored.iter().enumerate().find_map(|(i, (_, saved))| {
        saved
            .panes
            .iter()
            .position(|p| p.id == opened.id)
            .map(|pane| (i, pane))
    })?;
    let mut focus = None;
    for (i, (group, saved)) in restored.into_iter().enumerate() {
        let sessions = &mut env.groups[group].sessions;
        let index = if let Some(index) = sessions.iter().position(|s| s.id == saved.id) {
            sessions[index] = saved;
            index
        } else {
            sessions.push(saved);
            sessions.len() - 1
        };
        if i == selected {
            focus = Some((group, index, pane));
        }
    }
    env.archive = Arc::new(std::mem::take(&mut data.archive));
    focus
}

#[cfg(test)]
#[path = "../../../tests/flows/shell_archive/suite.rs"]
mod tests;

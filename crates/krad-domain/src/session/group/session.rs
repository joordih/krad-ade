use super::{DiffComment, SessionChanges, SessionLead, SessionLook, SessionMemory, SessionPanes};
use crate::attention::SessionAttention;
use crate::cloud::CloudPlacement;
use crate::environment::{EnvironmentData, TerminalNode};
use crate::ids::{GroupId, SessionId, TerminalId};
use crate::mosaic::MosaicState;
use crate::view::EnvironmentView;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

pub const DEFAULT_SESSION_NAME: &str = "Main";

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct Session {
    pub id: SessionId,
    pub group: Option<GroupId>,
    pub name: String,
    pub tabs: MosaicState,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lead: Option<SessionLead>,
    #[serde(default)]
    pub panes: SessionPanes,
    #[serde(default, skip_serializing_if = "SessionLook::is_plain")]
    pub look: SessionLook,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_chat: Option<TerminalId>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub changes: Option<SessionChanges>,
    #[serde(default, skip_serializing_if = "SessionAttention::is_default")]
    pub attention: SessionAttention,
    #[serde(
        default,
        skip_serializing_if = "Vec::is_empty",
        deserialize_with = "super::diff_comment::kept_diff_comments"
    )]
    pub diff_comments: Vec<DiffComment>,
    #[serde(default, skip_serializing_if = "SessionMemory::is_plain")]
    pub memory: SessionMemory,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cloud: Option<CloudPlacement>,
}

impl Session {
    pub fn tiles(&self) -> impl Iterator<Item = TerminalId> + '_ {
        self.tabs
            .tabs
            .iter()
            .flat_map(|tab| tab.tiles.iter().map(|tile| tile.id))
    }
}

impl EnvironmentData {
    pub fn enter_sessions(&mut self) {
        self.ensure_sessions();
        self.assign_terminals();
    }

    #[must_use]
    pub fn tabs(&self) -> Option<&MosaicState> {
        self.current_session().map(|session| &session.tabs)
    }

    pub fn tabs_mut(&mut self) -> Option<&mut MosaicState> {
        self.current_session_mut().map(|session| &mut session.tabs)
    }

    pub fn place_terminal(&mut self, id: TerminalId, anchor: Option<TerminalId>) {
        if let Some(tabs) = self.tabs_mut() {
            match anchor {
                Some(anchor) => tabs.add_terminal_after(id, anchor),
                None => tabs.add_terminal(id),
            }
        }
        self.ensure_sessions();
        self.assign_terminals();
    }

    pub fn remove_terminal_tiles(&mut self, id: TerminalId) {
        for session in &mut self.sessions {
            session.tabs.remove_terminal(id);
        }
        self.drop_worker(id);
    }

    #[must_use]
    pub fn session(&self, id: SessionId) -> Option<&Session> {
        self.sessions.iter().find(|session| session.id == id)
    }

    #[must_use]
    pub fn current_session(&self) -> Option<&Session> {
        self.session(self.active_session?)
    }

    pub fn current_session_mut(&mut self) -> Option<&mut Session> {
        let id = self.active_session?;
        self.sessions.iter_mut().find(|session| session.id == id)
    }

    pub fn sessions_of(&self, group: Option<GroupId>) -> impl Iterator<Item = &Session> {
        self.sessions
            .iter()
            .filter(move |session| session.group == group)
    }

    #[must_use]
    pub fn session_of(&self, terminal: TerminalId) -> Option<SessionId> {
        self.sessions
            .iter()
            .find(|session| session.tabs.tab_of(terminal).is_some())
            .map(|session| session.id)
    }

    pub fn step_session(&mut self, forward: bool) -> bool {
        let Some(current) = self.current_session() else {
            return false;
        };
        let (id, group) = (current.id, current.group);
        let ids: Vec<SessionId> = self.sessions_of(group).map(|session| session.id).collect();
        let Some(at) = ids.iter().position(|session| *session == id) else {
            return false;
        };
        let next = if forward {
            (at + 1) % ids.len()
        } else {
            (at + ids.len() - 1) % ids.len()
        };
        next != at && self.show_session(ids[next])
    }

    pub fn select_session(&mut self, id: SessionId) -> bool {
        let exists = self.session(id).is_some();
        if exists {
            self.active_session = Some(id);
        }
        exists
    }

    pub fn show_session(&mut self, id: SessionId) -> bool {
        let selected = self.select_session(id);
        if selected {
            self.view = EnvironmentView::Sessions;
        }
        selected
    }

    pub fn show_terminal(&mut self, terminal: TerminalId) -> bool {
        if self.session_of(terminal).is_none() {
            return false;
        }
        self.reveal_terminal(terminal);
        self.view = EnvironmentView::Sessions;
        true
    }

    pub fn close_session(&mut self, id: SessionId) -> bool {
        let Some(session) = self.session(id) else {
            return false;
        };
        let group = session.group;
        let held: Vec<TerminalId> = session
            .tabs
            .tabs
            .iter()
            .flat_map(|tab| tab.tiles.iter().map(|tile| tile.id))
            .collect();
        for terminal in held {
            self.drop_terminal(terminal);
        }
        self.sessions.retain(|session| session.id != id);
        if self.active_session == Some(id) {
            self.active_session = self.heir_session(group);
        }
        self.assign_terminals();
        true
    }

    pub fn reveal_terminal(&mut self, terminal: TerminalId) {
        let Some(session) = self.session_of(terminal) else {
            return;
        };
        self.active_session = Some(session);
        self.remember_chat(terminal);
        if let Some(tabs) = self.tabs_mut() {
            if let Some(tab) = tabs.tab_of(terminal) {
                tabs.select(tab);
            }
        }
    }

    #[must_use]
    pub fn next_session_id(&self) -> SessionId {
        SessionId(
            self.sessions
                .iter()
                .map(|session| session.id.as_u64())
                .max()
                .map_or(1, |last| last + 1),
        )
    }

    pub(super) fn push_session(&mut self, group: Option<GroupId>, name: String) -> SessionId {
        let id = self.next_session_id();
        self.insert_session(id, group, name);
        id
    }

    pub(super) fn insert_session(&mut self, id: SessionId, group: Option<GroupId>, name: String) {
        self.sessions.push(Session {
            id,
            group,
            name,
            tabs: MosaicState::with_terminals(&[]),
            lead: None,
            panes: SessionPanes::default(),
            look: SessionLook::default(),
            last_chat: None,
            changes: None,
            attention: SessionAttention::default(),
            diff_comments: Vec::new(),
            memory: SessionMemory::default(),
            cloud: None,
        });
    }

    pub(crate) fn home_of(&self, node: &TerminalNode) -> Option<GroupId> {
        node.group.filter(|group| self.group(*group).is_some())
    }

    pub(super) fn heir_session(&self, group: Option<GroupId>) -> Option<SessionId> {
        self.sessions_of(group)
            .next()
            .or_else(|| self.sessions.first())
            .map(|session| session.id)
    }

    pub(super) fn ensure_sessions(&mut self) {
        let known: HashSet<_> = self.groups.iter().map(|group| group.id).collect();
        self.sessions
            .retain(|session| session.group.is_none_or(|group| known.contains(&group)));
        let mut covered: HashSet<_> = self.sessions.iter().map(|session| session.group).collect();
        let mut missing = Vec::new();
        for node in &self.nodes {
            let home = node.group.filter(|id| known.contains(id));
            if covered.insert(home) {
                missing.push(home);
            }
        }
        for home in missing {
            self.push_session(home, DEFAULT_SESSION_NAME.to_owned());
        }
        if self.current_session().is_none() {
            self.active_session = self.sessions.first().map(|session| session.id);
        }
    }

    pub(super) fn assign_terminals(&mut self) {
        let known: HashSet<_> = self.groups.iter().map(|group| group.id).collect();
        let mut holders = HashMap::with_capacity(self.nodes.len());
        let mut fallback = HashMap::new();
        for session in &self.sessions {
            for id in session.tiles() {
                holders.entry((session.group, id)).or_insert(session.id);
            }
            let target = fallback.entry(session.group).or_insert(session.id);
            if Some(session.id) == self.active_session {
                *target = session.id;
            }
        }
        let mut assigned: HashMap<SessionId, Vec<TerminalId>> = HashMap::new();
        for node in &self.nodes {
            let home = node.group.filter(|id| known.contains(id));
            if let Some(&id) = holders
                .get(&(home, node.id))
                .or_else(|| fallback.get(&home))
            {
                assigned.entry(id).or_default().push(node.id);
            }
        }
        for session in &mut self.sessions {
            let ids = assigned.get(&session.id).map_or(&[][..], Vec::as_slice);
            session.tabs.reconcile(ids);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::environment::seed_environment;
    use crate::group::SessionSpec;
    use std::path::PathBuf;

    fn holders(environment: &EnvironmentData, id: TerminalId) -> usize {
        environment
            .sessions
            .iter()
            .filter(|session| session.tabs.tab_of(id).is_some())
            .count()
    }

    fn grouped_environment() -> (EnvironmentData, GroupId, GroupId) {
        let mut environment = seed_environment();
        let api = environment.add_group(PathBuf::from("/work/api"), None);
        let web = environment.add_group(PathBuf::from("/work/web"), None);
        environment.nodes[0].group = Some(api);
        environment.nodes[1].group = Some(api);
        (environment, api, web)
    }

    fn session_terminals(environment: &EnvironmentData, group: Option<GroupId>) -> Vec<TerminalId> {
        environment
            .sessions_of(group)
            .flat_map(|session| session.tabs.tabs.iter())
            .flat_map(|tab| tab.tiles.iter().map(|tile| tile.id))
            .collect()
    }

    #[test]
    fn assignment_prefers_the_first_existing_tab_then_the_active_session_in_its_group() {
        let (mut env, api, web) = grouped_environment();
        let first = env.push_session(Some(api), "First".into());
        let second = env.push_session(Some(api), "Second".into());
        env.push_session(Some(web), "Elsewhere".into());
        env.active_session = Some(second);
        for session in &mut env.sessions {
            session.tabs.add_terminal(TerminalId(1));
        }
        env.sessions[2].tabs.add_terminal(TerminalId(2));
        env.enter_sessions();
        assert_eq!(env.session_of(TerminalId(1)), Some(first));
        assert_eq!(holders(&env, TerminalId(1)), 1);
        assert_eq!(env.session_of(TerminalId(2)), Some(second));
        assert_eq!(holders(&env, TerminalId(2)), 1);
        assert_eq!(session_terminals(&env, None), [TerminalId(3)]);
        assert_eq!(env.active_session, Some(second));
        env.sessions[1].tabs.remove_terminal(TerminalId(2));
        env.active_session = Some(env.sessions[2].id);
        env.enter_sessions();
        assert_eq!(env.session_of(TerminalId(2)), Some(first));
    }

    #[test]
    fn sessions_mode_gives_a_default_session_only_to_groups_with_terminals() {
        let (mut environment, api, web) = grouped_environment();
        environment.enter_sessions();
        assert_eq!(environment.sessions.len(), 2, "api and the ungrouped");
        assert_eq!(environment.sessions_of(Some(web)).count(), 0);
        assert!(environment
            .sessions
            .iter()
            .all(|session| session.name == DEFAULT_SESSION_NAME));
        assert_eq!(
            session_terminals(&environment, Some(api)),
            [TerminalId(1), TerminalId(2)]
        );
        assert_eq!(session_terminals(&environment, Some(web)), Vec::new());
        assert_eq!(session_terminals(&environment, None), [TerminalId(3)]);
        environment.enter_sessions();
        assert_eq!(environment.sessions.len(), 2, "entering twice is a no-op");
    }

    #[test]
    fn stepping_cycles_through_the_sessions_of_the_current_group() {
        let (mut environment, api, _) = grouped_environment();
        environment.enter_sessions();
        environment.reveal_terminal(TerminalId(1));
        let first = environment.active_session;
        let second = environment.new_session(Some(api), SessionSpec::default());
        assert_eq!(environment.active_session, Some(second));
        assert!(environment.step_session(true));
        assert_eq!(environment.active_session, first);
        assert!(environment.step_session(false));
        assert_eq!(environment.active_session, Some(second));
    }

    #[test]
    fn closing_a_session_closes_its_terminals_instead_of_moving_them() {
        let (mut environment, api, _) = grouped_environment();
        environment.enter_sessions();
        let second = environment.new_session(Some(api), SessionSpec::default());
        environment.reveal_terminal(TerminalId(1));
        let main = environment.active_session;
        assert_ne!(main, Some(second));
        environment.active_session = Some(second);
        environment.remove_terminal_tiles(TerminalId(2));
        environment.place_terminal(TerminalId(2), None);
        assert_eq!(environment.session_of(TerminalId(2)), Some(second));
        assert!(environment.close_session(second));
        assert!(environment.session(second).is_none());
        assert_eq!(holders(&environment, TerminalId(2)), 0);
        assert!(environment
            .nodes
            .iter()
            .all(|node| node.id != TerminalId(2)));
        assert_eq!(environment.session_of(TerminalId(1)), main);
        assert_eq!(environment.active_session, main);
    }

    #[test]
    fn the_last_session_of_a_group_closes_with_its_terminals() {
        let (mut environment, api, _) = grouped_environment();
        environment.enter_sessions();
        environment.reveal_terminal(TerminalId(1));
        let Some(main) = environment.active_session else {
            return;
        };
        assert!(environment.close_session(main));
        assert_eq!(environment.sessions_of(Some(api)).count(), 0);
        assert!(environment.nodes.iter().all(|node| node.group != Some(api)));
        environment.enter_sessions();
        assert_eq!(
            environment.sessions_of(Some(api)).count(),
            0,
            "nothing comes back for the closed terminals"
        );
        assert!(environment.current_session().is_some());
    }

    #[test]
    fn showing_a_session_leaves_whatever_view_was_open() {
        let (mut environment, api, _) = grouped_environment();
        environment.enter_sessions();
        let second = environment.new_session(Some(api), SessionSpec::default());
        for view in EnvironmentView::ALL {
            environment.view = view;
            environment.active_session = None;
            assert!(environment.show_session(second), "{view:?}");
            assert_eq!(environment.view, EnvironmentView::Sessions, "{view:?}");
            assert_eq!(environment.active_session, Some(second), "{view:?}");
        }
    }

    #[test]
    fn showing_a_terminal_opens_its_session_from_any_view() {
        let (mut environment, _, _) = grouped_environment();
        environment.enter_sessions();
        let home = environment.session_of(TerminalId(3));
        for view in EnvironmentView::ALL {
            environment.view = view;
            environment.reveal_terminal(TerminalId(1));
            assert!(environment.show_terminal(TerminalId(3)), "{view:?}");
            assert_eq!(environment.view, EnvironmentView::Sessions, "{view:?}");
            assert_eq!(environment.active_session, home, "{view:?}");
        }
    }

    #[test]
    fn showing_something_unknown_keeps_the_open_view() {
        let (mut environment, _, _) = grouped_environment();
        environment.enter_sessions();
        environment.view = EnvironmentView::Notes;
        let shown = environment.active_session;
        assert!(!environment.show_session(SessionId(u64::MAX)));
        assert!(!environment.show_terminal(TerminalId(u64::MAX)));
        assert_eq!(environment.view, EnvironmentView::Notes);
        assert_eq!(environment.active_session, shown);
    }

    #[test]
    fn an_empty_session_closes_even_when_it_is_the_last_one() {
        let (mut environment, _, web) = grouped_environment();
        environment.enter_sessions();
        let only = environment.new_session(Some(web), SessionSpec::default());
        assert!(environment.close_session(only));
        assert_eq!(environment.sessions_of(Some(web)).count(), 0);
        assert!(environment.current_session().is_some());
    }

    #[test]
    fn removing_a_group_in_sessions_mode_removes_its_sessions() {
        let (mut environment, api, _) = grouped_environment();
        environment.enter_sessions();
        environment.new_session(Some(api), SessionSpec::default());
        assert!(environment.remove_group(api).is_some());
        assert!(environment
            .sessions
            .iter()
            .all(|session| session.group != Some(api)));
        assert!(environment.current_session().is_some(), "another one shows");
        for id in [TerminalId(1), TerminalId(2)] {
            assert_eq!(holders(&environment, id), 0, "{id:?}");
        }
        assert_eq!(holders(&environment, TerminalId(3)), 1);
        let added = environment.add_group(PathBuf::from("/work/docs"), None);
        assert_eq!(
            environment.sessions_of(Some(added)).count(),
            0,
            "a new group starts empty"
        );
    }
}

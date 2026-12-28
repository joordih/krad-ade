use super::{Environment, Group};
use krad_domain::{EnvironmentData, NodeKind, TerminalId};

impl Environment {
    pub(crate) fn matches_workspace(&self, data: &EnvironmentData) -> bool {
        self.id == data.name.as_str()
            && match &data.host {
                krad_domain::Host::Local => self.local,
                host => !self.local && self.host == host.to_string(),
            }
    }

    pub(crate) fn insert_chat(
        &mut self,
        data: &EnvironmentData,
        id: TerminalId,
    ) -> Option<(usize, usize)> {
        self.insert_session(data, id, NodeKind::Chat)
    }

    pub(crate) fn insert_session(
        &mut self,
        data: &EnvironmentData,
        id: TerminalId,
        kind: NodeKind,
    ) -> Option<(usize, usize)> {
        let holds_kind = self.local
            || kind == NodeKind::Chat
            || data.host.distro().is_some()
            || data.host.machine().is_some();
        if !self.matches_workspace(data) || !holds_kind {
            return None;
        }
        let chat = data.nodes.iter().find(|node| node.id == id)?;
        let session = data.session(data.session_of(id)?)?;
        if chat.kind != kind
            || chat.cloud.is_some()
            || session.cloud.is_some()
            || chat.group != session.group
        {
            return None;
        }
        let root = match session.group {
            Some(id) => {
                let root = data.group(id)?.root.as_path();
                if root.as_os_str().is_empty() {
                    return None;
                }
                root
            }
            None if session.memory.kraddie.is_some() => std::path::Path::new(""),
            None => return None,
        };
        let mut matches = self
            .groups
            .iter()
            .enumerate()
            .filter(|(_, group)| group.root == root);
        let index = match matches.next() {
            Some((index, _)) if matches.next().is_none() => index,
            None if session.group.is_none() => self.groups.len(),
            _ => return None,
        };
        for (group_index, group) in self.groups.iter().enumerate() {
            for (position, saved) in group.sessions.iter().enumerate() {
                if saved.panes.iter().any(|pane| pane.id == id) {
                    return (group_index == index).then_some((index, position));
                }
                if saved
                    .panes
                    .iter()
                    .any(|pane| session.tiles().any(|tile| tile == pane.id))
                {
                    return None;
                }
            }
        }
        if index == self.groups.len() {
            self.groups.push(Group {
                name: "Ungrouped".into(),
                ..Group::default()
            });
        }
        let group = &mut self.groups[index];
        let position = group.sessions.len();
        group.read_session(data, session);
        if group.sessions[position].title.trim().is_empty() {
            group.sessions[position].title.clone_from(&chat.title);
        }
        Some((index, position))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use krad_domain::{EnvironmentName, GroupId, SessionSpec, TerminalNode};

    fn add_chat(data: &mut EnvironmentData, group: GroupId) -> serde_json::Result<TerminalId> {
        let id = TerminalId(data.next_id);
        data.next_id += 1;
        data.new_session(Some(group), SessionSpec::default());
        let mut node: TerminalNode =
            serde_json::from_str(r#"{"id":1,"title":"Chat","kind":"Chat","state":"Idle"}"#)?;
        node.id = id;
        node.group = Some(group);
        data.nodes.push(node);
        data.place_terminal(id, None);
        data.remember_chat(id);
        Ok(id)
    }

    #[test]
    fn kraddie_chat_without_a_project_gets_one_ungrouped_entry(
    ) -> Result<(), Box<dyn std::error::Error>> {
        let mut data = EnvironmentData::empty(EnvironmentName::new("local".into()));
        let mut profile = Environment::from(data.clone());
        let kraddie =
            krad_domain::Kraddie::new("Bolt".parse()?, krad_domain::AgentPreset::ClaudeCode);
        data.new_kraddie_session(None, kraddie.id(), SessionSpec::default());
        let node: TerminalNode =
            serde_json::from_str(r#"{"id":1,"title":"Chat","kind":"Chat","state":"Idle"}"#)?;
        let id = node.id;
        data.nodes.push(node);
        data.place_terminal(id, None);
        data.remember_chat(id);
        assert_eq!(profile.insert_chat(&data, id), Some((0, 0)));
        assert_eq!(profile.insert_chat(&data, id), Some((0, 0)));
        assert_eq!(profile.groups.len(), 1);
        assert!(profile.groups[0].root.as_os_str().is_empty());
        Ok(())
    }

    #[test]
    fn appends_once_by_root_without_replacing_saved_history() -> serde_json::Result<()> {
        let mut data = EnvironmentData::empty(EnvironmentName::new("workspace".into()));
        let group = data.add_group("/project".into(), None);
        data.add_group("/other".into(), None);
        add_chat(&mut data, group)?;
        let mut profile = Environment::from(data.clone());
        profile.groups.swap(0, 1);
        profile.groups[1].sessions[0].panes[0].lines = ["Saved".into()].into();
        let id = add_chat(&mut data, group)?;
        add_chat(&mut data, group)?;
        assert_eq!(profile.insert_chat(&data, id), Some((1, 1)));
        assert_eq!(profile.insert_chat(&data, id), Some((1, 1)));
        assert!(profile.groups[0].sessions.is_empty());
        let sessions = &profile.groups[1].sessions;
        assert_eq!(sessions.len(), 2);
        assert_eq!(sessions[0].panes[0].lines.as_ref(), ["Saved"]);
        assert_eq!(sessions[1].last_chat, Some(id));
        assert_eq!(sessions[1].panes[0].id, id);
        Ok(())
    }

    #[test]
    fn a_workspace_inside_a_machine_takes_its_chats_and_terminals() -> serde_json::Result<()> {
        let mut data = EnvironmentData::empty(EnvironmentName::new("box".into()));
        let machine = krad_domain::ExtensionMachine {
            extension: "docker".into(),
            kind: "container".into(),
            id: "0a1b".into(),
            label: "web".into(),
        };
        data.host = krad_domain::Host::Extension { machine };
        let group = data.add_group("/srv/app".into(), None);
        let mut profile = Environment::from(data.clone());
        let chat = add_chat(&mut data, group)?;
        let terminal = add_chat(&mut data, group)?;
        data.nodes[1].kind = NodeKind::Terminal;
        assert_eq!(profile.insert_chat(&data, chat), Some((0, 0)));
        let kind = NodeKind::Terminal;
        assert_eq!(profile.insert_session(&data, terminal, kind), Some((0, 1)));
        data.host = krad_domain::Host::Local;
        assert!(!profile.matches_workspace(&data));
        Ok(())
    }

    #[test]
    fn refuses_cloud_sessions_and_ambiguous_project_roots() -> serde_json::Result<()> {
        let mut data = EnvironmentData::empty(EnvironmentName::new("workspace".into()));
        let group = data.add_group("/project".into(), None);
        let mut profile = Environment::from(data.clone());
        let id = add_chat(&mut data, group)?;
        data.sessions[0].cloud = Some(krad_domain::CloudPlacement {
            runner: krad_domain::CloudRunnerId(1),
            repo_dir: "repo".into(),
            worktree: "tree".into(),
            branch: "topic".into(),
            origin: None,
        });
        assert_eq!(profile.insert_chat(&data, id), None);
        data.sessions[0].cloud = None;
        data.nodes[0].cloud = Some(serde_json::from_str(r#"{"id":"chat","offset":0}"#)?);
        assert_eq!(profile.insert_chat(&data, id), None);
        data.nodes[0].cloud = None;
        profile.groups.push(profile.groups[0].clone());
        assert_eq!(profile.insert_chat(&data, id), None);
        assert!(profile.groups.iter().all(|group| group.sessions.is_empty()));
        Ok(())
    }

    #[test]
    fn rejects_missing_or_mismatched_runtime_targets() -> serde_json::Result<()> {
        let mut data = EnvironmentData::empty(EnvironmentName::new("workspace".into()));
        let group = data.add_group("/project".into(), None);
        let mut profile = Environment::from(data.clone());
        let id = add_chat(&mut data, group)?;
        assert_eq!(profile.insert_chat(&data, TerminalId(90)), None);
        profile.local = false;
        assert_eq!(profile.insert_chat(&data, id), None);
        profile.local = true;
        data.nodes[0].kind = NodeKind::Terminal;
        assert_eq!(profile.insert_chat(&data, id), None);
        data.nodes[0].kind = NodeKind::Chat;
        data.groups[0].root = "/another".into();
        assert_eq!(profile.insert_chat(&data, id), None);
        data.groups[0].root = "/project".into();
        data.name = EnvironmentName::new("another".into());
        assert_eq!(profile.insert_chat(&data, id), None);
        assert!(profile.groups[0].sessions.is_empty());
        Ok(())
    }
}

use super::{project_file, Group, Pane, Review, Session, Transcript};
use krad_domain::{EnvironmentData, TerminalId, TerminalNode};
use std::{collections::HashMap, path::Path, sync::Arc};

const SAVED_LINES: usize = 300;

fn saved_lines(data: &EnvironmentData, id: TerminalId) -> Arc<[String]> {
    data.meta.get(&id).map_or_else(Arc::default, |meta| {
        let lines = &meta.scrollback;
        Arc::from(&lines[lines.len().saturating_sub(SAVED_LINES)..])
    })
}

pub(super) fn groups(data: &mut EnvironmentData) -> Vec<Group> {
    let mut meta = std::mem::take(&mut data.meta);
    let mut nodes = HashMap::with_capacity(data.nodes.len());
    for node in &data.nodes {
        nodes.entry(node.id).or_insert(node);
    }
    let mut by_group = HashMap::new();
    for session in &data.sessions {
        by_group
            .entry(session.group)
            .or_insert_with(Vec::new)
            .push(session);
    }
    let mut groups: Vec<_> = data
        .groups
        .iter()
        .map(|group| Group {
            id: Some(group.id),
            worktree: group.worktree.clone(),
            name: group.name.clone(),
            root: group.root.clone(),
            ..Group::default()
        })
        .collect();
    if by_group.contains_key(&None) {
        groups.push(Group {
            name: "Ungrouped".to_owned(),
            ..Group::default()
        });
    }
    for group in &mut groups {
        let Some(sessions) = by_group.get(&group.id) else {
            continue;
        };
        group.sessions.reserve(sessions.len());
        for session in sessions {
            group.append(data, session, |id| {
                let node = *nodes.get(&id)?;
                let lines = meta.remove(&id).map_or_else(Arc::default, |meta| {
                    let mut lines = meta.scrollback;
                    lines.drain(..lines.len().saturating_sub(SAVED_LINES));
                    Arc::from(lines)
                });
                Some((node, lines))
            });
        }
    }
    groups
}

impl Pane {
    pub(crate) fn from_node(
        data: &EnvironmentData,
        session: &krad_domain::Session,
        node: &krad_domain::TerminalNode,
        root: &Path,
    ) -> Self {
        Self::with_lines(data, session, node, root, saved_lines(data, node.id))
    }

    fn with_lines(
        data: &EnvironmentData,
        session: &krad_domain::Session,
        node: &TerminalNode,
        root: &Path,
        lines: Arc<[String]>,
    ) -> Self {
        Self {
            id: node.id,
            text_scale: krad_domain::TextScale::new(node.text_scale.as_f32()),
            cloud: node.cloud.is_some() || session.cloud.is_some(),
            title: node.title.clone(),
            kind: node.kind,
            file: node
                .file
                .as_ref()
                .filter(|_| {
                    matches!(
                        data.host,
                        krad_domain::Host::Local | krad_domain::Host::Ssh { .. }
                    ) && node.kind == krad_domain::NodeKind::File
                        && node.cloud.is_none()
                        && session.cloud.is_none()
                })
                .and_then(|file| {
                    Some(Box::new(krad_domain::OpenFile {
                        path: project_file(root, file)?.to_owned(),
                        view: file.view.clone(),
                        pinned: file.pinned,
                    }))
                }),
            transcript: Transcript::for_pane(data, session, node, root),
            lines,
        }
    }
}

// Pane tabs can include guest shells. Only session-owned tiles belong in Rune's strip.
// IDs missing from an older pane layout follow the saved tabs in mosaic order.
pub(crate) fn tab_order(session: &krad_domain::Session) -> Vec<TerminalId> {
    let tabs = session.tiles().collect::<Vec<_>>();
    if session.panes.panes.iter().all(|pane| pane.tabs.is_empty()) {
        return tabs;
    }
    let mut remaining = tabs
        .iter()
        .copied()
        .collect::<std::collections::HashSet<_>>();
    let mut order = Vec::with_capacity(tabs.len());
    for (id, _) in session.panes.layout() {
        if let Some(pane) = session.panes.pane(id) {
            order.extend(
                pane.tabs
                    .iter()
                    .copied()
                    .filter(|tab| remaining.remove(tab)),
            );
        }
    }
    order.extend(tabs.into_iter().filter(|tab| remaining.remove(tab)));
    order
}

impl Group {
    pub(crate) fn read_session(&mut self, data: &EnvironmentData, session: &krad_domain::Session) {
        self.append(data, session, |id| {
            let node = data.nodes.iter().find(|node| node.id == id)?;
            Some((node, saved_lines(data, id)))
        });
    }

    fn append<'a>(
        &mut self,
        data: &'a EnvironmentData,
        session: &krad_domain::Session,
        mut lookup: impl FnMut(TerminalId) -> Option<(&'a TerminalNode, Arc<[String]>)>,
    ) {
        let mut waiting = false;
        let mut panes = Vec::new();
        for (node, lines) in tab_order(session).into_iter().filter_map(&mut lookup) {
            waiting |= node.state == krad_domain::AgentState::WaitingForInput;
            panes.push(Pane::with_lines(data, session, node, &self.root, lines));
        }
        let valid = |id: &TerminalId| panes.iter().any(|pane| pane.id == *id);
        let focused = data.focus.filter(valid).or_else(|| {
            let tile = session.tabs.active_tab()?.tiles.first()?.id;
            let pane = session.panes.pane(session.panes.pane_of(tile)?)?;
            pane.shown.filter(|id| pane.tabs.contains(id) && valid(id))
        });
        let detail = panes
            .iter()
            .find(|pane| Some(pane.id) == session.last_chat)
            .or_else(|| panes.first())
            .filter(|pane| pane.title != session.name)
            .map_or_else(String::new, |pane| pane.title.clone());
        if session.changes.is_some() || !session.diff_comments.is_empty() {
            self.reviews.push(Review {
                session: Some(session.id),
                title: session.name.clone(),
                changes: session.changes.clone(),
                comments: session.diff_comments.clone(),
            });
        }
        self.sessions.push(Session {
            layout: (session.panes.panes.len() > 1).then(|| Box::new(session.panes.clone())),
            placement: session.cloud.clone(),
            id: Some(session.id),
            focused,
            last_chat: session.last_chat,
            title: session.name.clone(),
            detail,
            panes,
            waiting,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use krad_domain::{AgentState, EnvironmentName, SessionSpec, TerminalMeta};

    #[test]
    fn stale_layout_ignores_guests_and_appends_missing_tabs_once() {
        let mut data = EnvironmentData::empty(EnvironmentName::new("local".into()));
        data.new_session(None, SessionSpec::default());
        let session = &mut data.sessions[0];
        let [one, two, three, guest] = [1, 2, 3, 4].map(TerminalId);
        session.tabs.reconcile(&[one, two, three]);
        session.panes = krad_domain::SessionPanes::single(vec![guest, three, three, one]);
        assert_eq!(tab_order(session), [three, one, two]);
    }

    #[test]
    fn bulk_and_single_session_reads_keep_tab_order_and_the_same_saved_tail(
    ) -> Result<(), Box<dyn std::error::Error>> {
        let mut data = EnvironmentData::empty(EnvironmentName::new("local".into()));
        let group = data.add_group(std::env::temp_dir(), None);
        data.new_session(Some(group), SessionSpec::default());
        let mut node: TerminalNode =
            serde_json::from_str(r#"{"id":1,"title":"Chat","kind":"Chat","state":"Idle"}"#)?;
        node.group = Some(group);
        data.nodes.push(node.clone());
        node.id = TerminalId(2);
        node.title = "Worker".into();
        node.state = AgentState::WaitingForInput;
        data.nodes.push(node);
        data.sessions[0]
            .tabs
            .reconcile(&[TerminalId(2), TerminalId(1)]);
        data.sessions[0].last_chat = Some(TerminalId(1));
        data.meta.insert(
            TerminalId(2),
            TerminalMeta {
                cwd: String::new(),
                scrollback: (0..=SAVED_LINES).map(|i| i.to_string()).collect(),
            },
        );
        let mut single = Group::default();
        single.read_session(&data, &data.sessions[0]);
        let bulk = crate::runtime::profile::Environment::from(data);
        for session in [&single.sessions[0], &bulk.groups[0].sessions[0]] {
            assert!(session.waiting);
            assert_eq!(session.detail, "Chat");
            let worker = &session.panes[0];
            assert_eq!(worker.id, TerminalId(2));
            assert_eq!(worker.lines.len(), SAVED_LINES);
            assert_eq!(worker.lines[0], "1");
            assert_eq!(worker.lines[SAVED_LINES - 1], SAVED_LINES.to_string());
            assert_eq!(session.panes[1].id, TerminalId(1));
            assert_eq!(session.panes[1].lines.len(), 0);
        }
        Ok(())
    }
}

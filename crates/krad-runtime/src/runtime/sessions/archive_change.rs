use crate::runtime::workers::working::agent;
use crate::runtime::Runtime;
use krad_domain::{
    Archive, ArchivedSessionId, Edited, EnvironmentData, EnvironmentEdit, EnvironmentName,
    GroupEdit, GroupId, NodeEdit, NodeKind, SessionEdit, SessionId, TerminalId,
};
use krad_protocol::RequestId;
use std::{path::PathBuf, sync::Arc};

const STALE: &str = "The session or archive changed. Refresh the workspace and try again.";
const BUSY: &str = "Stop active agents and resolve pending requests first.";
const NO_HISTORY: &str = "This item has no resumable history. It was left open.";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum CloseMode {
    Archive,
    Delete,
}

impl CloseMode {
    #[must_use]
    pub fn linked(self, data: &EnvironmentData, session: SessionId) -> Vec<TerminalId> {
        let mut linked = match self {
            Self::Archive => data.open_workers(session),
            Self::Delete => data.team_of(session),
        };
        linked.retain(|worker| data.session_of(*worker) != Some(session));
        linked
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ArchiveAction {
    Close {
        session: SessionId,
        name: String,
        panes: Vec<(TerminalId, NodeKind, String)>,
        chat: Option<TerminalId>,
        linked: Vec<TerminalId>,
        mode: CloseMode,
    },
    CloseChats(Vec<TerminalId>),
    CloseProject,
    DeleteSession(ArchivedSessionId),
    DeleteChat(TerminalId),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ArchiveChange {
    pub environment: EnvironmentName,
    pub group: GroupId,
    pub root: PathBuf,
    pub archive: Arc<Archive>,
    pub action: ArchiveAction,
}

impl ArchiveChange {
    fn validate(&self, data: &EnvironmentData) -> Result<Vec<TerminalId>, String> {
        let keeps_archive = matches!(
            self.action,
            ArchiveAction::CloseChats(_) | ArchiveAction::CloseProject
        );
        if data
            .group(self.group)
            .is_none_or(|group| group.root != self.root)
            || (data.archive != *self.archive && !keeps_archive)
        {
            return Err(STALE.into());
        }
        let ArchiveAction::Close {
            session,
            name,
            panes,
            chat,
            linked,
            mode,
        } = &self.action
        else {
            return Ok(Vec::new());
        };
        let current = data.session(*session).ok_or(STALE)?;
        if current.group != Some(self.group)
            || current.cloud.is_some()
            || current.name != *name
            || current.tiles().count() != panes.len()
            || chat.is_some_and(|id| {
                !panes
                    .iter()
                    .any(|(key, kind, _)| *key == id && *kind == NodeKind::Chat)
            })
        {
            return Err(STALE.into());
        }
        let expected = match chat {
            Some(_) => Vec::new(),
            None => mode.linked(data, *session),
        };
        if *linked != expected {
            return Err(STALE.into());
        }
        let mut tiles: std::collections::HashSet<_> = current.tiles().collect();
        let nodes: std::collections::HashMap<_, _> =
            data.nodes.iter().map(|node| (node.id, node)).collect();
        let mut closing = Vec::new();
        let mut resumable = false;
        for (id, kind, title) in panes {
            let node = nodes.get(id).ok_or(STALE)?;
            if !tiles.remove(id)
                || node.kind != *kind
                || node.title != *title
                || node.cloud.is_some()
                || node.group != Some(self.group)
            {
                return Err(STALE.into());
            }
            if chat.is_some_and(|selected| selected != *id) {
                continue;
            }
            if *mode == CloseMode::Archive
                && *kind == NodeKind::Chat
                && (node.resume.is_none()
                    || !node.harness.is_some_and(krad_domain::AgentPreset::is_agent))
            {
                return Err(NO_HISTORY.into());
            }
            if data.archive.holds(*id) {
                return Err(STALE.into());
            }
            resumable |= *kind == NodeKind::Chat
                || (*kind == NodeKind::File && node.file.as_ref().is_some_and(|file| file.pinned));
            closing.push(*id);
        }
        if *mode == CloseMode::Archive && !resumable {
            return Err(NO_HISTORY.into());
        }
        if *mode == CloseMode::Archive
            && linked.iter().any(|id| {
                nodes
                    .get(id)
                    .is_none_or(|node| node.archived_chat().is_none())
            })
        {
            return Err(NO_HISTORY.into());
        }
        Ok(closing)
    }
}

impl Runtime {
    pub(in crate::runtime) fn change_archive(
        &mut self,
        request: RequestId,
        change: &ArchiveChange,
    ) -> Result<Box<EnvironmentData>, String> {
        let name = &change.environment;
        let data = self.environments.data(name).ok_or(STALE)?;
        let closing = change.validate(data)?;
        if let ArchiveAction::CloseChats(chats) = &change.action {
            self.close_and_keep(name, chats)?;
            return Ok(Box::new(self.environments.data(name).ok_or(STALE)?.clone()));
        }
        let edit: EnvironmentEdit = match change.action {
            ArchiveAction::CloseChats(_) => return Err(STALE.into()),
            ArchiveAction::CloseProject => {
                self.close_sessions_of(name, change.group)?;
                GroupEdit::Remove {
                    group: change.group,
                }
                .into()
            }
            ArchiveAction::DeleteSession(archived) => {
                let saved = data
                    .archive
                    .sessions
                    .iter()
                    .find(|s| s.id == archived && s.group == change.group && s.cloud.is_none())
                    .ok_or(STALE)?;
                if saved
                    .all_chats()
                    .any(|chat| data.session_of(chat.terminal).is_some())
                {
                    return Err(STALE.into());
                }
                SessionEdit::DeleteArchived { archived }.into()
            }
            ArchiveAction::DeleteChat(terminal) => {
                if !data
                    .archive
                    .chats
                    .iter()
                    .any(|c| c.chat.terminal == terminal && c.group == change.group)
                    || data.session_of(terminal).is_some()
                {
                    return Err(STALE.into());
                }
                NodeEdit::DeleteArchivedChat { terminal }.into()
            }
            ArchiveAction::Close {
                session,
                chat,
                ref linked,
                mode,
                ..
            } => {
                self.close_chats(name, (session, chat), &closing, linked, mode)?;
                match chat {
                    Some(terminal) => NodeEdit::Close { terminal }.into(),
                    None => SessionEdit::Close { session }.into(),
                }
            }
        };
        match self
            .environments
            .edit(name.clone(), &edit, Some(request), &mut self.outbox)
        {
            Some(Edited::Deleted(chats)) => self.forget_archived(name.clone(), chats),
            Some(Edited::Applied) => {}
            _ => return Err(STALE.into()),
        }
        Ok(Box::new(self.environments.data(name).ok_or(STALE)?.clone()))
    }

    fn close_chats(
        &mut self,
        name: &EnvironmentName,
        (session, chat): (SessionId, Option<TerminalId>),
        closing: &[TerminalId],
        linked: &[TerminalId],
        mode: CloseMode,
    ) -> Result<(), String> {
        let all: Vec<_> = closing.iter().chain(linked).copied().collect();
        let mut busy = all.clone();
        busy.retain(|terminal| self.is_busy(name, *terminal));
        match mode {
            CloseMode::Archive => {
                if !busy.is_empty() {
                    return Err(BUSY.into());
                }
                if !self.settings.current.archive_retention.keeps() {
                    return Err("Archiving is disabled in settings.".into());
                }
                self.unlink_workers(name, closing);
                let at = self.clock.wall();
                let capture: EnvironmentEdit = match chat {
                    Some(terminal) => NodeEdit::ArchiveChat { terminal, at }.into(),
                    None => SessionEdit::Archive { session, at }.into(),
                };
                let captured =
                    self.environments
                        .edit(name.clone(), &capture, None, &mut self.outbox);
                if captured != Some(Edited::Applied) {
                    return Err(NO_HISTORY.into());
                }
            }
            CloseMode::Delete => {
                let forgotten = self
                    .environments
                    .data(name)
                    .into_iter()
                    .flat_map(|data| &data.nodes)
                    .filter(|node| all.contains(&node.id))
                    .filter_map(krad_domain::TerminalNode::archived_chat)
                    .collect();
                self.forget_archived(name.clone(), forgotten);
                self.unlink_workers(name, closing);
                if chat.is_none() {
                    self.environments.edit(
                        name.clone(),
                        &SessionEdit::Leave { session }.into(),
                        None,
                        &mut self.outbox,
                    );
                }
            }
        }
        for terminal in busy {
            self.chats
                .stop_turn(&agent(name, terminal), &mut self.outbox);
        }
        for terminal in linked {
            self.close_worker(&agent(name, *terminal), false);
        }
        for terminal in closing {
            self.stop_worker(&agent(name, *terminal));
        }
        Ok(())
    }

    pub(super) fn unlink_workers(
        &mut self,
        environment: &EnvironmentName,
        terminals: &[TerminalId],
    ) {
        for terminal in terminals {
            let Some((session, mut lead)) = self.environments.data(environment).and_then(|data| {
                let (session, _) = data.worker(*terminal)?;
                Some((session, data.lead(session)?.clone()))
            }) else {
                continue;
            };
            lead.workers.retain(|worker| worker.terminal != *terminal);
            self.environments.edit(
                environment.clone(),
                &SessionEdit::MakeLead { session, lead }.into(),
                None,
                &mut self.outbox,
            );
        }
    }
}

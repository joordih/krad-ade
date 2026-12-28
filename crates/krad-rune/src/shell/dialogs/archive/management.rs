use super::{Load, Menu, Model, Sheet, Target, CHANGED, FIND};
use crate::runtime::profile::{Group, Session};
use krad_domain::{
    AcpAgentId, ChatHome, EnvironmentData, EnvironmentName, NodeKind, ResumeId, SessionId,
    TerminalId,
};
use krad_protocol::{Answer, ChatCommand, Command};
use krad_runtime::{ArchiveAction, ArchiveChange, CloseMode};
use rune::Tx;
use std::{collections::HashSet, path::PathBuf, sync::Arc};

pub(in crate::shell) const CANCEL: &str = "Cancel archive action";

#[derive(Clone)]
pub(in crate::shell) struct AgentDelete {
    pub(in crate::shell) environment: EnvironmentName,
    pub(in crate::shell) root: PathBuf,
    pub(in crate::shell) agent: AcpAgentId,
    pub(in crate::shell) session: ResumeId,
}

#[derive(Clone)]
pub(in crate::shell) enum Action {
    Archive(ArchiveChange),
    DeleteAgentSession(AgentDelete),
}

pub(in crate::shell) struct Confirmation {
    pub(in crate::shell) action: Action,
    pub(in crate::shell) title: String,
    pub(in crate::shell) detail: String,
    pub(in crate::shell) accept: &'static str,
}

fn session_scope(tabs: usize, linked: usize, mode: CloseMode) -> String {
    let tabs = match tabs {
        0 => "The session will close.".to_owned(),
        1 => "Its tab will close.".to_owned(),
        tabs => format!("All {tabs} tabs will close, including hidden tabs."),
    };
    let linked = match linked {
        0 => String::new(),
        1 => " Its linked agent closes with it.".to_owned(),
        linked => format!(" Its {linked} linked agents close with it."),
    };
    let stopped = match mode {
        CloseMode::Archive => "Running shells",
        CloseMode::Delete => "Running agents and shells",
    };
    format!("{tabs}{linked} {stopped} will stop.")
}

impl Model {
    fn close_action(
        &self,
        session: &Session,
        chat: Option<TerminalId>,
        mode: CloseMode,
    ) -> Option<ArchiveAction> {
        if session.placement.is_some()
            || session.panes.iter().any(|pane| pane.cloud)
            || chat.is_some_and(|id| {
                !session
                    .panes
                    .iter()
                    .any(|p| p.id == id && p.kind == NodeKind::Chat)
            })
        {
            return None;
        }
        Some(ArchiveAction::Close {
            session: session.id?,
            name: session.title.clone(),
            panes: session
                .panes
                .iter()
                .map(|pane| (pane.id, pane.kind, pane.title.clone()))
                .collect(),
            linked: match chat {
                Some(_) => Vec::new(),
                None => self.linked_chats(session.id?, mode),
            },
            chat,
            mode,
        })
    }

    fn linked_chats(&self, session: SessionId, mode: CloseMode) -> Vec<TerminalId> {
        self.environment().map_or_else(Vec::new, |env| {
            self.bridge.linked_chats(&env.id, session, mode)
        })
    }

    pub(crate) fn ask_close_item(
        &mut self,
        chat: Option<TerminalId>,
        mode: CloseMode,
        tx: &mut Tx,
    ) {
        let rail = matches!(self.menu, Menu::Rail { .. });
        if !rail && (!self.can_reopen() || self.rename.pending() || !self.has_archive()) {
            return;
        }
        let Some(session) = self.close_target(rail) else {
            return;
        };
        let Some(action) = self.close_action(session, chat, mode) else {
            return;
        };
        let (kind, title, scope) = if let Some(id) = chat {
            let Some(pane) = session.panes.iter().find(|p| p.id == id) else {
                return;
            };
            (
                "chat",
                pane.title.as_str(),
                "Only this chat will close.".to_owned(),
            )
        } else {
            let linked = match &action {
                ArchiveAction::Close { linked, .. } => linked.len(),
                _ => 0,
            };
            (
                "session",
                session.title.as_str(),
                session_scope(session.panes.len(), linked, mode),
            )
        };
        let (verb, accept, notice) = match mode {
            CloseMode::Archive if chat.is_some() => (
                "Archive", "Archive", "Reopen this chat from the project archive.",
            ),
            CloseMode::Archive => (
                "Archive", "Archive",
                "Reopen saved chats and pinned files from the project archive. Terminal output will be lost.",
            ),
            CloseMode::Delete => (
                "Delete", "Delete permanently",
                "This removes the item from Krad permanently. Provider history and project files may remain.",
            ),
        };
        let title = if rail {
            let Some((_, project, _)) = self.archive_project() else {
                return;
            };
            format!("{verb} {kind} “{title}” in “{}”?", project.name)
        } else {
            format!("{verb} {kind} “{title}”?")
        };
        self.detail.close_menu();
        if rail {
            self.menu = Menu::Archive;
        } else {
            self.open_archive(tx);
        }
        self.confirmation(action, title, format!("{scope} {notice}"), accept, tx);
    }

    pub(in crate::shell) fn ask_delete_archived(&mut self, target: Target, tx: &mut Tx) {
        let Some(group) = self.archive_group() else {
            return;
        };
        let Some(env) = self.environment() else {
            return;
        };
        let (action, title, detail) = match target {
            Target::Chat(id) => {
                let Some(item) = env
                    .archive
                    .chats
                    .iter()
                    .find(|c| c.group == group && c.chat.terminal == id)
                else {
                    return;
                };
                (
                    ArchiveAction::DeleteChat(id),
                    format!("Delete archived chat “{}”?", item.chat.title),
                    "This chat will be removed from Krad permanently.".to_owned(),
                )
            }
            Target::Session(id) => {
                let Some(item) = env
                    .archive
                    .sessions
                    .iter()
                    .find(|s| s.group == group && s.id == id && s.cloud.is_none())
                else {
                    return;
                };
                let loose = env
                    .archive
                    .chats
                    .iter()
                    .filter(|c| c.home == ChatHome::Archived(id))
                    .count();
                let count = item.chat_count() + loose;
                let detail = format!(
                    "This removes the session and {count} saved chats from Krad permanently, including {loose} separately archived chats."
                );
                (
                    ArchiveAction::DeleteSession(id),
                    format!("Delete archived session “{}”?", item.name),
                    detail,
                )
            }
        };
        self.confirmation(action, title, detail, "Delete permanently", tx);
    }

    fn confirmation(
        &mut self,
        action: ArchiveAction,
        title: String,
        detail: String,
        accept: &'static str,
        tx: &mut Tx,
    ) {
        if self.menu != Menu::Archive {
            return;
        }
        let Some((env, project, group)) = self.archive_project() else {
            return;
        };
        let change = ArchiveChange {
            environment: EnvironmentName::new(env.id.clone()),
            root: project.root.clone(),
            group,
            archive: Arc::clone(&env.archive),
            action,
        };
        self.archive.confirmation = Some(Confirmation {
            action: Action::Archive(change),
            title,
            detail,
            accept,
        });
        self.archive.request = Load::Idle;
        tx.focus(CANCEL, true);
    }

    pub(super) fn cancel_confirmation(&mut self, tx: &mut Tx) -> bool {
        if self.archive.confirmation.is_none() {
            return false;
        }
        if self.archive.pending() {
            return true;
        }
        self.archive.change = Load::Idle;
        self.archive.deleting = Load::Idle;
        if let Some(confirmation) = self.archive.confirmation.take() {
            if let Action::Archive(change) = confirmation.action {
                if matches!(change.action, ArchiveAction::Close { .. }) {
                    return false;
                }
            }
        }
        tx.focus(FIND, false);
        true
    }

    pub(in crate::shell) fn confirm_archive(&mut self) {
        if self.menu != Menu::Archive || self.archive_project().is_none() {
            return;
        }
        let Some(confirmation) = &self.archive.confirmation else {
            return;
        };
        let action = confirmation.action.clone();
        match action {
            Action::Archive(change) => {
                if let ArchiveAction::Close {
                    session,
                    chat,
                    mode,
                    ..
                } = &change.action
                {
                    if self
                        .close_target(self.archive.rail.is_some())
                        .and_then(|target| self.close_action(target, *chat, *mode))
                        .as_ref()
                        != Some(&change.action)
                        || self.start_chat.switching()
                        || self.creation.pending()
                        || self.closing.pending()
                        || self.rename.pending()
                        || self.removal.pending()
                        || self.workspace_close.pending()
                        || self.transferring()
                    {
                        self.archive.change = Load::Failed(CHANGED.to_owned());
                        return;
                    }
                    if chat.is_none()
                        && self.creation.has_session_draft(
                            change.environment.as_str(),
                            *session,
                            &self.start_chat,
                        )
                    {
                        self.archive.change =
                            Load::Failed("Send or clear the new chat draft first.".into());
                        return;
                    }
                }
                self.archive.change = self.bridge.change_archive(&change, &self.chat);
            }
            Action::DeleteAgentSession(deleted) => {
                if self.archive.pending() {
                    return;
                }
                let command = Command::Chat(ChatCommand::DeleteAcpSession {
                    environment: deleted.environment,
                    root: deleted.root,
                    agent: deleted.agent,
                    session: deleted.session,
                });
                self.archive.deleting = self.bridge.ask(command, |answer| match answer {
                    Answer::Done => Some(()),
                    _ => None,
                });
            }
        }
    }

    pub(super) fn finish_change(&mut self, tx: &mut Tx) {
        if !matches!(self.archive.change, Load::Ready(_)) {
            return;
        }
        let Load::Ready(mut data) = std::mem::take(&mut self.archive.change) else {
            return;
        };
        let Some(confirmation) = self.archive.confirmation.take() else {
            return;
        };
        let Action::Archive(change) = confirmation.action else {
            return;
        };
        let name = change.environment.as_str();
        let same_group = self.environment().is_some_and(|env| env.id == name)
            && self.group().is_some_and(|g| g.id == Some(change.group));
        let Load::Ready(profile) = &mut self.profile else {
            return;
        };
        let Some(env) = profile.environments.iter_mut().find(|e| e.id == name) else {
            return;
        };
        env.archive = Arc::new(std::mem::take(&mut data.archive));
        self.archive.rows.take();
        self.archive.source = Arc::downgrade(&env.archive);
        let ArchiveAction::Close {
            session,
            panes,
            chat,
            linked,
            ..
        } = &change.action
        else {
            if self.menu == Menu::Archive && same_group {
                tx.focus(FIND, false);
            }
            return;
        };
        let closed: HashSet<_> = match chat {
            Some(chat) => HashSet::from([*chat]),
            None => panes
                .iter()
                .map(|(id, ..)| id)
                .chain(linked)
                .copied()
                .collect(),
        };
        self.bridge.forget_closed(&change, &mut self.chat);
        self.settle_closed(&data, *session, &closed);
        self.finish_close(tx);
    }

    pub(in crate::shell) fn settle_closed(
        &mut self,
        data: &EnvironmentData,
        session: SessionId,
        closed: &HashSet<TerminalId>,
    ) {
        let name = data.name.as_str();
        let shown = self
            .environment()
            .filter(|env| env.id == name)
            .and_then(|_| self.group()?.sessions.get(self.selected()?)?.id);
        let mut shown_closed = false;
        let mut forgotten = Vec::new();
        let mut closed_tabs = Vec::new();
        let Load::Ready(profile) = &mut self.profile else {
            return;
        };
        let Some(env) = profile.environments.iter_mut().find(|e| e.id == name) else {
            return;
        };
        for group in &mut env.groups {
            let root = group.root.clone();
            group.sessions.retain_mut(|old| {
                let Some(id) = old.id else {
                    return true;
                };
                if id != session && !old.panes.iter().any(|pane| closed.contains(&pane.id)) {
                    return true;
                }
                let Some(saved) = data.session(id) else {
                    shown_closed |= shown == Some(id);
                    forgotten.push(id);
                    return false;
                };
                let selected = self.detail.active(old).map(|i| old.panes[i].id);
                let mut refreshed = Group {
                    root: root.clone(),
                    ..Group::default()
                };
                refreshed.read_session(data, saved);
                if let Some(updated) = refreshed.sessions.pop() {
                    *old = updated;
                }
                if shown == Some(id) {
                    let hidden = &mut self.detail.hidden;
                    hidden.retain(|id| !closed.contains(id));
                    let next = old
                        .panes
                        .iter()
                        .position(|pane| Some(pane.id) == selected)
                        .or_else(|| old.panes.iter().position(|pane| !hidden.contains(&pane.id)))
                        .or_else(|| (!old.panes.is_empty()).then_some(0));
                    if let Some(next) = next {
                        hidden.remove(&old.panes[next].id);
                        self.detail.select_pane(next);
                    }
                }
                closed_tabs.extend(closed.iter().map(|terminal| (id, *terminal)));
                true
            });
            group
                .reviews
                .retain(|review| review.session.is_none_or(|id| !forgotten.contains(&id)));
        }
        let kept = env.groups.get(self.group).and_then(|group| {
            let sessions = &group.sessions;
            sessions.iter().position(|session| session.id == shown)
        });
        for (session, terminal) in closed_tabs {
            self.creation.forget_shell(name, session, terminal);
        }
        for session in forgotten {
            self.creation
                .forget_session(name, session, &mut self.start_chat);
            self.forget_session_navigation(name, session);
        }
        if shown_closed {
            self.session = None;
            self.detail.reset_for_session();
            self.settle_selection();
        } else if shown.is_some() {
            self.session = kept;
        }
    }

    fn finish_close(&mut self, tx: &mut Tx) {
        if self.menu == Menu::Archive {
            self.menu = Menu::Closed;
            if self.chat_key().is_some() {
                tx.focus("chat-draft", false);
            }
        }
        self.archive = Sheet::default();
    }
}

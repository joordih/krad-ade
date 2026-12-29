use super::{Load, Model, Page};
use crate::{
    features::chat::{
        editing::{allows_edits, changed_files_after, Stage},
        start::{self, fork_from},
    },
    runtime::chat::feed::SharedChat,
};
use krad_domain::RewindScope;
use krad_protocol::AgentRef;
use rune::Tx;
use std::sync::Arc;

const FORK_NOT_SHOWN: &str = "Chat forked. Reload the workspace to see it.";

impl Model {
    fn open_chat(&self) -> Option<(AgentRef, Arc<SharedChat>)> {
        let key = self.chat_key()?;
        let chat = self.bridge.context_chat()?;
        (chat.tail.chat == key).then(|| (key, Arc::clone(chat)))
    }

    pub(crate) fn can_edit_chat(&self) -> bool {
        matches!(self.page, Page::Session | Page::Editor)
            && !self.bridge.read_only()
            && !self.creation.switching()
            && self.chat.editing.is_none()
    }

    pub(crate) fn can_fork_chat(&self) -> bool {
        matches!(self.page, Page::Session | Page::Editor)
            && !self.bridge.read_only()
            && self.can_create_chat()
            && self.tab_session().is_some_and(|session| {
                session.id.is_some()
                    && session.placement.is_none()
                    && !session.panes.iter().any(|pane| pane.cloud)
            })
    }

    pub(crate) fn edit_message(&mut self, index: usize, tx: &mut Tx) {
        let Some((_, chat)) = self.open_chat().filter(|(_, chat)| allows_edits(chat)) else {
            return;
        };
        let message = index
            .checked_sub(chat.tail.from)
            .and_then(|local| chat.tail.messages.get(local));
        if let Some(message) = message.filter(|_| self.can_edit_chat()) {
            self.chat.begin_edit(message, chat.tail.len, tx);
        }
    }

    pub(crate) fn resend(&mut self, scope: Option<RewindScope>) {
        let Some((key, chat)) = self.open_chat().filter(|(_, chat)| allows_edits(chat)) else {
            return;
        };
        let harness = chat.state.harness;
        let skills = self.skill_settings();
        let Some(editing) = &self.chat.editing else {
            return;
        };
        let Some(local) = editing.place(&chat) else {
            self.chat.editing = None;
            return;
        };
        let index = chat.tail.from + local;
        let text = self
            .chat
            .skill_message(Some(harness), &skills, editing.text());
        let Some(prompt) = editing.prompt(&text) else {
            return;
        };
        let asks_files = harness.restores_files() && changed_files_after(&chat, index);
        let stage = match scope {
            None if asks_files => Stage::AskingFiles,
            scope => {
                let scope = scope.unwrap_or(RewindScope::Conversation);
                if !self.bridge.rewind(key, index, prompt, scope) {
                    return;
                }
                Stage::Sent
            }
        };
        if let Some(editing) = &mut self.chat.editing {
            editing.stage = stage;
        }
    }

    pub(super) fn poll_message_edit(&mut self) -> bool {
        if self.chat.editing.is_none() {
            return false;
        }
        let Some((key, chat)) = self.open_chat() else {
            return false;
        };
        let refused = self.bridge.chat_problem(&key).is_some();
        self.chat.follow_edit(&chat, refused)
    }

    pub(crate) fn fork_chat(&mut self, index: usize, tx: &mut Tx) {
        if !self.can_fork_chat() || self.creation.pending() {
            return;
        }
        let Some((key, chat)) = self.open_chat() else {
            return;
        };
        let (Some(root), Some(session)) = (
            self.group().map(|group| group.root.clone()),
            self.tab_session().and_then(|session| session.id),
        ) else {
            return;
        };
        let Some(fork) = fork_from(&chat, index) else {
            return;
        };
        let workspace = key.environment.as_str().to_owned();
        let mut defaults = start::Model::default();
        defaults.follow_chat(chat.state.harness, chat.state.chosen_model.clone());
        self.bridge
            .sync_workspace_defaults(&workspace, &mut defaults);
        let (offers, _) = self.bridge.workspace_models(&workspace, defaults.harness);
        let choice = defaults.chat_choice(offers);
        self.creation.fork =
            self.bridge
                .fork_chat(workspace, root, session, (defaults.harness, choice), fork);
        self.creation.fork_source = Some(key);
        tx.request_poll();
    }

    pub(super) fn poll_fork(&mut self, tx: &mut Tx) -> bool {
        let polled = self.creation.fork.poll(tx);
        if !polled && !matches!(self.creation.fork, Load::Failed(_)) {
            return false;
        }
        let Some(source) = self.creation.fork_source.take() else {
            return polled;
        };
        let created = match std::mem::take(&mut self.creation.fork) {
            Load::Ready(created) => created,
            Load::Failed(message) => {
                self.bridge.report_chat(source, message);
                return true;
            }
            pending => {
                self.creation.fork = pending;
                self.creation.fork_source = Some(source);
                return polled;
            }
        };
        let watching = self.chat_key().as_ref() == Some(&source);
        let placed = created
            .session
            .and_then(|session| self.insert_tab(&created, session));
        let Some((_, pane)) = placed else {
            self.bridge.report_chat(source, FORK_NOT_SHOWN.into());
            return true;
        };
        if let Some((_, message)) = created.rejected {
            let fork = AgentRef {
                environment: created.data.name.clone(),
                terminal: created.id,
            };
            self.bridge.report_chat(fork, message);
        }
        if watching {
            self.detail.select_pane(pane);
            tx.focus(crate::features::chat::DRAFT, false);
            tx.request_poll();
        }
        true
    }
}

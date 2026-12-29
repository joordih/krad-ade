use super::super::{Bridge, Request};
use crate::{features::chat as chat_view, ui::Load};
use krad_domain::EnvironmentData;
use krad_protocol::AgentRef;
use krad_runtime::{ArchiveAction, ArchiveChange};
use std::sync::mpsc::{channel, Sender};

pub(in crate::runtime::bridge) struct Job {
    change: Box<ArchiveChange>,
    reply: Sender<Result<Box<EnvironmentData>, String>>,
}

impl Job {
    pub(in crate::runtime::bridge) fn run(
        self,
        client: &krad_client::InProcess,
        environments: &mut [EnvironmentData],
    ) {
        let result = client
            .handle()
            .change_archive(self.change)
            .wait_timeout(crate::runtime::bridge::workspace::WAIT)
            .map_err(|error| error.to_string())
            .and_then(std::convert::identity);
        if let Ok(data) = &result {
            if let Some(env) = environments.iter_mut().find(|e| e.name == data.name) {
                env.clone_from(data);
            }
        }
        let _ = self.reply.send(result);
    }
}

fn targets(change: &ArchiveChange) -> impl Iterator<Item = AgentRef> + '_ {
    let (panes, chat, linked) = match &change.action {
        ArchiveAction::Close {
            panes,
            chat,
            linked,
            ..
        } => (panes.as_slice(), *chat, linked.as_slice()),
        _ => (&[][..], None, &[][..]),
    };
    panes
        .iter()
        .filter(move |(id, _, _)| chat.is_none_or(|selected| selected == *id))
        .map(|(id, _, _)| id)
        .chain(linked)
        .map(|id| AgentRef {
            environment: change.environment.clone(),
            terminal: *id,
        })
}

impl Bridge {
    fn shown_draft<'a>(
        &'a self,
        key: &AgentRef,
        current: &'a chat_view::Model,
    ) -> Option<&'a chat_view::Model> {
        if self.active.as_ref() == Some(key) {
            Some(current)
        } else {
            self.drafts.get(key)
        }
    }

    pub(crate) fn is_sending(&self, key: &AgentRef, current: &chat_view::Model) -> bool {
        self.attaching(key) > 0
            || self
                .shown_draft(key, current)
                .is_some_and(|draft| draft.sending() || draft.voice.busy())
    }

    pub(crate) fn set_chats_aside(&mut self, chats: Vec<AgentRef>, current: &mut chat_view::Model) {
        for key in chats {
            let mut draft = if self.active.as_ref() == Some(&key) {
                std::mem::take(current)
            } else {
                self.drafts.remove(&key).unwrap_or_default()
            };
            self.forget_chats([key.clone()], current);
            if !draft.draft_text().is_empty() {
                draft.leave_live_page();
                self.drafts.insert(key, draft);
            }
        }
    }

    pub(crate) fn change_archive(
        &self,
        change: &ArchiveChange,
        current: &chat_view::Model,
    ) -> Load<Box<EnvironmentData>> {
        for key in targets(change) {
            let has_text = self
                .shown_draft(&key, current)
                .is_some_and(|draft| !draft.draft_text().is_empty());
            if has_text || self.is_sending(&key, current) {
                return Load::Failed("Send or clear unsent chat drafts first.".into());
            }
        }
        let (reply, receiver) = channel();
        let job = Job {
            change: Box::new(change.clone()),
            reply,
        };
        if !self.read_only()
            && self.connected()
            && self
                .link
                .as_ref()
                .is_some_and(|link| link.send.send(Request::Archive(Box::new(job))).is_ok())
        {
            Load::Pending(receiver)
        } else {
            Load::Failed("Runtime unavailable".into())
        }
    }

    pub(crate) fn forget_closed(&mut self, change: &ArchiveChange, current: &mut chat_view::Model) {
        self.forget_chats(targets(change), current);
    }

    pub(crate) fn forget_chats(
        &mut self,
        chats: impl IntoIterator<Item = AgentRef>,
        current: &mut chat_view::Model,
    ) {
        for key in chats {
            self.drafts.remove(&key);
            self.errors.remove(&key);
            self.attached.remove(&key);
            self.answering.remove(&key);
            if self.active.as_ref() == Some(&key) || self.saved_chat.as_ref() == Some(&key) {
                *current = chat_view::Model::default();
                self.active = None;
                self.saved_chat = None;
                self.summary = None;
                self.problem = None;
                self.reading.clear();
                self.composer.show(None);
                if let Some(link) = &self.link {
                    let _ = link.send.send(Request::Select(None));
                }
            }
        }
    }
}

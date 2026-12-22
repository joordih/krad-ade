use krad_chat::LiveSession;
use krad_domain::{AgentPreset, ChatEntry, ChatEvent};
use krad_protocol::EventKind;

use super::Chat;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(in crate::chats) enum ImportState {
    #[default]
    NotNeeded,
    ToImport,
    Importing,
    Done,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(in crate::chats) enum ImportRetry {
    #[default]
    Ready,
    Blocked,
}

impl Chat {
    pub(in crate::chats) fn can_start_import(&self) -> bool {
        self.import == ImportState::ToImport && self.import_retry == ImportRetry::Ready
    }

    pub(in crate::chats) fn is_importing(&self) -> bool {
        self.import == ImportState::Importing
    }

    pub(in crate::chats) fn holds_prompts(&self) -> bool {
        matches!(self.import, ImportState::ToImport | ImportState::Importing)
    }

    pub(in crate::chats) fn note_missing_transcript(&mut self) {
        if matches!(self.harness, AgentPreset::Acp(_))
            && matches!(self.session, LiveSession::Resume(_))
            && self.transcript.is_some()
        {
            self.import = ImportState::ToImport;
            self.import_retry = ImportRetry::Ready;
        }
    }

    pub(in crate::chats) fn allow_import_retry(&mut self) {
        if self.import == ImportState::ToImport {
            self.import_retry = ImportRetry::Ready;
        }
    }

    pub(in crate::chats) fn begin_import(&mut self) {
        self.import = ImportState::Importing;
        self.import_retry = ImportRetry::Ready;
        self.import_entries.clear();
        self.import_message_count = self.messages.len();
    }

    pub(in crate::chats) fn fail_import(&mut self, problem: String, outbox: &mut Vec<EventKind>) {
        self.import_entries.clear();
        if self.import == ImportState::Importing {
            self.import = ImportState::ToImport;
        }
        self.import_retry = ImportRetry::Blocked;
        self.problem = Some(problem);
        self.retire_live();
        if self.messages.len() > self.import_message_count {
            self.cut(self.import_message_count, outbox);
        }
    }

    pub(in crate::chats) fn finish_import(&mut self, outbox: &mut Vec<EventKind>) {
        if !self.import_entries.is_empty() {
            self.fold(&ChatEntry::Event(ChatEvent::Done), outbox);
        }
        let entries = std::mem::take(&mut self.import_entries);
        if let Some(transcript) = &self.transcript {
            if let Err(error) = transcript.replace(&entries) {
                tracing::warn!(%error, "the imported transcript could not be written");
            }
        }
        self.import = ImportState::Done;
        self.import_retry = ImportRetry::Ready;
        self.problem = None;
    }
}

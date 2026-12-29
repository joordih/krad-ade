use krad_chat::LiveSession;
use krad_domain::{AgentPreset, ChatEntry, ChatEvent};
use krad_protocol::EventKind;

use super::Chat;

const WRITE_IMPORT_FAILED: &str = "the imported transcript could not be written";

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
        let was_importing = self.import == ImportState::Importing;
        self.import_retry = ImportRetry::Blocked;
        self.problem = Some(problem);
        self.resolve_pending_answers(outbox);
        self.import_entries.clear();
        if was_importing {
            self.import = ImportState::ToImport;
        }
        self.retire_live(outbox);
        if self.messages.len() > self.import_message_count {
            self.cut(self.import_message_count, outbox);
        }
    }

    pub(in crate::chats) fn retry_import(&mut self, outbox: &mut Vec<EventKind>) {
        self.resolve_pending_answers(outbox);
        self.import_entries.clear();
        self.import = ImportState::ToImport;
        self.import_retry = ImportRetry::Ready;
        self.retire_live(outbox);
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
                let problem = format!("{WRITE_IMPORT_FAILED}: {error}");
                self.fail_import(problem, outbox);
                return;
            }
        }
        self.import = ImportState::Done;
        self.import_retry = ImportRetry::Ready;
        self.problem = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chats::{ChatBrief, ChatPlace, ChatStart, Retired};
    use krad_domain::{EnvironmentName, Host, Prompt, TerminalId};
    use krad_protocol::AgentRef;
    use krad_store::AcpTranscripts;
    use std::sync::Arc;

    type TestResult = Result<(), Box<dyn std::error::Error>>;

    fn acp_chat() -> Result<Chat, Box<dyn std::error::Error>> {
        let agent: krad_domain::AcpAgentId = "fake".parse()?;
        let resume: krad_domain::ResumeId = "sess_1".parse()?;
        Ok(Chat::new(
            AgentRef {
                environment: EnvironmentName::new("main".to_owned()),
                terminal: TerminalId(1),
            },
            ChatStart {
                harness: AgentPreset::Acp(agent),
                brief: ChatBrief::default(),
                prepared: None,
                session: LiveSession::Resume(resume),
                messages: Vec::new(),
                queued: vec![Prompt::from("queued")],
                notices: Vec::new(),
            },
            ChatPlace {
                host: Host::Local,
                root: None,
                link: krad_host::HostLink::Local,
                cloud: None,
            },
            Arc::new(Retired::default()),
        ))
    }

    #[test]
    fn failed_import_write_keeps_import_retryable_and_blocks_incomplete_appends() -> TestResult {
        let dir = std::env::temp_dir().join(format!(
            "krad-import-fail-write-{}-{}",
            std::process::id(),
            krad_domain::new_uuid()
        ));
        let file = dir.join("chat.jsonl");
        std::fs::create_dir_all(file.join("blocker"))?;
        let transcripts = AcpTranscripts::spawn().ok_or("no transcript writer")?;
        let mut chat = acp_chat()?;
        chat.transcript = transcripts.transcript(file.clone());
        chat.note_missing_transcript();
        assert!(chat.can_start_import());
        chat.begin_import();
        let mut outbox = Vec::new();
        chat.fold(
            &ChatEntry::User {
                text: "Imported".to_owned(),
                preset: chat.harness,
                model: None,
                images: Vec::new(),
            },
            &mut outbox,
        );
        assert_eq!(chat.messages.len(), 2);
        chat.finish_import(&mut outbox);
        assert_eq!(chat.import, ImportState::ToImport);
        assert_eq!(chat.import_retry, ImportRetry::Blocked);
        assert!(chat.holds_prompts());
        assert_eq!(chat.outbox.len(), 1);
        assert!(chat
            .problem
            .as_deref()
            .is_some_and(|p| p.contains(WRITE_IMPORT_FAILED)));
        assert_eq!(chat.messages.len(), 0);
        chat.fold(
            &ChatEntry::Event(ChatEvent::TextDelta("Should not append".to_owned())),
            &mut outbox,
        );
        assert!(!file.join("chat.jsonl").exists());
        assert_eq!(chat.import_entries.len(), 0);
        std::fs::remove_dir_all(&dir).ok();
        Ok(())
    }

    #[test]
    fn missing_transcript_without_writer_still_imports_and_shows_history() -> TestResult {
        let mut chat = acp_chat()?;
        assert!(chat.transcript.is_none());
        chat.note_missing_transcript();
        assert!(chat.can_start_import());
        chat.begin_import();
        let mut outbox = Vec::new();
        chat.fold(
            &ChatEntry::User {
                text: "Imported".to_owned(),
                preset: chat.harness,
                model: None,
                images: Vec::new(),
            },
            &mut outbox,
        );
        chat.finish_import(&mut outbox);
        assert_eq!(chat.import, ImportState::Done);
        assert!(!chat.holds_prompts());
        assert!(chat.problem.is_none());
        assert_eq!(chat.messages.len(), 2);
        assert_eq!(chat.messages[0].text, "Imported");
        Ok(())
    }

    #[test]
    fn retry_import_rolls_back_staged_entries_and_stays_retryable() -> TestResult {
        let mut chat = acp_chat()?;
        chat.note_missing_transcript();
        chat.begin_import();
        let mut outbox = Vec::new();
        chat.fold(
            &ChatEntry::User {
                text: "Staged".to_owned(),
                preset: chat.harness,
                model: None,
                images: Vec::new(),
            },
            &mut outbox,
        );
        assert_eq!(chat.messages.len(), 2);
        assert_ne!(chat.import_entries.len(), 0);
        chat.retry_import(&mut outbox);
        assert_eq!(chat.import, ImportState::ToImport);
        assert_eq!(chat.import_retry, ImportRetry::Ready);
        assert!(chat.can_start_import());
        assert_eq!(chat.import_entries.len(), 0);
        assert_eq!(chat.messages.len(), 0);
        assert_eq!(chat.outbox.len(), 1);
        Ok(())
    }
}

use krad_domain::{
    AgentPreset, ChatMessage, EnvironmentData, NodeKind, ResumeId, Session, TerminalNode,
};
use krad_host::HostLink;
use std::{
    io,
    path::{Path, PathBuf},
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Transcript {
    Acp(PathBuf),
    Claude(ResumeId),
    Gateway { root: PathBuf, resume: ResumeId },
}

impl Transcript {
    pub(super) fn for_pane(
        data: &EnvironmentData,
        session: &Session,
        node: &TerminalNode,
        root: &Path,
    ) -> Option<Self> {
        if node.kind != NodeKind::Chat {
            return None;
        }
        let harness = node.harness?;
        if matches!(harness, AgentPreset::Acp(_)) {
            return krad_store::acp_transcript_file(&data.name, node.id).map(Self::Acp);
        }
        if !data.host.is_local()
            || node.cloud.is_some()
            || session.cloud.is_some()
            || node.group != session.group
            || !root.is_absolute()
            || krad_domain::parse_wsl_path(root).is_some()
        {
            return None;
        }
        let resume = node.resume.clone()?;
        match harness {
            AgentPreset::ClaudeCode => Some(Self::Claude(resume)),
            AgentPreset::Gateway => Some(Self::Gateway {
                root: root.to_owned(),
                resume,
            }),
            _ => None,
        }
    }

    pub(crate) fn read(&self) -> Result<TranscriptPage, String> {
        let home = std::env::home_dir().unwrap_or_default();
        let sessions = krad_store::gateway_sessions_dir().unwrap_or_default();
        self.read_in(&home, &sessions)
            .map_err(|error| error.to_string())
    }

    fn read_in(&self, home: &Path, sessions: &Path) -> io::Result<TranscriptPage> {
        let history = match self {
            Self::Acp(path) => LocalHistory::acp(path.clone()),
            Self::Claude(resume) if home.is_absolute() => {
                let Some(file) =
                    krad_chat::claude_conversation_file(&HostLink::Local, home, resume)
                else {
                    return Ok(TranscriptPage::default());
                };
                LocalHistory::claude(file)
            }
            Self::Gateway { root, resume } if sessions.is_absolute() => {
                LocalHistory::gateway(sessions, root, resume)
            }
            _ => return Ok(TranscriptPage::default()),
        };
        match TranscriptPage::load(history, &[]) {
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(TranscriptPage::default()),
            result => result,
        }
    }
}

use krad_chat::LocalHistory;
use std::sync::Arc;

#[derive(Default, Clone)]
pub(crate) struct TranscriptPage {
    pub(crate) messages: Arc<[Arc<ChatMessage>]>,
    before: Option<LocalHistory>,
}

impl TranscriptPage {
    fn load(history: LocalHistory, later: &[Arc<ChatMessage>]) -> io::Result<Self> {
        let (mut messages, before) = history.previous(crate::features::chat::PAGE_SIZE / 2)?;
        if let Some(last) = messages.last_mut().filter(|_| !later.is_empty()) {
            last.running = false;
        }
        let messages = messages
            .into_iter()
            .map(Arc::new)
            .chain(later.iter().cloned())
            .collect();
        Ok(Self { messages, before })
    }

    pub(crate) fn has_more(&self) -> bool {
        self.before.is_some()
    }

    pub(crate) fn previous_batch(self) -> Result<Option<Self>, String> {
        self.before
            .map(|cursor| Self::load(cursor, &[]))
            .transpose()
            .map_err(|error| error.to_string())
    }

    pub(crate) fn earlier(self) -> Result<Self, String> {
        let Some(history) = self.before else {
            return Ok(self);
        };
        Self::load(history, &self.messages).map_err(|error| error.to_string())
    }
}

#[cfg(test)]
#[path = "../../../tests/flows/profile_transcript.rs"]
mod tests;

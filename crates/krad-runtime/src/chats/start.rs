use krad_chat::LiveSession;
use krad_domain::{AgentPreset, ChatMessage, CloudPlacement, Host, Prompt};
use krad_host::HostLink;
use std::path::PathBuf;

use super::brief::{ChatBrief, PreparedLaunch};

#[derive(Clone, Debug)]
pub struct ChatPlace {
    pub host: Host,
    pub link: HostLink,
    pub root: Option<PathBuf>,
    pub cloud: Option<CloudPlacement>,
}

pub struct ChatStart {
    pub harness: AgentPreset,
    pub brief: ChatBrief,
    pub prepared: Option<PreparedLaunch>,
    pub session: LiveSession,
    pub messages: Vec<ChatMessage>,
    pub queued: Vec<Prompt>,
    pub notices: Vec<String>,
}

impl std::fmt::Debug for ChatStart {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("ChatStart")
            .field("harness", &self.harness)
            .field("brief", &self.brief)
            .finish_non_exhaustive()
    }
}

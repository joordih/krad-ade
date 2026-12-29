use krad_domain::GatewayAccess;
use std::sync::Arc;

use crate::harness::acp::{spawn_acp, AcpConfig};
use crate::harness::claude::chat::spawn_claude;
use crate::harness::codex::spawn_codex;
use crate::harness::engine::{spawn_engine, EngineConfig};
use crate::harness::opencode::{spawn_opencode, OpencodeServer};
use crate::live::control::LiveEvent;
use crate::live::error::ChatError;
use crate::live::{LiveChat, LiveConfig, LiveHarness, LiveSession};

#[derive(Clone)]
pub enum ChatBackend {
    Claude(LiveConfig),
    Codex(LiveConfig),
    Opencode(Arc<OpencodeServer>, LiveConfig),
    Gateway(GatewayAccess, EngineConfig),
    Acp(Box<AcpConfig>),
}

/// # Errors
///
/// Fails when the harness cannot be started.
pub fn start_chat(
    backend: ChatBackend,
    session: &LiveSession,
    sink: impl FnMut(LiveEvent) + Send + 'static,
) -> Result<LiveChat, ChatError> {
    let harness: Box<dyn LiveHarness> = match backend {
        ChatBackend::Claude(config) => Box::new(spawn_claude(&config, session, sink)?),
        ChatBackend::Codex(config) => Box::new(spawn_codex(config, session, sink)),
        ChatBackend::Opencode(server, config) => {
            Box::new(spawn_opencode(server, config, session, sink))
        }
        ChatBackend::Gateway(access, config) => {
            Box::new(spawn_engine(access, config, session, sink))
        }
        ChatBackend::Acp(config) => Box::new(spawn_acp(*config, session, sink)),
    };
    Ok(LiveChat::new(harness))
}

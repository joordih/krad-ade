pub(crate) mod control;
pub(crate) mod error;
pub(crate) mod exit;
pub(crate) mod refused;
pub(crate) mod rewind;

use krad_domain::{
    AcpAuthMethodId, AcpConfigOptionId, AcpConfigValue, AcpModeId, Effort, GatewayAccess, ModelId,
    PermissionMode, Prompt, UsageBudget,
};
use std::fmt;
use std::io::{BufRead, BufReader, Read};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use crate::harness::acp::{spawn_acp, AcpConfig};
use crate::harness::claude::chat::spawn_claude;
use crate::harness::claude::message::SlashCommand;
use crate::harness::codex::spawn_codex;
use crate::harness::engine::{spawn_engine, EngineConfig};
use crate::harness::opencode::{spawn_opencode, OpencodeServer};
use crate::live::control::{AskAnswer, LiveEvent, ToolAsk};
use crate::live::error::ChatError;
use crate::live::rewind::RewindRequest;
use crate::transport::process::Runner;
pub(crate) use krad_domain::new_uuid;
pub use krad_domain::{new_session_id, LiveSession};

const STDERR_TAIL_CHARS: usize = 600;
const DROP_SHUTDOWN_WAIT: Duration = Duration::from_secs(1);
#[derive(Clone, Default, PartialEq, Eq)]
pub struct BusVars(pub Vec<(String, String)>);

impl fmt::Debug for BusVars {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_list()
            .entries(self.0.iter().map(|(name, _)| name))
            .finish()
    }
}

#[derive(Clone, Debug)]
pub struct LiveConfig {
    pub runner: Runner,
    pub model: Option<ModelId>,
    pub cwd: PathBuf,
    pub system_prompt: Option<String>,
    pub effort: Option<Effort>,
    pub permission_mode: Option<PermissionMode>,
    pub bus_vars: BusVars,
    pub tools_cli: Option<&'static str>,
    pub usage_budget: Arc<UsageBudget>,
}

#[derive(Debug)]
pub(crate) enum Order {
    Send(Prompt),
    Interrupt,
    Model(ModelId),
    Effort(Effort),
    Mode(PermissionMode),
    Answer(Box<ToolAsk>, AskAnswer),
    Rewind(RewindRequest),
    Acp(AcpOrder),
}

#[derive(Debug)]
pub(crate) enum AcpOrder {
    Mode(AcpModeId),
    Option(AcpConfigOptionId, AcpConfigValue),
    SignIn(AcpAuthMethodId),
    Title { title: String, request: u64 },
}

pub(crate) trait LiveHarness: Send {
    fn order(&self, order: Order);

    fn is_alive(&self) -> bool;

    fn stop(&self) {}

    fn deferred_cleanup(&self) -> bool {
        false
    }

    fn wait_stopped(&self, _deadline: Instant) {}

    fn kill(&self) {}

    fn shutdown(&self, deadline: Instant) {
        self.stop();
        self.wait_stopped(deadline);
        self.kill();
    }

    fn run(&self, command: &SlashCommand) {
        match command {
            SlashCommand::Model(model) => self.order(Order::Model(model.clone())),
            SlashCommand::Effort(effort) => self.order(Order::Effort(*effort)),
            SlashCommand::Thinking(_) => {}
        }
    }
}

pub struct LiveChat {
    harness: Box<dyn LiveHarness>,
    finished: AtomicBool,
}

impl LiveChat {
    pub fn answer(&self, ask: &ToolAsk, answer: &AskAnswer) {
        self.harness
            .order(Order::Answer(Box::new(ask.clone()), answer.clone()));
    }

    pub fn interrupt(&self) {
        self.harness.order(Order::Interrupt);
    }

    pub fn set_model(&self, model: &ModelId) {
        self.harness.order(Order::Model(model.clone()));
    }

    pub fn set_permission_mode(&self, mode: PermissionMode) {
        self.harness.order(Order::Mode(mode));
    }

    pub fn set_acp_mode(&self, mode: AcpModeId) {
        self.harness.order(Order::Acp(AcpOrder::Mode(mode)));
    }

    pub fn set_acp_option(&self, option: AcpConfigOptionId, value: AcpConfigValue) {
        self.harness
            .order(Order::Acp(AcpOrder::Option(option, value)));
    }

    pub fn sign_in(&self, method: AcpAuthMethodId) {
        self.harness.order(Order::Acp(AcpOrder::SignIn(method)));
    }

    pub fn set_acp_title(&self, title: String, request: u64) {
        self.harness
            .order(Order::Acp(AcpOrder::Title { title, request }));
    }

    pub fn run(&self, command: &SlashCommand) {
        self.harness.run(command);
    }

    pub fn send(&self, prompt: impl Into<Prompt>) {
        self.harness.order(Order::Send(prompt.into()));
    }

    pub fn rewind(&self, request: RewindRequest) {
        self.harness.order(Order::Rewind(request));
    }

    #[must_use]
    pub fn is_alive(&self) -> bool {
        self.harness.is_alive()
    }

    pub fn stop(&self) {
        self.harness.stop();
    }

    pub fn retire(self) -> Option<Self> {
        self.harness.stop();
        if self.harness.deferred_cleanup() {
            Some(self)
        } else {
            self.finished.store(true, Ordering::SeqCst);
            None
        }
    }

    pub fn wait_stopped(&self, deadline: Instant) {
        self.harness.wait_stopped(deadline);
    }

    pub fn kill(&self) {
        if !self.finished.swap(true, Ordering::SeqCst) {
            self.harness.kill();
        }
    }

    pub fn shutdown(&self, deadline: Instant) {
        if !self.finished.swap(true, Ordering::SeqCst) {
            self.harness.shutdown(deadline);
        }
    }
}

impl Drop for LiveChat {
    fn drop(&mut self) {
        if !self.finished.swap(true, Ordering::SeqCst) {
            self.harness.shutdown(Instant::now() + DROP_SHUTDOWN_WAIT);
        }
    }
}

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
    Ok(LiveChat {
        harness,
        finished: AtomicBool::new(false),
    })
}

pub(crate) fn keep_stderr_tail(stderr: impl Read, tail: &Mutex<String>) {
    for line in BufReader::new(stderr).lines() {
        let Ok(line) = line else { break };
        let mut tail = tail.lock().unwrap_or_else(PoisonError::into_inner);
        tail.push_str(&line);
        tail.push('\n');
        trim_to_tail(&mut tail, STDERR_TAIL_CHARS);
    }
}

fn trim_to_tail(text: &mut String, chars: usize) {
    if let Some((cut, _)) = text.char_indices().rev().nth(chars) {
        text.drain(..cut);
    }
}

#[cfg(test)]
mod tests;

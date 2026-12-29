mod asks;
mod choices;
pub(crate) mod one_off;
mod opening;
mod output;
mod process;
mod prompt;
mod servers;
mod translate;
mod trusted;
mod worker;

pub use krad_domain::AcpWanted;
use krad_domain::{
    AcpAgentStart, AcpAuthStatus, AcpModeId, AcpModelId, ChatEvent, McpServerStart, PermissionMode,
};
use krad_host::HostLink;
use std::io;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};
use thiserror::Error;
use tracing::debug;

use crate::harness::acp::client_side::{ClientSide, FileWritten, OpenBuffers};
use crate::harness::acp::connection::{
    AcpClient, AcpConnection, AcpError, AgentRequest, Pending, SessionState,
};
use crate::harness::acp::elicitation::ElicitationMode;
use crate::harness::acp::paths::AgentPaths;
use crate::harness::acp::prompt::PromptResponse;
use crate::harness::acp::rpc::EmptyResponse;
use crate::harness::acp::setup::SetConfigOptionResponse;
use crate::live::control::LiveEvent;
use crate::live::{BusVars, LiveHarness, LiveSession, Order};
use crate::transport::process::Runner;
use agent_client_protocol_schema::v1::{
    AuthStatusUpdateNotification, CancelRequestNotification, CompleteElicitationNotification,
    ElicitationScope, SessionNotification, SetSessionModeResponse,
};
use process::AgentProcess;
pub use servers::{acp_agent_env, MissingSecret, Variables};
use worker::Worker;

#[derive(Clone)]
pub struct AcpConfig {
    pub runner: Runner,
    pub agent: AcpAgentStart,
    pub cwd: PathBuf,
    pub mcp: Vec<McpServerStart>,
    pub bus_vars: BusVars,
    pub buffers: Arc<dyn OpenBuffers>,
    pub model: Option<AcpModelId>,
    pub wanted: AcpWanted,
    pub permission: Option<PermissionMode>,
    pub system_prompt: Option<String>,
    pub trusted_commands: Vec<String>,
    pub import_history: bool,
}

#[derive(Debug, Error)]
enum Unstarted {
    #[error(transparent)]
    Secret(#[from] MissingSecret),
    #[error("cannot run {agent}: {error}")]
    Io { agent: String, error: io::Error },
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
struct Ticket(u64);

impl Ticket {
    const fn next(self) -> Self {
        Self(self.0 + 1)
    }
}

#[derive(Debug)]
enum Answered {
    Prompted(Result<PromptResponse, AcpError>),
    ModeSet(Ticket, AcpModeId, Result<SetSessionModeResponse, AcpError>),
    ModelSet(Ticket, AcpModelId, Result<EmptyResponse, AcpError>),
    Configured(Ticket, Result<SetConfigOptionResponse, AcpError>),
    AuthStatus(Result<AcpAuthStatus, AcpError>),
}

#[derive(Debug)]
enum Inbound {
    Order(Order),
    Update(Box<SessionNotification>),
    Asked(AgentRequest),
    CancelRequest(CancelRequestNotification),
    AuthStatus(AcpAuthStatus),
    ElicitationComplete(String),
    Written(FileWritten),
    Answered(Answered),
    TitleSet {
        request: u64,
        outcome: Result<String, String>,
    },
    Loaded,
    Closed,
    Stop,
}

struct Forward {
    inbound: Sender<Inbound>,
}

impl Forward {
    fn send(&self, inbound: Inbound) {
        if self.inbound.send(inbound).is_err() {
            debug!("the ACP chat ended before a message from its agent");
        }
    }
}

const STOP_FALLBACK_WAIT: Duration = Duration::from_secs(2);
const STOP_POLL: Duration = Duration::from_millis(20);

impl AcpClient for Forward {
    fn session_update(&mut self, notification: SessionNotification) {
        self.send(Inbound::Update(Box::new(notification)));
    }

    fn request(&mut self, request: AgentRequest, session: SessionState) {
        match request {
            AgentRequest::Elicitation(asked, responder) if asked.mode == ElicitationMode::Url => {
                self.send(Inbound::Asked(AgentRequest::Elicitation(asked, responder)));
            }
            AgentRequest::Elicitation(asked, responder) => match &asked.scope {
                ElicitationScope::Request(_) => {
                    responder.reply(&crate::harness::acp::elicitation::cancelled());
                }
                ElicitationScope::Session(_) if session == SessionState::Unopened => {
                    responder.reply(&crate::harness::acp::elicitation::cancelled());
                }
                ElicitationScope::Session(_) => {
                    self.send(Inbound::Asked(AgentRequest::Elicitation(asked, responder)));
                }
                _ => responder.reply(&crate::harness::acp::elicitation::cancelled()),
            },
            request => self.send(Inbound::Asked(request)),
        }
    }

    fn cancel_request(&mut self, notification: CancelRequestNotification) {
        self.send(Inbound::CancelRequest(notification));
    }

    fn auth_status_update(&mut self, status: AuthStatusUpdateNotification) {
        self.send(Inbound::AuthStatus(crate::harness::acp::auth::update(
            &status,
        )));
    }

    fn elicitation_completed(&mut self, notification: CompleteElicitationNotification) {
        self.send(Inbound::ElicitationComplete(
            notification.elicitation_id.0.to_string(),
        ));
    }

    fn replay_ended(&mut self) {
        self.send(Inbound::Loaded);
    }

    fn closed(&mut self) {
        self.send(Inbound::Closed);
    }
}

fn settle_later<R, F>(pending: Pending<R>, inbound: &Sender<Inbound>, answered: F)
where
    R: serde::de::DeserializeOwned + 'static,
    F: FnOnce(Result<R, AcpError>) -> Answered + Send + 'static,
{
    let inbound = inbound.clone();
    thread::spawn(move || {
        if inbound
            .send(Inbound::Answered(answered(pending.wait())))
            .is_err()
        {
            debug!("the ACP chat ended before its agent answered");
        }
    });
}

#[derive(Clone, Debug)]
struct Launch {
    runner: Runner,
    paths: AgentPaths,
    agent: String,
    mcp: Vec<McpServerStart>,
    model: Option<AcpModelId>,
    wanted: AcpWanted,
    permission: Option<PermissionMode>,
    instructions: Option<String>,
    trusted: Vec<String>,
    import_history: bool,
}

struct Serving {
    host: HostLink,
    buffers: Arc<dyn OpenBuffers>,
}

impl Serving {
    fn client_side(self, paths: AgentPaths, inbound: &Sender<Inbound>) -> ClientSide {
        let (written, files) = channel();
        let inbound = inbound.clone();
        thread::spawn(move || forward_written(&files, &inbound));
        ClientSide::new(self.host, paths, self.buffers, written)
    }
}

fn forward_written(files: &Receiver<FileWritten>, inbound: &Sender<Inbound>) {
    for written in files {
        if inbound.send(Inbound::Written(written)).is_err() {
            debug!("the ACP chat ended before a file its agent wrote");
            return;
        }
    }
}

pub(crate) struct AcpChat {
    orders: Sender<Inbound>,
    running: Arc<AtomicBool>,
    stopped: AtomicBool,
    process: Arc<AgentProcess>,
}

impl LiveHarness for AcpChat {
    fn order(&self, order: Order) {
        if self.orders.send(Inbound::Order(order)).is_err() {
            debug!("an order came after the ACP chat ended");
        }
    }

    fn is_alive(&self) -> bool {
        self.running.load(Ordering::SeqCst)
    }

    fn stop(&self) {
        if self.stopped.swap(true, Ordering::SeqCst) {
            return;
        }
        if self.orders.send(Inbound::Stop).is_err() {
            debug!("the ACP chat had already ended");
            return;
        }
        let process = Arc::clone(&self.process);
        let running = Arc::clone(&self.running);
        thread::spawn(move || {
            let deadline = Instant::now() + STOP_FALLBACK_WAIT;
            while running.load(Ordering::SeqCst) && Instant::now() < deadline {
                thread::sleep(STOP_POLL);
            }
            if running.load(Ordering::SeqCst) {
                process.stop();
            }
        });
    }

    fn deferred_cleanup(&self) -> bool {
        true
    }

    fn wait_stopped(&self, deadline: Instant) {
        while self.running.load(Ordering::SeqCst) && Instant::now() < deadline {
            thread::sleep(STOP_POLL);
        }
    }

    fn kill(&self) {
        self.process.stop();
    }
}

impl Drop for AcpChat {
    fn drop(&mut self) {
        if !self.stopped.load(Ordering::SeqCst) {
            self.stop();
            self.process.stop();
        }
    }
}

fn connect(
    config: &AcpConfig,
    process: &AgentProcess,
    forward: Forward,
) -> Result<AcpConnection, Unstarted> {
    let mut env = acp_agent_env(&config.agent, Variables::from(&config.runner))?;
    env.extend(config.bus_vars.0.iter().cloned());
    let pipes = process
        .launch(&config.runner, &config.cwd, &config.agent.agent.args, &env)
        .map_err(|error| Unstarted::Io {
            agent: config.agent.agent.display_name(),
            error,
        })?;
    Ok(AcpConnection::start_lines(
        pipes.stdout,
        pipes.stdin,
        forward,
    ))
}

pub(crate) fn spawn_acp(
    config: AcpConfig,
    session: &LiveSession,
    sink: impl FnMut(LiveEvent) + Send + 'static,
) -> AcpChat {
    let launch = Launch {
        paths: AgentPaths::of(&config.runner, &config.cwd),
        runner: config.runner.clone(),
        agent: config.agent.agent.display_name(),
        mcp: config.mcp.clone(),
        model: config.model.clone(),
        wanted: config.wanted.clone(),
        permission: config.permission,
        instructions: config.system_prompt.clone(),
        trusted: config.trusted_commands.clone(),
        import_history: config.import_history,
    };
    let serving = Serving {
        host: config.runner.link(),
        buffers: Arc::clone(&config.buffers),
    };
    let process = Arc::new(AgentProcess::default());
    let launching = Arc::clone(&process);
    spawn_worker(launch, serving, session, sink, process, move |forward| {
        connect(&config, &launching, forward)
    })
}

fn spawn_worker<S, C>(
    launch: Launch,
    serving: Serving,
    session: &LiveSession,
    mut sink: S,
    process: Arc<AgentProcess>,
    connect: C,
) -> AcpChat
where
    S: FnMut(LiveEvent) + Send + 'static,
    C: FnOnce(Forward) -> Result<AcpConnection, Unstarted> + Send + 'static,
{
    let (orders, inbox) = channel();
    let inbox = Arc::new(Mutex::new(inbox));
    let running = Arc::new(AtomicBool::new(true));
    let alive = Arc::clone(&running);
    let chat_running = Arc::clone(&running);
    let inbound = orders.clone();
    let session = session.clone();
    let working = Arc::clone(&process);
    thread::spawn(move || {
        let forward = Forward {
            inbound: inbound.clone(),
        };
        match connect(forward) {
            Ok(connection) => {
                let client_side = serving.client_side(launch.paths.clone(), &inbound);
                Worker::new(
                    launch,
                    connection,
                    client_side,
                    (inbound, Arc::clone(&inbox)),
                    working,
                    running,
                    sink,
                )
                .run(&session);
            }
            Err(error) => sink(LiveEvent::Chat(ChatEvent::Error(error.to_string()))),
        }
        alive.store(false, Ordering::SeqCst);
    });
    AcpChat {
        orders,
        running: chat_running,
        stopped: AtomicBool::new(false),
        process,
    }
}

#[cfg(test)]
mod tests;

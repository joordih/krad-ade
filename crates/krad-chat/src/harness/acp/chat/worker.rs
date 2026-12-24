mod asking;
mod child_log;
mod child_updates;
mod children;
mod choosing;
mod closing;
mod importing;
mod opening;
mod pending;
mod planning;
mod rewinding;
mod starting;
mod titling;
mod turns;
mod updates;
mod watching;

use krad_domain::{ChatEvent, PermissionMode, Prompt, RewindId};
use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};
use tracing::{debug, info};

use pending::Pending;

use super::asks::Asks;
use super::choices::Choices;
use super::opening::{opening_for, Opening};
use super::process::AgentProcess;
use super::translate::Translator;
use super::{AcpWanted, Inbound, Launch, Ticket};
use agent_client_protocol_schema::v1::{AuthMethod, SessionId};

use crate::harness::acp::client_side::ClientSide;
use crate::harness::acp::connection::{AcpConnection, AcpError};
use crate::harness::acp::secrets::Redacted;
use crate::harness::acp::setup::AgentCapabilities;
use crate::live::control::LiveEvent;
use crate::live::LiveSession;
use children::Children;
use choosing::{ModelWish, WantedModel};
use planning::Planning;
use watching::{Watched, TERMINAL_REFRESH};

pub(super) const SIGN_IN_TIMEOUT: Duration = Duration::from_mins(10);
pub(super) const LINK_WAIT_TIMEOUT: Duration = Duration::from_mins(30);
const OUTBOX_FLUSH_TIMEOUT: Duration = Duration::from_millis(250);
const STOPPED_TEXT: &str = "the agent stopped";
const NO_SIGN_IN_TEXT: &str = "the agent asks to sign in but offers no way to";
const SIGN_IN_FAILED_TEXT: &str = "sign-in failed";
const CHOICE_REFUSED_TEXT: &str = "the agent did not take the change";
const LIST_SEPARATOR: &str = ", ";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Flow {
    Go,
    Stop,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Author {
    User,
    App,
}

struct Queued {
    prompt: Prompt,
    author: Author,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum Replay {
    #[default]
    None,
    Quiet,
    Importing,
}

impl Replay {
    pub(super) const fn active(self) -> bool {
        !matches!(self, Self::None)
    }

    pub(super) const fn importing(self) -> bool {
        matches!(self, Self::Importing)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum SessionOpen {
    #[default]
    Closed,
    Open,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum PromptPrefix {
    #[default]
    Done,
    Pending,
}

pub(super) struct Worker<S> {
    sink: S,
    launch: Launch,
    connection: AcpConnection,
    client_side: ClientSide,
    inbound: Sender<Inbound>,
    inbox: Arc<Mutex<Receiver<Inbound>>>,
    process: Arc<AgentProcess>,
    running: Arc<AtomicBool>,
    watched: Vec<Watched>,
    refreshed: Instant,
    capabilities: AgentCapabilities,
    methods: Vec<Redacted<AuthMethod>>,
    session: Option<SessionId>,
    signing_in: Option<Opening>,
    opening: Option<Opening>,
    prepared_opening: Option<SessionId>,
    deferred: VecDeque<Inbound>,
    choices: Choices,
    translator: Translator,
    children: Children,
    asks: Asks,
    queue: VecDeque<Queued>,
    prompting: usize,
    replay: Replay,
    pending_user: Option<(Option<agent_client_protocol_schema::v1::MessageId>, String)>,
    wanted_model: Option<WantedModel>,
    wanted: AcpWanted,
    wanted_permission: Option<PermissionMode>,
    confirmed: Choices,
    pending: Pending,
    settling: Vec<Ticket>,
    planning: Planning,
    last_message: Option<RewindId>,
    prompts: usize,
    prefix: PromptPrefix,
    gone: bool,
    stop_requested: bool,
    session_open: SessionOpen,
    reopened: bool,
}

impl<S: FnMut(LiveEvent)> Worker<S> {
    pub(super) fn new(
        launch: Launch,
        connection: AcpConnection,
        client_side: ClientSide,
        (inbound, inbox): (Sender<Inbound>, Arc<Mutex<Receiver<Inbound>>>),
        process: Arc<AgentProcess>,
        running: Arc<AtomicBool>,
        sink: S,
    ) -> Self {
        let translator = Translator::new(launch.paths.clone());
        let wanted_model = launch.model.clone().map(|id| WantedModel {
            id,
            wish: ModelWish::Preferred,
        });
        let wanted = launch.wanted.clone();
        let wanted_permission = launch.permission;
        Self {
            sink,
            launch,
            connection,
            client_side,
            inbound,
            inbox,
            process,
            running,
            watched: Vec::new(),
            refreshed: Instant::now(),
            capabilities: AgentCapabilities::default(),
            methods: Vec::new(),
            session: None,
            signing_in: None,
            opening: None,
            prepared_opening: None,
            deferred: VecDeque::new(),
            choices: Choices::default(),
            translator,
            children: Children::default(),
            asks: Asks::default(),
            queue: VecDeque::new(),
            prompting: 0,
            replay: Replay::None,
            pending_user: None,
            wanted_model,
            wanted,
            wanted_permission,
            confirmed: Choices::default(),
            pending: Pending::default(),
            settling: Vec::new(),
            planning: Planning::default(),
            last_message: None,
            prompts: 0,
            prefix: PromptPrefix::Done,
            gone: false,
            stop_requested: false,
            session_open: SessionOpen::Closed,
            reopened: false,
        }
    }

    fn emit(&mut self, event: ChatEvent) {
        (self.sink)(LiveEvent::Chat(event));
    }

    fn notice(&mut self, text: String) {
        (self.sink)(LiveEvent::Notice(text));
    }

    fn stop_with_error(&mut self, text: String) {
        self.running.store(false, Ordering::SeqCst);
        self.emit(ChatEvent::Error(text));
    }

    fn failure_text(&self, error: &AcpError) -> String {
        if !matches!(error, AcpError::Gone) {
            return error.to_string();
        }
        let detail = self.process.stderr();
        if detail.is_empty() {
            STOPPED_TEXT.to_owned()
        } else {
            format!("{STOPPED_TEXT}: {detail}")
        }
    }

    #[tracing::instrument(skip_all, fields(agent = %self.launch.agent))]
    pub(super) fn run(mut self, session: &LiveSession) {
        self.prompts = usize::from(session.history().is_some());
        self.reopened = matches!(session, LiveSession::Resume(_) | LiveSession::Cut(_))
            && !self.launch.import_history;
        if self.initialize() == Flow::Go {
            let flow = match opening_for(
                session,
                &self.launch.agent,
                &self.capabilities,
                self.launch.import_history,
            ) {
                Ok(opening) => self.open(opening),
                Err(refused) => self.refuse(refused),
            };
            if flow == Flow::Go {
                self.serve();
            }
        }
        self.connection_ended();
        let withdrawn = self.asks.cancel_all();
        for ask in withdrawn {
            (self.sink)(LiveEvent::Withdrawn(Box::new(ask)));
        }
        if self.stop_requested {
            self.close_session();
            if !self.connection.flush(OUTBOX_FLUSH_TIMEOUT) {
                debug!("the ACP agent's replies were not flushed before it stopped");
            }
        }
        self.process.stop();
        info!("ACP chat ended");
    }

    fn serve(&mut self) {
        let inbox = Arc::clone(&self.inbox);
        loop {
            if let Some(inbound) = self.deferred.pop_front() {
                if self.handle(inbound) == Flow::Stop {
                    return;
                }
                if self.refreshed.elapsed() >= TERMINAL_REFRESH {
                    self.refresh_terminals();
                }
                continue;
            }
            let received = {
                let inbox = inbox.lock().unwrap_or_else(PoisonError::into_inner);
                if self.watched.is_empty() {
                    inbox.recv().map_err(|_| RecvTimeoutError::Disconnected)
                } else {
                    inbox.recv_timeout(TERMINAL_REFRESH.saturating_sub(self.refreshed.elapsed()))
                }
            };
            match received {
                Ok(inbound) => {
                    if self.handle(inbound) == Flow::Stop {
                        return;
                    }
                }
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => return,
            }
            if self.refreshed.elapsed() >= TERMINAL_REFRESH {
                self.refresh_terminals();
            }
        }
    }
}

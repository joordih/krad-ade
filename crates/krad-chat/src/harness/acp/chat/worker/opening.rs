use agent_client_protocol_schema::v1::{
    LoadSessionRequest, NewSessionRequest, SessionOptionsRequest, SessionUpdate,
};
use serde::de::DeserializeOwned;
use std::sync::PoisonError;
use std::time::{Duration, Instant};

use super::{Flow, Replay, Worker, LINK_WAIT_TIMEOUT};
use crate::harness::acp::chat::choices::Choices;
use crate::harness::acp::chat::opening::{
    auth_methods, failure, OpenFailure, Opened, Opening, SETUP_TIMEOUT,
};
use crate::harness::acp::chat::servers::{handed_servers, HandedServers, Variables};
use crate::harness::acp::chat::Inbound;
use crate::harness::acp::connection::{AcpError, Pending, Waited};
use crate::harness::acp::meta::ForkMeta;
use crate::harness::acp::setup::{
    appended_instructions, standard_system_prompt, ForkSessionRequest, LoadSessionResponse,
};
use crate::live::control::LiveEvent;
use crate::live::Order;

const OPEN_WAIT_POLL: Duration = Duration::from_millis(10);

pub(super) enum OpenError {
    Acp(AcpError),
    Stopped,
}

impl<S: FnMut(LiveEvent)> Worker<S> {
    pub(super) fn prepare_opening(&mut self, opening: &Opening) {
        self.opening = Some(opening.clone());
        match opening {
            Opening::Load(id) | Opening::Resume(id) => {
                let id = id.clone();
                if self.prepared_opening.as_ref() != Some(&id) {
                    self.clear_children();
                    let reopened = std::mem::take(&mut self.reopened);
                    self.translator.session_opened(id.clone(), reopened);
                    self.watched.clear();
                    self.prepared_opening = Some(id.clone());
                }
                self.session = Some(id);
                self.replay = match opening {
                    Opening::Load(_) => {
                        if self.launch.import_history {
                            Replay::Importing
                        } else {
                            Replay::Quiet
                        }
                    }
                    _ => Replay::None,
                };
            }
            Opening::New | Opening::Fork { .. } => {
                self.prepared_opening = None;
            }
        }
    }

    pub(super) fn perform_open(&mut self, opening: &Opening) -> Result<Opened, OpenFailure> {
        self.prepare_opening(opening);
        let HandedServers { servers, skipped } = handed_servers(
            &self.launch.mcp,
            &self.capabilities.mcp_capabilities,
            Variables::from(&self.launch.runner),
        );
        let config_options = match opening {
            Opening::Fork { .. } => Vec::new(),
            _ => self
                .initial_config_options(opening)
                .map_err(|error| match error {
                    OpenError::Acp(error) => failure(error, opening, &self.launch.agent),
                    OpenError::Stopped => OpenFailure::Stopped,
                })?,
        };
        let opened = match opening {
            Opening::New => {
                let instructions = self.launch.instructions.as_deref();
                let prompt = standard_system_prompt(&self.capabilities, instructions);
                let meta = if prompt.is_none() {
                    appended_instructions(&self.capabilities, instructions)
                } else {
                    None
                };
                let instructed = prompt.is_some() || meta.is_some();
                let mut request =
                    NewSessionRequest::new(self.launch.paths.agent_cwd().to_path_buf());
                request.mcp_servers = servers.into_inner();
                request.config_options = config_options;
                request.system_prompt = prompt;
                request.meta = meta;
                let pending = self.connection.new_session(&request);
                self.wait_open(&pending).map(|started| Opened {
                    instructed,
                    ..Opened::from(started)
                })
            }
            Opening::Fork { from, after } => {
                let request = ForkSessionRequest {
                    session_id: from.clone(),
                    cwd: self.launch.paths.agent_cwd().to_path_buf(),
                    mcp_servers: servers,
                    meta: after
                        .as_ref()
                        .map(|after| ForkMeta::after(after.as_str()).into_meta()),
                };
                let pending = self.connection.fork_session(&request);
                self.wait_open(&pending).map(|started| Opened {
                    instructed: true,
                    ..Opened::from(started)
                })
            }
            Opening::Load(id) | Opening::Resume(id) => {
                let mut request = LoadSessionRequest::new(
                    id.clone(),
                    self.launch.paths.agent_cwd().to_path_buf(),
                );
                request.mcp_servers = servers.into_inner();
                request.config_options = config_options;
                request.system_prompt =
                    standard_system_prompt(&self.capabilities, self.launch.instructions.as_deref());
                let replays = matches!(opening, Opening::Load(_));
                let pending = if replays {
                    self.connection.load_session(&request)
                } else {
                    self.connection.resume_session(&request)
                };
                self.wait_open(&pending)
                    .map(|reopened: LoadSessionResponse| Opened {
                        choices: Choices::reported(
                            reopened.modes,
                            reopened.models,
                            &reopened.config_options,
                        ),
                        id: id.clone(),
                        replays,
                        instructed: true,
                        skipped_servers: Vec::new(),
                    })
            }
        };
        let opened = opened
            .map(|opened| Opened {
                skipped_servers: skipped,
                ..opened
            })
            .map_err(|error| match error {
                OpenError::Acp(error) => failure(error, opening, &self.launch.agent),
                OpenError::Stopped => OpenFailure::Stopped,
            })?;
        match opening {
            Opening::Fork { after: None, .. } if self.capabilities.cuts_sessions() => {
                let load = Opening::Load(opened.id);
                self.perform_open(&load)
            }
            _ => Ok(opened),
        }
    }

    fn initial_config_options(
        &mut self,
        opening: &Opening,
    ) -> Result<Vec<agent_client_protocol_schema::v1::InitialSessionConfigOption>, OpenError> {
        let model = self.launch.model.clone();
        let mut wanted = self.wanted.clone();
        if !self.capabilities.session_capabilities.options.is_offered()
            || (wanted.mode.is_none()
                && self.wanted_permission.is_none()
                && wanted.options.is_empty()
                && wanted.effort.is_none()
                && model.is_none())
        {
            return Ok(Vec::new());
        }
        let session_id = match opening {
            Opening::Load(id) | Opening::Resume(id) => Some(id.clone()),
            Opening::New | Opening::Fork { .. } => None,
        };
        let pending = self.connection.options(
            &SessionOptionsRequest::new(self.launch.paths.agent_cwd().to_path_buf())
                .session_id(session_id),
        );
        let options = match self.wait_open(&pending) {
            Ok(options) => options,
            Err(OpenError::Stopped) => return Err(OpenError::Stopped),
            Err(OpenError::Acp(_)) => return Ok(Vec::new()),
        };
        let config_options = options.config_options.unwrap_or_default();
        let choices = Choices::reported(options.modes, None, &config_options);
        let offered_modes = choices.modes.as_ref();
        wanted.mode = wanted.mode.or_else(|| {
            offered_modes?
                .offer
                .for_permission(self.wanted_permission?)
                .cloned()
        });
        Ok(choices.initial_config_options(&config_options, &wanted, model.as_ref()))
    }

    pub(super) fn wait_open<R: DeserializeOwned>(
        &mut self,
        pending: &Pending<R>,
    ) -> Result<R, OpenError> {
        self.wait_open_timeout(pending, SETUP_TIMEOUT)
    }

    pub(super) fn wait_open_timeout<R: DeserializeOwned>(
        &mut self,
        pending: &Pending<R>,
        timeout: Duration,
    ) -> Result<R, OpenError> {
        let mut deadline = Instant::now() + timeout;
        let mut link_active = false;
        loop {
            let active = self.asks.has_active_link();
            if active != link_active {
                link_active = active;
                deadline = Instant::now() + if active { LINK_WAIT_TIMEOUT } else { timeout };
            }
            match pending.poll(OPEN_WAIT_POLL) {
                Waited::Answered(result) => return result.map_err(OpenError::Acp),
                Waited::Waiting => {}
            }
            if Instant::now() >= deadline {
                return Err(OpenError::Acp(AcpError::Timeout));
            }
            loop {
                let inbound = {
                    let inbox = self.inbox.lock().unwrap_or_else(PoisonError::into_inner);
                    inbox.try_recv()
                };
                let inbound = match inbound {
                    Ok(inbound) => inbound,
                    Err(std::sync::mpsc::TryRecvError::Empty) => break,
                    Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                        self.stop_requested = true;
                        return Err(OpenError::Stopped);
                    }
                };
                match pending.poll(Duration::ZERO) {
                    Waited::Answered(result) => {
                        self.deferred.push_back(inbound);
                        return result.map_err(OpenError::Acp);
                    }
                    Waited::Waiting => {}
                }
                self.receive_opening(inbound)?;
            }
            if !self.watched.is_empty()
                && self.refreshed.elapsed() >= super::watching::TERMINAL_REFRESH
            {
                self.refresh_terminals();
            }
        }
    }

    fn receive_opening(&mut self, inbound: Inbound) -> Result<(), OpenError> {
        match inbound {
            Inbound::Update(notification) => {
                let prepared = matches!(self.opening, Some(Opening::Load(_) | Opening::Resume(_)));
                let subagent = matches!(notification.update, SessionUpdate::SubagentUpdate(_));
                if prepared && subagent {
                    self.updated(*notification);
                } else {
                    self.deferred.push_back(Inbound::Update(notification));
                }
            }
            Inbound::Loaded => self.deferred.push_back(Inbound::Loaded),
            Inbound::Order(order) if !matches!(order, Order::Interrupt | Order::Answer(..)) => {
                self.deferred.push_back(Inbound::Order(order));
            }
            inbound => {
                if self.handle(inbound) == Flow::Stop {
                    self.stop_requested = true;
                    return Err(OpenError::Stopped);
                }
            }
        }
        Ok(())
    }

    pub(super) fn open(&mut self, opening: Opening) -> Flow {
        let result = self.perform_open(&opening);
        self.opening = None;
        match result {
            Ok(opened) => {
                self.started(opened);
                Flow::Go
            }
            Err(OpenFailure::Stopped) => {
                self.deferred.clear();
                Flow::Stop
            }
            Err(OpenFailure::SignIn) if self.methods.is_empty() => {
                self.deferred
                    .retain(|inbound| matches!(inbound, Inbound::Order(_)));
                self.stop_with_error(super::NO_SIGN_IN_TEXT.to_owned());
                Flow::Stop
            }
            Err(OpenFailure::SignIn) => {
                self.deferred
                    .retain(|inbound| matches!(inbound, Inbound::Order(_)));
                self.signing_in = Some(opening);
                let methods = auth_methods(&self.methods);
                (self.sink)(LiveEvent::Acp(
                    crate::live::control::AcpEvent::SignInNeeded(methods),
                ));
                Flow::Go
            }
            Err(OpenFailure::Refused(refused)) => {
                self.deferred.clear();
                self.refuse(refused)
            }
            Err(OpenFailure::Failed(error)) => {
                self.deferred.clear();
                let text = self.failure_text(&error);
                self.stop_with_error(text);
                Flow::Stop
            }
        }
    }

    pub(super) fn open_for_rewind(&mut self, opening: &Opening) -> Result<Opened, OpenFailure> {
        let result = self.perform_open(opening);
        self.opening = None;
        result
    }
}

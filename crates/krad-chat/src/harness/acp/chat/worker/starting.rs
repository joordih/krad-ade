use agent_client_protocol_schema::ProtocolVersion;
use krad_domain::{ChatEvent, ResumeId};
use std::sync::atomic::Ordering;
use tracing::{debug, info};

use super::super::opening::{initialize_request, Opened};
use super::super::{settle_later, Answered};
use super::opening::OpenError;
use super::planning::Planning;
use super::{Flow, PromptPrefix, Replay, SessionOpen, Worker, LIST_SEPARATOR};
use crate::live::control::{AcpEvent, LiveEvent};
use crate::live::refused::ResumeRefused;

const UNSUPPORTED_VERSION_TEXT: &str = "the agent speaks an ACP version the app does not know:";
const SKIPPED_SERVERS_TEXT: &str = "MCP servers left out for this agent:";

impl<S: FnMut(LiveEvent)> Worker<S> {
    pub(super) fn initialize(&mut self) -> Flow {
        let pending = self.connection.initialize(&initialize_request());
        match self.wait_open(&pending) {
            Ok(agent) if agent.protocol_version == ProtocolVersion::V1 => {
                self.capabilities = agent.agent_capabilities;
                self.methods = agent.auth_methods;
                self.request_auth_status();
                Flow::Go
            }
            Ok(agent) => {
                let version = agent.protocol_version.as_u16();
                self.stop_with_error(format!("{UNSUPPORTED_VERSION_TEXT} {version}"));
                Flow::Stop
            }
            Err(OpenError::Stopped) => Flow::Stop,
            Err(OpenError::Acp(error)) => {
                let text = self.failure_text(&error);
                self.stop_with_error(text);
                Flow::Stop
            }
        }
    }

    pub(super) fn request_auth_status(&mut self) {
        if !self.capabilities.auth.status.is_offered() {
            return;
        }
        let pending = self.connection.auth_status();
        settle_later(pending, &self.inbound, |result| {
            Answered::AuthStatus(result.map(|status| crate::harness::acp::auth::response(&status)))
        });
    }

    pub(super) fn refuse(&mut self, refused: ResumeRefused) -> Flow {
        self.running.store(false, Ordering::SeqCst);
        (self.sink)(LiveEvent::Refused(refused));
        Flow::Stop
    }

    pub(super) fn started(&mut self, opened: Opened) {
        info!(replays = opened.replays, "ACP session opened");
        if let Ok(resume) = ResumeId::try_from(opened.id.0.to_string()) {
            self.emit(ChatEvent::Session(resume));
        } else {
            debug!("the ACP session id cannot be kept as a resume id");
        }
        let prepared = self.prepared_opening.take().as_ref() == Some(&opened.id);
        if !prepared {
            self.clear_children();
            let reopened = std::mem::take(&mut self.reopened);
            if self.translator.session_opened(opened.id.clone(), reopened) {
                self.watched.clear();
            }
        }
        self.session = Some(opened.id);
        self.opening = None;
        self.session_open = SessionOpen::Open;
        self.prefix = if !opened.instructed
            && self
                .launch
                .instructions
                .as_deref()
                .is_some_and(|text| !text.trim().is_empty())
        {
            PromptPrefix::Pending
        } else {
            PromptPrefix::Done
        };
        self.choices = opened.choices.clone();
        self.confirmed = opened.choices;
        self.pending.forget();
        self.settling = self.choose_wanted();
        self.choices_changed();
        if !opened.skipped_servers.is_empty() {
            let skipped = opened.skipped_servers.join(LIST_SEPARATOR);
            self.notice(format!("{SKIPPED_SERVERS_TEXT} {skipped}"));
        }
        if opened.replays {
            self.replay = if self.launch.import_history {
                Replay::Importing
            } else {
                Replay::Quiet
            };
        } else {
            self.replay = Replay::None;
        }
        self.planning = Planning::Idle;
        (self.sink)(LiveEvent::Ready(self.translator.catalog().clone()));
        if self.launch.import_history && !opened.replays {
            (self.sink)(LiveEvent::ReplayEnded);
        }
        if let Some(model) = self.wanted_model.take() {
            if self.choose_model(model) {
                self.settling.push(self.pending.last);
            }
        }
        self.next_prompt();
    }

    pub(super) fn show_choices(&mut self) {
        self.choices = self.pending.over(&self.confirmed);
    }

    pub(super) fn modes_changed(&mut self) {
        if let Some(modes) = &self.choices.modes {
            (self.sink)(LiveEvent::Acp(AcpEvent::Modes(modes.offer.clone())));
        }
    }

    pub(super) fn choices_changed(&mut self) {
        self.modes_changed();
        let others = self.choices.others.clone();
        (self.sink)(LiveEvent::Acp(AcpEvent::Options(others)));
        if let Some(models) = &self.choices.models {
            let models = models.offer.clone();
            let shown = models
                .current_model()
                .map_or_else(|| models.current.0.clone(), |model| model.name.clone());
            (self.sink)(LiveEvent::Acp(AcpEvent::Models(models)));
            self.emit(ChatEvent::Model(shown));
        }
    }
}

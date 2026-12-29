use agent_client_protocol_schema::v1::{
    CancelRequestNotification, SessionNotification, SessionUpdate,
};
use tracing::debug;

use super::super::translate::Translator;
use super::super::Inbound;
use super::planning::Planning;
use super::{Flow, Replay, Worker};
use crate::harness::acp::client_side::FileWritten;
use crate::harness::acp::connection::AcpError;
use crate::harness::acp::ids::domain_mode_id;
use crate::harness::acp::rpc::wire_request_id;
use crate::live::control::{AcpEvent, LiveEvent};

fn is_replayed(update: &SessionUpdate) -> bool {
    matches!(
        update,
        SessionUpdate::UserMessageChunk(_)
            | SessionUpdate::AgentMessageChunk(_)
            | SessionUpdate::AgentThoughtChunk(_)
            | SessionUpdate::ToolCall(_)
            | SessionUpdate::ToolCallUpdate(_)
            | SessionUpdate::Plan(_)
            | SessionUpdate::PlanUpdate(_)
            | SessionUpdate::PlanRemoved(_)
            | SessionUpdate::CompactionUpdate(_)
            | SessionUpdate::CompactionSummaryChunk(_)
            | SessionUpdate::SessionMessage(_)
            | SessionUpdate::SessionMessageChunk(_)
    )
}

impl<S: FnMut(LiveEvent)> Worker<S> {
    pub(super) fn handle(&mut self, inbound: Inbound) -> Flow {
        match inbound {
            Inbound::Order(order) => return self.order(order),
            Inbound::Update(notification) => self.updated(*notification),
            Inbound::Asked(request) => return self.asked(request),
            Inbound::CancelRequest(notification) => self.cancel_request(&notification),
            Inbound::AuthStatus(status) => self.auth_status(status),
            Inbound::ElicitationComplete(id) => self.elicitation_complete(&id),
            Inbound::Written(written) => self.file_written(written),
            Inbound::Answered(answered) => self.answered(answered),
            Inbound::TitleSet { request, outcome } => {
                (self.sink)(LiveEvent::Acp(AcpEvent::Titled { request, outcome }));
            }
            Inbound::Loaded => {
                if self.replay.active() {
                    let importing = self.replay.importing();
                    self.replay = Replay::None;
                    self.planning = Planning::Idle;
                    if importing {
                        self.flush_user();
                        self.drop_historical_children();
                        let events = self.translator.turn_ended();
                        for event in events {
                            (self.sink)(event);
                        }
                        (self.sink)(LiveEvent::ReplayEnded);
                    } else {
                        self.drop_historical_children();
                    }
                }
                self.next_prompt();
            }
            Inbound::Closed => {
                self.connection_ended();
                self.gone = true;
                let text = self.failure_text(&AcpError::Gone);
                self.stop_with_error(text);
                return Flow::Stop;
            }
            Inbound::Stop => {
                self.stop_requested = true;
                return Flow::Stop;
            }
        }
        Flow::Go
    }

    pub(super) fn file_written(&mut self, written: FileWritten) {
        if self.session.as_ref() != Some(&written.session_id) {
            debug!("skipped a file written for another ACP session");
            return;
        }
        for event in self.translator.written(written.edit) {
            (self.sink)(event);
        }
    }

    pub(super) fn updated(&mut self, notification: SessionNotification) {
        if self
            .session
            .as_ref()
            .is_some_and(|session| session != &notification.session_id)
        {
            if self.children.knows(&notification.session_id) {
                self.child_updated(&notification.session_id, notification.update);
            } else {
                debug!("skipped an ACP update for another session");
            }
            return;
        }
        self.parent_updated(notification);
    }

    pub(super) fn parent_updated(&mut self, notification: SessionNotification) {
        let SessionNotification {
            session_id: parent,
            update,
            ..
        } = notification;
        self.note_message(&update);
        if self.replay == Replay::Quiet && is_replayed(&update) {
            return;
        }
        if self.replay.importing() {
            if let SessionUpdate::UserMessageChunk(chunk) = &update {
                self.import_user_chunk(chunk);
                return;
            }
            self.flush_user();
        }
        self.watch_for_plan(&update);
        match update {
            SessionUpdate::SubagentUpdate(update) => {
                self.announced_child(&parent, update, self.replay.active());
            }
            SessionUpdate::CurrentModeUpdate(update) => {
                self.confirmed
                    .mode_is(domain_mode_id(&update.current_mode_id));
                self.show_choices();
                self.modes_changed();
            }
            SessionUpdate::ConfigOptionUpdate(update) => {
                self.confirmed.configure(&update.config_options);
                self.show_choices();
                self.choices_changed();
            }
            SessionUpdate::SessionInfoUpdate(update) => {
                let title = update.title.take().unwrap_or_default();
                if !title.trim().is_empty() {
                    (self.sink)(LiveEvent::Titled(title.trim().to_owned()));
                }
            }
            update => {
                for event in self.translator.translate(update) {
                    (self.sink)(event);
                }
                self.watch_new_terminals();
            }
        }
    }

    pub(super) fn auth_status(&mut self, status: krad_domain::AcpAuthStatus) {
        if !self.capabilities.auth.status.is_offered() {
            return;
        }
        (self.sink)(LiveEvent::Acp(AcpEvent::AuthStatus {
            status,
            can_logout: self.capabilities.auth.logout.is_offered(),
        }));
    }

    pub(super) fn elicitation_complete(&mut self, elicitation_id: &str) {
        match self.asks.complete(elicitation_id) {
            Some(crate::harness::acp::chat::asks::LinkComplete::Withdrawn(ask)) => {
                (self.sink)(LiveEvent::Withdrawn(ask));
            }
            Some(crate::harness::acp::chat::asks::LinkComplete::Completed) => {
                (self.sink)(Translator::link_completed());
            }
            None => {}
        }
    }

    pub(super) fn cancel_request(&mut self, notification: &CancelRequestNotification) {
        let Some(request_id) = wire_request_id(notification.request_id.clone()) else {
            debug!("ignored a cancel request without a known id");
            return;
        };
        let Some(ask) = self.asks.cancel_request(&request_id) else {
            debug!("ignored a cancel request for no open ask");
            return;
        };
        (self.sink)(LiveEvent::Withdrawn(Box::new(ask)));
    }
}

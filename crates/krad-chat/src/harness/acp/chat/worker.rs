mod asking;
mod child_log;
mod child_updates;
mod children;
mod choosing;
mod closing;
mod opening;
mod pending;
mod planning;
mod rewinding;
mod titling;
mod watching;

use krad_domain::{
    AcpModelId, ChatEvent, ModelId, PermissionMode, Prompt, ReportedUsage, ResumeId, RewindId,
    UsageReport,
};
use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};
use tracing::{debug, info};

use pending::{Confirmation, Pending};

use super::asks::{AnswerOutcome, Asks};
use super::choices::Choices;
use super::opening::{initialize_request, opening_for, Opened, Opening};
use super::process::AgentProcess;
use super::prompt::prompt_blocks;
use super::translate::Translator;
use super::{settle_later, AcpWanted, Answered, Inbound, Launch, Ticket};
use agent_client_protocol_schema::v1::{
    AuthMethod, CancelNotification, CancelRequestNotification, ContentChunk, PromptRequest,
    SessionId, SessionNotification, SessionUpdate, StopReason,
};
use agent_client_protocol_schema::ProtocolVersion;

use crate::content::instructions::with_instructions;
use crate::harness::acp::client_side::{ClientSide, FileWritten};
use crate::harness::acp::connection::{AcpConnection, AcpError};
use crate::harness::acp::ids::domain_mode_id;
use crate::harness::acp::prompt::{PromptResponse, TurnUsage};
use crate::harness::acp::rpc::wire_request_id;
use crate::harness::acp::secrets::Redacted;
use crate::harness::acp::setup::AgentCapabilities;
use crate::live::control::{AcpEvent, AskKind, LiveEvent};
use crate::live::refused::ResumeRefused;
use crate::live::{AcpOrder, LiveSession, Order};
use children::Children;
use choosing::{ModelWish, WantedModel};
use opening::OpenError;
use planning::Planning;
use watching::{Watched, TERMINAL_REFRESH};

pub(super) const SIGN_IN_TIMEOUT: Duration = Duration::from_mins(10);
pub(super) const LINK_WAIT_TIMEOUT: Duration = Duration::from_mins(30);
const OUTBOX_FLUSH_TIMEOUT: Duration = Duration::from_millis(250);
const STOPPED_TEXT: &str = "the agent stopped";
const UNSUPPORTED_VERSION_TEXT: &str = "the agent speaks an ACP version the app does not know:";
const NO_SIGN_IN_TEXT: &str = "the agent asks to sign in but offers no way to";
const REFUSAL_TEXT: &str = "the agent refused to go on with this request";
const MAX_TOKENS_TEXT: &str = "the agent stopped at its token limit";
const MAX_TURNS_TEXT: &str = "the agent stopped at its limit of model requests for one turn";
const SIGN_IN_FAILED_TEXT: &str = "sign-in failed";
const CHOICE_REFUSED_TEXT: &str = "the agent did not take the change";
const SKIPPED_SERVERS_TEXT: &str = "MCP servers left out for this agent:";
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

    fn initialize(&mut self) -> Flow {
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

    fn request_auth_status(&mut self) {
        if !self.capabilities.auth.status.is_offered() {
            return;
        }
        let pending = self.connection.auth_status();
        settle_later(pending, &self.inbound, |result| {
            Answered::AuthStatus(result.map(|status| crate::harness::acp::auth::response(&status)))
        });
    }

    fn refuse(&mut self, refused: ResumeRefused) -> Flow {
        self.running.store(false, Ordering::SeqCst);
        (self.sink)(LiveEvent::Refused(refused));
        Flow::Stop
    }

    fn started(&mut self, opened: Opened) {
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

    fn show_choices(&mut self) {
        self.choices = self.pending.over(&self.confirmed);
    }

    fn modes_changed(&mut self) {
        if let Some(modes) = &self.choices.modes {
            (self.sink)(LiveEvent::Acp(AcpEvent::Modes(modes.offer.clone())));
        }
    }

    fn choices_changed(&mut self) {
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

    fn handle(&mut self, inbound: Inbound) -> Flow {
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

    fn file_written(&mut self, written: FileWritten) {
        if self.session.as_ref() != Some(&written.session_id) {
            debug!("skipped a file written for another ACP session");
            return;
        }
        for event in self.translator.written(written.edit) {
            (self.sink)(event);
        }
    }

    fn updated(&mut self, notification: SessionNotification) {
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

    fn parent_updated(&mut self, notification: SessionNotification) {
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

    fn auth_status(&mut self, status: krad_domain::AcpAuthStatus) {
        if !self.capabilities.auth.status.is_offered() {
            return;
        }
        (self.sink)(LiveEvent::Acp(AcpEvent::AuthStatus {
            status,
            can_logout: self.capabilities.auth.logout.is_offered(),
        }));
    }

    fn elicitation_complete(&mut self, elicitation_id: &str) {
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

    fn cancel_request(&mut self, notification: &CancelRequestNotification) {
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

    fn order(&mut self, order: Order) -> Flow {
        match order {
            Order::Send(prompt) => {
                self.queue.push_back(Queued {
                    prompt,
                    author: Author::User,
                });
                self.next_prompt();
            }
            Order::Interrupt => self.interrupt(),
            Order::Model(model) => {
                self.choose_model(WantedModel {
                    id: AcpModelId(model.as_str().to_owned()),
                    wish: ModelWish::Asked,
                });
            }
            Order::Acp(AcpOrder::Mode(mode)) => {
                self.choose_mode(mode);
            }
            Order::Acp(AcpOrder::Option(option, value)) => {
                self.choose_option(&option, value);
            }
            Order::Acp(AcpOrder::SignIn(method)) => return self.sign_in(method),
            Order::Acp(AcpOrder::Title { title, request }) => {
                self.set_title(title, request);
            }
            Order::Answer(ask, answer) if matches!(ask.kind, AskKind::Plan { .. }) => {
                let outcome = ask.kind.outcome(answer.verdict(&ask.kind));
                (self.sink)(LiveEvent::Answered { ask, outcome });
                self.plan_answered(&answer);
            }
            Order::Answer(ask, answer) => match self.asks.answer(&ask, &answer) {
                AnswerOutcome::Done(outcome) => {
                    (self.sink)(LiveEvent::Answered { ask, outcome });
                }
                AnswerOutcome::Invalid(again) => (self.sink)(LiveEvent::Ask(again)),
            },
            Order::Rewind(request) => {
                let outcome = self.rewind(&request);
                if self.stop_requested {
                    return Flow::Stop;
                }
                (self.sink)(LiveEvent::Rewound(outcome));
            }
            Order::Effort(effort) => self.choose_effort(effort),
            Order::Mode(permission) => self.choose_permission(permission),
        }
        Flow::Go
    }

    fn interrupt(&mut self) {
        self.drop_plan();
        if let Some(session) = self.session.clone().filter(|_| self.prompting > 0) {
            self.connection.cancel(&CancelNotification::new(session));
        }
        let withdrawn = self.asks.cancel_parent();
        for ask in withdrawn {
            (self.sink)(LiveEvent::Withdrawn(Box::new(ask)));
        }
    }

    fn takes_prompts(&self) -> bool {
        self.prompting == 0 || self.capabilities.hears_mid_turn()
    }

    fn next_prompt(&mut self) {
        while self.takes_prompts()
            && !self.replay.active()
            && self.settling.is_empty()
            && self.signing_in.is_none()
            && self.opening.is_none()
        {
            let Some(session) = self.session.clone() else {
                return;
            };
            let Some(Queued { prompt, author }) = self.queue.pop_front() else {
                return;
            };
            let prefix = self.prefix == PromptPrefix::Pending;
            let prompt = Prompt {
                text: if prefix {
                    with_instructions(self.launch.instructions.as_deref(), &prompt.text)
                } else {
                    prompt.text
                },
                mentions: prompt.mentions,
            };
            match prompt_blocks(&prompt, &self.launch.runner, &self.capabilities) {
                Ok(blocks) => {
                    if prefix {
                        self.prefix = PromptPrefix::Done;
                    }
                    self.prompting += 1;
                    if author == Author::User {
                        if let Some(point) = self.point_before_prompt() {
                            self.emit(ChatEvent::Prompted(point));
                        }
                    }
                    let pending = self.connection.prompt(&PromptRequest::new(session, blocks));
                    settle_later(pending, &self.inbound, Answered::Prompted);
                }
                Err(error) => self.emit(ChatEvent::Error(error.to_string())),
            }
        }
    }

    fn answered(&mut self, answered: Answered) {
        let ticket = match &answered {
            Answered::ModeSet(ticket, ..)
            | Answered::ModelSet(ticket, ..)
            | Answered::Configured(ticket, _) => Some(*ticket),
            Answered::Prompted(_) | Answered::AuthStatus(_) => None,
        };
        if let Some(ticket) = ticket {
            self.pending.answered(ticket);
        }
        self.take_answer(answered);
        if let Some(at) = self
            .settling
            .iter()
            .position(|settling| Some(*settling) == ticket)
        {
            self.settling.remove(at);
            self.next_prompt();
        }
    }

    fn take_answer(&mut self, answered: Answered) {
        match answered {
            Answered::Prompted(outcome) => self.prompted(outcome),
            Answered::ModeSet(ticket, mode, Ok(_)) => {
                if self.pending.is_newest(Confirmation::Mode, ticket) {
                    self.confirmed.mode_is(mode);
                }
                self.show_choices();
                self.modes_changed();
            }
            Answered::ModelSet(ticket, model, Ok(_)) => {
                if self.pending.is_newest(Confirmation::Model, ticket)
                    && self.confirmed.model_is(model).is_some()
                {
                    self.show_choices();
                    self.choices_changed();
                }
            }
            Answered::Configured(ticket, Ok(configured)) => {
                if self.pending.is_newest(Confirmation::Options, ticket) {
                    self.confirmed.configure(&configured.config_options);
                }
                self.show_choices();
                self.choices_changed();
            }
            Answered::ModeSet(_, _, Err(error))
            | Answered::ModelSet(_, _, Err(error))
            | Answered::Configured(_, Err(error)) => {
                self.show_choices();
                self.choices_changed();
                let text = self.failure_text(&error);
                self.notice(format!("{CHOICE_REFUSED_TEXT}: {text}"));
            }
            Answered::AuthStatus(Ok(status)) => {
                (self.sink)(LiveEvent::Acp(AcpEvent::AuthStatus {
                    status,
                    can_logout: self.capabilities.auth.logout.is_offered(),
                }));
            }
            Answered::AuthStatus(Err(error)) => {
                let code = match &error {
                    AcpError::Refused(refusal) => Some(refusal.code),
                    _ => None,
                };
                debug!(?code, "the ACP agent did not report its sign-in status");
            }
        }
    }

    fn prompted(&mut self, outcome: Result<PromptResponse, AcpError>) {
        self.prompting = self.prompting.saturating_sub(1);
        if self.prompting > 0 {
            self.overtaken(outcome);
            return;
        }
        let withdrawn = self.asks.cancel_parent();
        for ask in withdrawn {
            (self.sink)(LiveEvent::Withdrawn(Box::new(ask)));
        }
        self.flush_all_children();
        self.refresh_terminals();
        for event in self.translator.turn_ended() {
            (self.sink)(event);
        }
        let turn_usage = outcome.as_ref().ok().and_then(|response| response.usage);
        if let Some(usage) = turn_usage.filter(|_| !self.translator.reports_cost()) {
            self.spent(usage);
        }
        let finished =
            matches!(&outcome, Ok(response) if response.stop_reason == StopReason::EndTurn);
        if finished && self.ask_about_plan() {
            return;
        }
        self.planning = Planning::Idle;
        match outcome {
            Ok(response) => match response.stop_reason {
                StopReason::MaxTokens => self.ended_early(MAX_TOKENS_TEXT),
                StopReason::MaxTurnRequests => self.ended_early(MAX_TURNS_TEXT),
                StopReason::Refusal => self.emit(ChatEvent::Error(REFUSAL_TEXT.to_owned())),
                _ => self.emit(ChatEvent::Done),
            },
            Err(AcpError::Gone) => {
                self.gone = true;
                return;
            }
            Err(AcpError::Cancelled) => self.emit(ChatEvent::Done),
            Err(error) => self.emit(ChatEvent::Error(error.to_string())),
        }
        self.next_prompt();
    }

    fn overtaken(&mut self, outcome: Result<PromptResponse, AcpError>) {
        match outcome {
            Ok(response) => {
                if let Some(usage) = response.usage.filter(|_| !self.translator.reports_cost()) {
                    self.spent(usage);
                }
                self.emit(ChatEvent::Done);
            }
            Err(AcpError::Gone) => {
                self.gone = true;
            }
            Err(AcpError::Cancelled) => self.emit(ChatEvent::Done),
            Err(error) => self.emit(ChatEvent::Error(error.to_string())),
        }
    }

    fn spent(&mut self, usage: TurnUsage) {
        let model = self
            .choices
            .models
            .as_ref()
            .and_then(|models| ModelId::parse(&models.offer.current.0));
        (self.sink)(LiveEvent::Spent(UsageReport::Added(ReportedUsage {
            tokens: usage.into(),
            cost: None,
            model,
        })));
    }

    fn ended_early(&mut self, text: &str) {
        self.notice(text.to_owned());
        self.emit(ChatEvent::Done);
    }

    fn import_user_chunk(&mut self, chunk: &ContentChunk) {
        let Some(text) = crate::harness::acp::chat::translate::text::message_text(&chunk.content)
        else {
            return;
        };
        if text.is_empty() {
            return;
        }
        match &mut self.pending_user {
            Some((id, buffer)) if *id == chunk.message_id => buffer.push_str(&text),
            _ => {
                self.flush_user();
                self.pending_user = Some((chunk.message_id.clone(), text));
            }
        }
    }

    fn flush_user(&mut self) {
        let Some((_, text)) = self.pending_user.take() else {
            return;
        };
        if !text.trim().is_empty() {
            (self.sink)(LiveEvent::UserMessage(text));
        }
    }
}

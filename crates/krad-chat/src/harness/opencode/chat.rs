use krad_domain::{
    snap_effort, ChatEvent, Effort, EffortSnap, ModelId, PermissionMode, Prompt, ResumeId,
    RewindId, RewindPoint,
};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::Arc;
use std::thread;

use super::ask::{reply, Reply};
use super::catalog::{listing, Listing};
use super::events::{Translator, MODEL_SEPARATOR};
use super::limits::read_plan_usage;
use super::prompt::{attachments, outgoing, Known, Outgoing, Place};
use super::server::{Delivery, OpencodeError, OpencodeServer};
use super::tools::{agent, rules, Rule, BUILD_AGENT};
use crate::live::control::{LiveEvent, ModelOffer};
use crate::live::refused::ResumeRefused;
use crate::live::rewind::ResumeCut;
use crate::live::{new_session_id, LiveConfig};
use crate::live::{LiveHarness, LiveSession, Order};

const SESSION_PREFIX: &str = "ses";
const SESSION_SEPARATOR: char = '_';
const UUID_SEPARATOR: char = '-';
const SESSIONS_PATH: &str = "/api/session";

enum Inbound {
    Server(Delivery),
    Windows(HashMap<String, u64>),
    Emit(LiveEvent),
}

#[derive(Debug, PartialEq, Eq, Serialize)]
struct ModelBody {
    #[serde(rename = "providerID")]
    provider_id: String,
    id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    variant: Option<String>,
}

impl ModelBody {
    fn of(model: &ModelId, effort: Option<Effort>) -> Option<Self> {
        let (provider, id) = model.as_str().split_once(MODEL_SEPARATOR)?;
        Some(Self {
            provider_id: provider.to_owned(),
            id: id.to_owned(),
            variant: effort.map(|effort| effort.to_string()),
        })
    }
}

#[derive(Serialize)]
struct Location {
    directory: String,
}

#[derive(Serialize)]
struct CreateBody {
    id: String,
    agent: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    model: Option<ModelBody>,
    location: Location,
    permissions: Vec<Rule>,
}

#[derive(Serialize)]
struct PermissionsBody {
    permissions: Vec<Rule>,
}

#[derive(Serialize)]
struct AgentBody {
    agent: &'static str,
}

#[derive(Serialize)]
struct ModelSwitch {
    model: ModelBody,
}

#[derive(Serialize)]
struct EnvironmentBody {
    variables: HashMap<String, String>,
}

#[derive(Serialize)]
struct ForkBody {}

#[derive(Deserialize)]
struct SessionInfo {
    id: String,
}

pub(crate) fn opencode_session_id(resume: &ResumeId) -> String {
    let raw = resume.as_str();
    if raw.starts_with(SESSION_PREFIX) {
        return raw.to_owned();
    }
    let digits: String = raw.chars().filter(|ch| *ch != UUID_SEPARATOR).collect();
    format!("{SESSION_PREFIX}{SESSION_SEPARATOR}{digits}")
}

#[must_use]
pub fn new_opencode_session_id() -> ResumeId {
    ResumeId::try_from(opencode_session_id(&new_session_id()))
        .unwrap_or_else(|_| unreachable!("an opencode session id is a valid resume id"))
}

/// # Errors
///
/// Fails when the server cannot read or create the session.
pub fn prepare_opencode_session(
    server: &OpencodeServer,
    resume: &ResumeId,
    directory: &std::path::Path,
    model: Option<&ModelId>,
) -> Result<(), OpencodeError> {
    let session = opencode_session_id(resume);
    let model = model.and_then(|model| ModelBody::of(model, None));
    if server.exists(&session_path(&session, ""))? {
        return match model {
            Some(model) => server.send(&session_path(&session, "/model"), &ModelSwitch { model }),
            None => Ok(()),
        };
    }
    let body = CreateBody {
        id: session,
        agent: BUILD_AGENT,
        model,
        location: Location {
            directory: directory.to_string_lossy().into_owned(),
        },
        permissions: rules(PermissionMode::Manual),
    };
    server
        .post::<_, SessionInfo>(SESSIONS_PATH, &body)
        .map(drop)
}

pub(super) fn session_path(session: &str, tail: &str) -> String {
    format!("{SESSIONS_PATH}/{session}{tail}")
}

pub(crate) struct OpencodeChat {
    orders: Sender<Order>,
    server: Arc<OpencodeServer>,
    running: Arc<AtomicBool>,
}

impl LiveHarness for OpencodeChat {
    fn order(&self, order: Order) {
        self.orders.send(order).unwrap_or_default();
    }

    fn is_alive(&self) -> bool {
        self.running.load(Ordering::SeqCst) && self.server.is_alive()
    }
}

struct UsageReader {
    server: Arc<OpencodeServer>,
    directory: String,
    outbox: Sender<Inbound>,
}

impl UsageReader {
    fn read(&self) {
        let server = Arc::clone(&self.server);
        let directory = self.directory.clone();
        let outbox = self.outbox.clone();
        thread::spawn(move || match read_plan_usage(&server, &directory) {
            Ok(usage) => outbox
                .send(Inbound::Emit(LiveEvent::Usage(usage)))
                .unwrap_or_default(),
            Err(failure) => tracing::debug!(?failure, "the chat could not read plan usage"),
        });
    }
}

struct Worker {
    server: Arc<OpencodeServer>,
    config: LiveConfig,
    session: String,
    directory: String,
    listing: Listing,
    preamble: Option<String>,
    effort: Option<Effort>,
    model: Option<ModelId>,
    outbox: Sender<Inbound>,
    token: u64,
}

pub(crate) fn spawn_opencode(
    server: Arc<OpencodeServer>,
    config: LiveConfig,
    session: &LiveSession,
    mut sink: impl FnMut(LiveEvent) + Send + 'static,
) -> OpencodeChat {
    let (orders, inbox) = channel();
    let (outbox, inbound) = channel::<Inbound>();
    let running = Arc::new(AtomicBool::new(true));
    let mode = config.permission_mode.unwrap_or(PermissionMode::Manual);
    let directory = config.runner.served_directory(&config.cwd);
    let reader = UsageReader {
        server: Arc::clone(&server),
        directory: directory.clone(),
        outbox: outbox.clone(),
    };
    thread::spawn(move || {
        let mut translator = Translator::new(HashMap::new(), Some(mode));
        for message in inbound {
            match message {
                Inbound::Server(delivery) => {
                    for event in translator.translate(&delivery.event, delivery.nested) {
                        if event == LiveEvent::Chat(ChatEvent::Done) {
                            reader.read();
                        }
                        sink(event);
                    }
                }
                Inbound::Windows(windows) => translator = Translator::new(windows, translator.mode),
                Inbound::Emit(event) => sink(event),
            }
        }
    });
    let worker = Worker {
        directory,
        preamble: config.system_prompt.clone(),
        effort: config.effort,
        model: config.model.clone(),
        server: Arc::clone(&server),
        session: String::new(),
        listing: Listing::default(),
        config,
        outbox,
        token: 0,
    };
    let session = session.clone();
    let alive = Arc::clone(&running);
    thread::spawn(move || {
        worker.run(&session, &inbox);
        alive.store(false, Ordering::SeqCst);
    });
    OpencodeChat {
        orders,
        server,
        running,
    }
}

fn fitted_effort(models: &[ModelOffer], model: &ModelId, effort: Option<Effort>) -> Option<Effort> {
    let Some(offer) = models.iter().find(|offer| offer.answers_to(model.as_str())) else {
        return effort;
    };
    match snap_effort(effort, &offer.efforts) {
        EffortSnap::Kept => effort,
        EffortSnap::Moved { to, .. } => Some(to),
        EffortSnap::Dropped(_) => None,
    }
}

impl Worker {
    fn emit(&self, event: LiveEvent) {
        self.outbox.send(Inbound::Emit(event)).unwrap_or_default();
    }

    fn fit_effort(&self, model: &ModelId) -> Option<Effort> {
        fitted_effort(&self.listing.catalog.models, model, self.effort)
    }

    fn report(&self, error: &OpencodeError) {
        self.emit(LiveEvent::Chat(ChatEvent::Error(error.to_string())));
    }

    fn mode(&self) -> PermissionMode {
        self.config
            .permission_mode
            .unwrap_or(PermissionMode::Manual)
    }

    fn listen(&mut self, session: &str) {
        let outbox = self.outbox.clone();
        self.token = self.server.subscribe(
            session,
            Box::new(move |delivery| {
                outbox.send(Inbound::Server(delivery)).unwrap_or_default();
            }),
        );
    }

    fn open(&mut self, session: &LiveSession) -> Result<bool, OpencodeError> {
        match session {
            LiveSession::Start(resume) => {
                self.session = opencode_session_id(resume);
                self.listen(&self.session.clone());
                let mode = self.mode();
                let body = CreateBody {
                    id: self.session.clone(),
                    agent: agent(mode),
                    model: self
                        .model
                        .as_ref()
                        .and_then(|model| ModelBody::of(model, self.effort)),
                    location: Location {
                        directory: self.directory.clone(),
                    },
                    permissions: rules(mode),
                };
                self.server.post::<_, SessionInfo>(SESSIONS_PATH, &body)?;
            }
            LiveSession::Resume(resume) | LiveSession::Cut(ResumeCut { from: resume, .. }) => {
                self.session = opencode_session_id(resume);
                if !self.server.exists(&session_path(&self.session, ""))? {
                    self.emit(LiveEvent::Refused(ResumeRefused::missing(&self.session)));
                    return Ok(false);
                }
                self.listen(&self.session.clone());
                self.apply_mode(self.mode())?;
                if let Some(model) = self.model.clone() {
                    self.switch_model(&model)?;
                }
            }
            LiveSession::Fork(resume) => {
                let from = opencode_session_id(resume);
                let forked: SessionInfo = self
                    .server
                    .post(&session_path(&from, "/fork"), &ForkBody {})?;
                self.session = forked.id;
                self.listen(&self.session.clone());
                self.apply_mode(self.mode())?;
            }
        }
        if !self.config.bus_vars.0.is_empty() {
            let variables = self.config.bus_vars.0.iter().cloned().collect();
            self.server.put(
                &session_path(&self.session, "/environment"),
                &EnvironmentBody { variables },
            )?;
        }
        if let Ok(resume) = ResumeId::try_from(self.session.clone()) {
            self.emit(LiveEvent::Chat(ChatEvent::Session(resume)));
        }
        self.emit(LiveEvent::Chat(ChatEvent::PermissionMode(self.mode())));
        Ok(true)
    }

    fn apply_mode(&self, mode: PermissionMode) -> Result<(), OpencodeError> {
        self.server.patch(
            &session_path(&self.session, ""),
            &PermissionsBody {
                permissions: rules(mode),
            },
        )?;
        self.server.send(
            &session_path(&self.session, "/agent"),
            &AgentBody { agent: agent(mode) },
        )
    }

    fn switch_model(&self, model: &ModelId) -> Result<(), OpencodeError> {
        let Some(model) = ModelBody::of(model, self.effort) else {
            return Ok(());
        };
        self.server.send(
            &session_path(&self.session, "/model"),
            &ModelSwitch { model },
        )
    }

    fn deliver(&mut self, prompt: &Prompt) -> Result<(), OpencodeError> {
        let preamble = self.preamble.take();
        let known = Known {
            commands: &self.listing.commands,
            skills: &self.listing.skills,
        };
        let place = Place {
            local: &self.config.cwd,
            served: &self.directory,
        };
        let attached = attachments(prompt);
        match outgoing(&prompt.text, preamble.as_deref(), &known, &place, attached) {
            Outgoing::Prompt(body) => {
                let posted: serde_json::Value = self
                    .server
                    .post(&session_path(&self.session, "/prompt"), &body)?;
                if let Ok(posted) = SessionInfo::deserialize(posted) {
                    self.emit(LiveEvent::Chat(ChatEvent::Prompted(RewindPoint::Message(
                        RewindId::from(posted.id),
                    ))));
                }
                Ok(())
            }
            Outgoing::Command(body) => self
                .server
                .send(&session_path(&self.session, "/command"), &body),
        }
    }

    fn handle(&mut self, order: Order) -> Result<(), OpencodeError> {
        match order {
            Order::Send(prompt) => self.deliver(&prompt),
            Order::Interrupt => self
                .server
                .nudge(&session_path(&self.session, "/interrupt")),
            Order::Model(model) => {
                self.effort = self.fit_effort(&model);
                self.switch_model(&model)?;
                self.model = Some(model);
                Ok(())
            }
            Order::Effort(effort) => {
                self.effort = effort;
                match self.model.clone() {
                    Some(model) => self.switch_model(&model),
                    None => Ok(()),
                }
            }
            Order::Mode(mode) => {
                self.apply_mode(mode)?;
                self.config.permission_mode = Some(mode);
                self.emit(LiveEvent::Chat(ChatEvent::PermissionMode(mode)));
                Ok(())
            }
            Order::Answer(ask, answer) => match reply(&ask, &answer) {
                Some(Reply::Post { path, body }) => self.server.send(&path, &body),
                Some(Reply::Delete { path }) => self.server.delete(&path),
                None => Ok(()),
            },
            Order::Rewind(request) => {
                let outcome = self.rewind(&request);
                self.emit(LiveEvent::Rewound(outcome));
                Ok(())
            }
            Order::Acp(_) => Ok(()),
        }
    }

    fn run(mut self, session: &LiveSession, inbox: &Receiver<Order>) {
        match self.open(session) {
            Ok(true) => {}
            Ok(false) => return,
            Err(error) => return self.report(&error),
        }
        self.listing = listing(&self.server, &self.directory);
        if let Some(model) = self.model.clone() {
            let fitted = self.fit_effort(&model);
            if fitted != self.effort {
                self.effort = fitted;
                if let Err(error) = self.switch_model(&model) {
                    self.report(&error);
                }
            }
        }
        let windows = std::mem::take(&mut self.listing.windows);
        self.outbox
            .send(Inbound::Windows(windows))
            .unwrap_or_default();
        self.emit(LiveEvent::Ready(self.listing.catalog.clone()));
        UsageReader {
            server: Arc::clone(&self.server),
            directory: self.directory.clone(),
            outbox: self.outbox.clone(),
        }
        .read();
        for order in inbox {
            if let Err(error) = self.handle(order) {
                self.report(&error);
            }
        }
        self.server.unsubscribe(&self.session, self.token);
    }
}

mod rewind;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_app_resume_id_becomes_an_opencode_session_id() {
        let uuid: ResumeId = "4f2c0b7c-a91e-4b2a-9c1d-0e5f6a7b8c9d"
            .parse()
            .unwrap_or_else(|_| unreachable!("the fixture is valid"));
        assert_eq!(
            opencode_session_id(&uuid),
            "ses_4f2c0b7ca91e4b2a9c1d0e5f6a7b8c9d"
        );
        let own: ResumeId = "ses_9f3c1a2b4d5eAbCd"
            .parse()
            .unwrap_or_else(|_| unreachable!("the fixture is valid"));
        assert_eq!(opencode_session_id(&own), "ses_9f3c1a2b4d5eAbCd");
    }

    #[test]
    fn a_model_selector_splits_into_provider_and_model_with_its_variant() {
        let model = ModelId::parse("anthropic/claude-sonnet-5-5")
            .unwrap_or_else(|| unreachable!("the fixture has it"));
        assert_eq!(
            ModelBody::of(&model, Some(Effort::High)),
            Some(ModelBody {
                provider_id: "anthropic".to_owned(),
                id: "claude-sonnet-5-5".to_owned(),
                variant: Some("high".to_owned()),
            })
        );
        assert_eq!(
            ModelBody::of(
                &ModelId::parse("opus").unwrap_or_else(|| unreachable!("the fixture has it")),
                None
            ),
            None
        );
    }

    #[test]
    fn a_model_body_without_effort_omits_the_variant() {
        let model = ModelId::parse("anthropic/claude-sonnet-5-5")
            .unwrap_or_else(|| unreachable!("the fixture has it"));
        let body = ModelBody::of(&model, None)
            .unwrap_or_else(|| unreachable!("the fixture has a provider"));
        let value = serde_json::to_value(&body)
            .unwrap_or_else(|_| unreachable!("the model body serializes"));
        assert!(value.get("variant").is_none());
    }

    fn model_offer(value: &str, efforts: Vec<Effort>) -> ModelOffer {
        ModelOffer {
            value: value.to_owned(),
            efforts,
            ..ModelOffer::default()
        }
    }

    #[test]
    fn fitting_effort_to_a_model_without_variants_drops_it() {
        let models = [model_offer("opencode/plain", Vec::new())];
        let model =
            ModelId::parse("opencode/plain").unwrap_or_else(|| unreachable!("the fixture has it"));
        assert_eq!(fitted_effort(&models, &model, Some(Effort::Max)), None);
    }

    #[test]
    fn fitting_effort_to_a_model_moves_it_to_the_nearest_variant() {
        let models = [model_offer(
            "opencode/limited",
            vec![Effort::Low, Effort::High],
        )];
        let model = ModelId::parse("opencode/limited")
            .unwrap_or_else(|| unreachable!("the fixture has it"));
        assert_eq!(
            fitted_effort(&models, &model, Some(Effort::Max)),
            Some(Effort::High)
        );
    }

    #[test]
    fn fitting_effort_to_a_model_outside_the_catalog_keeps_it() {
        let models = [model_offer("opencode/plain", Vec::new())];
        let model = ModelId::parse("opencode/unknown")
            .unwrap_or_else(|| unreachable!("the fixture has it"));
        assert_eq!(
            fitted_effort(&models, &model, Some(Effort::Max)),
            Some(Effort::Max)
        );
    }
}

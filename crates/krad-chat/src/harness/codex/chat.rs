use krad_domain::{krad_tools_overrides, ChatEvent, Effort, PermissionMode, Prompt, ResumeId};
use serde::Deserialize;
use serde_json::Value;
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::Arc;
use std::thread;

use super::ask::{reply, server_ask};
use super::catalog::{listing, Listing};
use super::events::{tools_of, Item, ItemNotice, Translator, ITEM_STARTED};
use super::rpc::{AppServer, CodexError, Pushed};
use crate::content::mention::{served_image, served_path};
use crate::live::control::{AskAnswer, LiveEvent};
use crate::live::refused::ResumeRefused;
use crate::live::responder::Responder;
use crate::live::rewind::ResumeCut;
use crate::live::LiveConfig;
use crate::live::{LiveHarness, LiveSession, Order};
use wire::{
    auto_approve_ask, codex_host, inputs, policy, CodexHost, Collaboration, CollaborationSettings,
    ThreadOpen, ThreadOpened, TurnInterrupt, TurnStart, TurnSteer,
};

const THREAD_START: &str = "thread/start";
const THREAD_RESUME: &str = "thread/resume";
const THREAD_FORK: &str = "thread/fork";
const TURN_START: &str = "turn/start";
const TURN_STEER: &str = "turn/steer";
const TURN_INTERRUPT: &str = "turn/interrupt";
const MISSING_THREAD_HINTS: [&str; 3] = ["not found", "no rollout", "does not exist"];
const BUS_NETWORK: &str = "sandbox_workspace_write.network_access=true";
const STOPPED_TEXT: &str = "codex stopped";

enum Inbound {
    Order(Order),
    Pushed(Pushed),
    Stop,
}

fn missing_thread(error: &CodexError) -> bool {
    let CodexError::Refused(message) = error else {
        return false;
    };
    let message = message.to_lowercase();
    MISSING_THREAD_HINTS
        .iter()
        .any(|hint| message.contains(hint))
}

pub(crate) struct CodexChat {
    orders: Sender<Inbound>,
    running: Arc<AtomicBool>,
}

impl LiveHarness for CodexChat {
    fn order(&self, order: Order) {
        self.orders.send(Inbound::Order(order)).unwrap_or_default();
    }

    fn is_alive(&self) -> bool {
        self.running.load(Ordering::SeqCst)
    }

    fn stop(&self) {
        self.orders.send(Inbound::Stop).unwrap_or_default();
    }
}

struct Worker<S> {
    config: LiveConfig,
    sink: S,
    directory: String,
    thread: String,
    model: Option<String>,
    effort: Option<Effort>,
    mode: PermissionMode,
    host: CodexHost,
    network: bool,
    listing: Listing,
    translator: Translator,
    changes: HashMap<String, Vec<krad_domain::ToolCall>>,
}

pub(crate) fn spawn_codex(
    config: LiveConfig,
    session: &LiveSession,
    sink: impl FnMut(LiveEvent) + Send + 'static,
) -> CodexChat {
    let (orders, inbox) = channel();
    let running = Arc::new(AtomicBool::new(true));
    let alive = Arc::clone(&running);
    let session = session.clone();
    let pushed = orders.clone();
    thread::spawn(move || {
        let network = !config.bus_vars.0.is_empty();
        let mut worker = Worker {
            directory: config.runner.served_directory(&config.cwd),
            model: config.model.as_ref().map(|model| model.as_str().to_owned()),
            effort: config.effort,
            mode: config.permission_mode.unwrap_or(PermissionMode::Manual),
            host: codex_host(&config.runner),
            thread: String::new(),
            listing: Listing::default(),
            translator: Translator::default(),
            changes: HashMap::new(),
            network,
            config,
            sink,
        };
        worker.run(&session, pushed, &inbox);
        alive.store(false, Ordering::SeqCst);
    });
    CodexChat { orders, running }
}

impl<S: FnMut(LiveEvent)> Worker<S> {
    fn emit(&mut self, event: ChatEvent) {
        (self.sink)(LiveEvent::Chat(event));
    }

    fn start_server(&self, inbound: Sender<Inbound>) -> Result<AppServer, CodexError> {
        let (pushed, incoming) = channel();
        thread::spawn(move || {
            for push in incoming {
                if inbound.send(Inbound::Pushed(push)).is_err() {
                    break;
                }
            }
        });
        let overrides: Vec<String> = self
            .network
            .then(|| BUS_NETWORK.to_owned())
            .into_iter()
            .chain(self.config.tools_cli.map_or_default(|cli| {
                let variables = self.config.bus_vars.0.iter();
                krad_tools_overrides(cli, variables.map(|(name, _)| name.as_str()))
            }))
            .collect();
        AppServer::start(
            &self.config.runner,
            &self.config.cwd,
            &overrides,
            &self.config.bus_vars.0,
            pushed,
        )
    }

    fn open(&mut self, server: &AppServer, session: &LiveSession) -> Result<bool, CodexError> {
        let policy = policy(self.mode, self.network, self.host);
        let instructions = self.config.system_prompt.clone();
        let opening = |thread_id| ThreadOpen {
            thread_id,
            cwd: &self.directory,
            model: self.model.as_deref(),
            approval_policy: policy.approval,
            sandbox: policy.sandbox.into(),
            developer_instructions: instructions.as_deref(),
            exclude_turns: thread_id.is_some(),
        };
        let opened: Result<ThreadOpened, CodexError> = match session {
            LiveSession::Start(_) => server.call(THREAD_START, &opening(None)),
            LiveSession::Resume(resume) | LiveSession::Cut(ResumeCut { from: resume, .. }) => {
                server.call(THREAD_RESUME, &opening(Some(resume.as_str())))
            }
            LiveSession::Fork(resume) => server.call(THREAD_FORK, &opening(Some(resume.as_str()))),
        };
        let opened = match opened {
            Ok(opened) => opened,
            Err(error) if missing_thread(&error) => {
                let resumed = session.history().map_or("", ResumeId::as_str);
                (self.sink)(LiveEvent::Refused(ResumeRefused::missing(resumed)));
                return Ok(false);
            }
            Err(error) => return Err(error),
        };
        self.thread = opened.thread.id;
        tracing::info!(
            thread = %self.thread,
            approval_policy = ?opened.approval_policy,
            sandbox = ?opened.sandbox,
            "codex thread opened"
        );
        if let Ok(resume) = ResumeId::try_from(self.thread.clone()) {
            self.emit(ChatEvent::Session(resume));
        }
        if let Some(model) = opened.model {
            self.translator.model = Some(model.clone());
            self.model.get_or_insert(model.clone());
            self.emit(ChatEvent::Model(model));
        }
        let mode = self.mode;
        self.emit(ChatEvent::PermissionMode(mode));
        Ok(true)
    }

    fn deliver(&mut self, server: &AppServer, prompt: &Prompt) -> Result<(), CodexError> {
        let runner = &self.config.runner;
        let text = prompt.text_with_paths(|path| served_path(runner, path));
        let images = prompt
            .images()
            .map(|image| served_image(runner, image))
            .collect::<Result<Vec<String>, _>>()?;
        let input = inputs(&text, &self.listing.skills, &images);
        if let Some(turn) = self.translator.turn.as_deref() {
            return server
                .call::<_, Value>(
                    TURN_STEER,
                    &TurnSteer {
                        thread_id: &self.thread,
                        expected_turn_id: turn,
                        input,
                    },
                )
                .map(drop);
        }
        let policy = policy(self.mode, self.network, self.host);
        let model = self.model.as_deref().or(self.translator.model.as_deref());
        let effort = self.effort.map(|effort| effort.to_string());
        let collaboration_mode = model.map(|model| Collaboration {
            mode: policy.mode,
            settings: CollaborationSettings {
                model,
                reasoning_effort: effort.clone(),
                developer_instructions: None,
            },
        });
        server
            .call::<_, Value>(
                TURN_START,
                &TurnStart {
                    thread_id: &self.thread,
                    input,
                    model,
                    effort,
                    approval_policy: policy.approval,
                    sandbox_policy: policy.sandbox,
                    collaboration_mode,
                },
            )
            .map(drop)
    }

    fn handle(&mut self, server: &AppServer, order: Order) -> Result<(), CodexError> {
        match order {
            Order::Send(prompt) => return self.deliver(server, &prompt),
            Order::Interrupt => {
                if let Some(turn) = self.translator.turn.clone() {
                    server.call::<_, Value>(
                        TURN_INTERRUPT,
                        &TurnInterrupt {
                            thread_id: &self.thread,
                            turn_id: &turn,
                        },
                    )?;
                }
            }
            Order::Model(model) => {
                self.model = Some(model.as_str().to_owned());
                self.emit(ChatEvent::Model(model.as_str().to_owned()));
            }
            Order::Effort(effort) => self.effort = effort,
            Order::Mode(mode) => {
                self.mode = mode;
                self.emit(ChatEvent::PermissionMode(mode));
            }
            Order::Answer(ask, answer) => {
                let Responder::Codex { id, ask } = ask.responder else {
                    return Ok(());
                };
                match reply(&ask, &answer) {
                    Some(body) => server.answer(&id, &body),
                    None => server.refuse(&id),
                }
            }
            Order::Rewind(request) => {
                let outcome = self.rewind(server, &request);
                (self.sink)(LiveEvent::Rewound(outcome));
            }
            Order::Acp(_) => {}
        }
        Ok(())
    }

    fn pushed(&mut self, server: &AppServer, push: Pushed) {
        match push {
            Pushed::Notification { method, params } => {
                if method == ITEM_STARTED {
                    if let Ok(ItemNotice {
                        item: item @ Item::FileChange { .. },
                    }) = ItemNotice::deserialize(&params)
                    {
                        if let Item::FileChange { id, .. } = &item {
                            self.changes.insert(id.clone(), tools_of(&item));
                        }
                    }
                }
                for event in self.translator.translate(&method, &params) {
                    (self.sink)(event);
                }
            }
            Pushed::Request { id, method, params } => {
                match server_ask(id.clone(), &method, &params, &self.changes) {
                    Some(ask) => {
                        let approved = match &ask.responder {
                            Responder::Codex { ask: codex_ask, .. }
                                if auto_approve_ask(self.mode, self.host, codex_ask) =>
                            {
                                reply(codex_ask, &AskAnswer::Allow)
                            }
                            _ => None,
                        };
                        match approved {
                            Some(body) => server.answer(&id, &body),
                            None => (self.sink)(LiveEvent::Ask(Box::new(ask))),
                        }
                    }
                    None => server.refuse(&id),
                }
            }
            Pushed::Closed => {}
        }
    }

    fn run(&mut self, session: &LiveSession, inbound: Sender<Inbound>, inbox: &Receiver<Inbound>) {
        let server = match self.start_server(inbound) {
            Ok(server) => server,
            Err(error) => return self.emit(ChatEvent::Error(error.to_string())),
        };
        match self.open(&server, session) {
            Ok(true) => {}
            Ok(false) => return,
            Err(error) => return self.emit(ChatEvent::Error(error.to_string())),
        }
        self.listing = listing(&server, &self.directory);
        (self.sink)(LiveEvent::Ready(self.listing.catalog.clone()));
        if let Some(read) = self.listing.limits.take() {
            let usage = self.translator.read_limits(read);
            (self.sink)(usage);
        }
        for inbound in inbox {
            match inbound {
                Inbound::Order(order) => {
                    if let Err(error) = self.handle(&server, order) {
                        self.emit(ChatEvent::Error(error.to_string()));
                    }
                }
                Inbound::Pushed(Pushed::Closed) => {
                    let detail = server.stderr();
                    self.emit(ChatEvent::Error(format!("{STOPPED_TEXT}: {detail}")));
                    return;
                }
                Inbound::Pushed(push) => self.pushed(&server, push),
                Inbound::Stop => return,
            }
        }
    }
}

mod rewind;
#[cfg(test)]
mod tests;
mod wire;

mod artifacts;
mod events;
use chat::neighbors;
use chat::panes;
mod service;
#[cfg(test)]
use crate::runtime::connection;
use crate::{
    features::chat as chat_view,
    features::session::terminal,
    features::settings::{self as live_settings, adapter},
    runtime::chat::feed::SharedChat,
};
use krad_protocol::{AgentRef, ChatAskId, ChatCommand};
use rune::Waker;
#[cfg(test)]
use service::serve;
#[cfg(test)]
use service::serve_connected;
use service::{lookup, run};
#[cfg(test)]
use std::sync::mpsc::TryRecvError;
use std::{
    collections::HashMap,
    sync::mpsc::{channel, Receiver, Sender},
    thread::JoinHandle,
    time::Duration,
};

const BUSY_PACE: Duration = Duration::from_millis(50);
const IDLE_PACE: Duration = Duration::from_millis(200);

use chat::close_terminal;
use workspace::archive;
pub(crate) use workspace::close as close_workspace;
pub(crate) use workspace::cloud;
mod catalog;
use catalog as composer;
pub(crate) use composer::usage::{SpendRow, SpendSource};
impl<'a> composer::ModelListing<'a> {
    pub(crate) fn hint(self) -> Option<&'a str> {
        match self {
            Self::Listing => Some("Loading models…"),
            Self::Failed(message) => Some(message),
            Self::Listed | Self::Unavailable => None,
        }
    }
}

use chat::history as earlier;
use chat::images;
pub(crate) use images::MAX_IMAGES;
pub(crate) use workspace::files;
mod kraddies;
pub(crate) use chat::review_marks as marks;
mod attention;
use attention as notices;
pub(crate) use rename::Target as RenameTarget;
pub(crate) use workspace::activation;
pub(crate) use workspace::extension_tabs;
pub(crate) use workspace::remove_project;
use workspace::rename;
pub(crate) use workspace::sessions::Changed as SessionsChanged;
mod review;
pub(crate) use chat::search;
mod settings;
use chat::text_size;
use workspace::extensions;
use workspace::question;
use workspace::sign_in;
use workspace::toolchain;
mod chat;
mod variants;
mod workspace;

enum Request {
    Ask(Box<composer::asks::Ask>),
    Connect(krad_protocol::HostCommand),
    SignIn(krad_protocol::PromptId, Option<rune::SecretString>),
    Question(krad_protocol::PromptCommand),
    Cloud(Box<cloud::Job>),
    Transfer(Box<cloud::transfer::Job>),
    Usage(krad_protocol::UsageCommand),
    ChatSpend(composer::usage::ChatSpend),
    Spend(std::sync::mpsc::Sender<Result<Vec<SpendRow>, String>>),
    RefreshGit(krad_protocol::GitCommand),
    Activation(Box<activation::Job>),
    Toolchain(Box<toolchain::Job>),
    Appearance(krad_protocol::SettingsCommand),
    Mark(Box<marks::Job>),
    Rename(rename::Job),
    RemoveProject(Box<remove_project::Job>),
    CloseWorkspace(Box<close_workspace::Job>),
    Archive(Box<archive::Job>),
    CloseShell(Box<close_terminal::Job>),
    Scale(text_size::Job),
    Panes(Box<panes::Job>),
    OpenFolder(workspace::Job),
    NewMachine(Box<workspace::machines::Creating>),
    Checkout(Box<workspace::worktree::Checkout>),
    VariantTasks(crate::features::variants::TaskQuery),
    Variant(crate::features::variants::Request),
    Worktree(crate::features::variants::OpenChanges),
    Kraddie(Box<crate::features::kraddies::Action>),
    Settings(live_settings::Action),
    Review(Box<review::Job>),
    Terminal(terminal::Query),
    Seen(krad_domain::AttentionTarget),
    Observe(AgentRef, bool),
    Select(Option<AgentRef>),
    Window(AgentRef, usize),
    Search(Box<search::Job>),
    Seek(AgentRef, usize),
    Handoff(Box<krad_runtime::ChatHandoff>),
    Send(AgentRef, String),
    Tell(AgentRef, chat::subagents::Said),
    Images(images::Job),
    Interrupt(AgentRef),
    Configure(AgentRef, Box<ChatCommand>),
    ProjectFiles(Box<files::Open>),
    Extension(extensions::Job),
    Save(Box<crate::features::drafts::Save>),
    Prepare(Box<creation::templates::Prepare>),
    Create(Box<creation::Job>),
    Answer(AgentRef, ChatAskId, Box<ChatCommand>),
    Models(krad_protocol::HarnessSpot, composer::Key),
}

enum Update {
    SignIn(sign_in::Change),
    Question(question::Change),
    Extension(crate::runtime::extensions::Change),
    ProfileDir(std::path::PathBuf),
    AppearanceResult(Result<(), String>),
    Marks(marks::Changed),
    Sessions(SessionsChanged),
    Variant(crate::features::variants::Update),
    Worktree(Box<variants::Opened>),
    Kraddie(Box<kraddies::Change>),
    Artifact(crate::features::artifacts::News),
    Settings(adapter::Update),
    Inbox(notices::Inbox),
    Connected,
    CommandFinished(AgentRef, Result<(), String>),
    Answered(AgentRef, ChatAskId, Result<(), String>),
    ReadOnly(String),
    Failed(AgentRef, String),
    Delivered(AgentRef, Result<(), String>),
    Told(AgentRef, Result<(), String>),
    Neighbor(Box<SharedChat>),
    Chat(Box<SharedChat>),
    Page(AgentRef, usize, Result<krad_protocol::ChatPage, String>),
    Composer(Box<composer::Catalog>),
    ImageAttached(AgentRef, krad_domain::ChatImage),
    AttachFailed(AgentRef, Option<u64>, String),
    ModelsRefused(composer::Key, String),
}

struct Link {
    send: Sender<Request>,
    receive: Receiver<Update>,
    worker: Option<JoinHandle<()>>,
}

#[derive(Default, Clone, Copy, PartialEq, Eq)]
enum Phase {
    #[default]
    Running,
    Quitting,
}

#[derive(Default)]
pub(crate) struct Bridge {
    neighbors: HashMap<AgentRef, neighbors::Neighbor>,
    prompts: Vec<krad_protocol::HostPrompt>,
    questions: Vec<krad_protocol::PendingPrompt>,
    extensions: Vec<crate::runtime::extensions::Change>,
    pub(crate) profile_dir: Option<std::path::PathBuf>,
    pub(crate) marks: Vec<marks::Changed>,
    pub(crate) sessions: Vec<SessionsChanged>,
    variants: variants::Pending,
    companions: Vec<kraddies::Change>,
    pub(crate) artifacts: Vec<crate::features::artifacts::News>,
    settings: Vec<adapter::Update>,
    settings_offline: bool,
    appearance_error: Option<String>,
    review: review::Review,
    pub(crate) inbox: notices::Inbox,
    wake: Option<Waker>,
    link: Option<Link>,
    phase: Phase,
    offline: Option<String>,
    connected: bool,
    active: Option<AgentRef>,
    saved_chat: Option<AgentRef>,
    summary: Option<std::sync::Arc<SharedChat>>,
    problem: Option<String>,
    drafts: HashMap<AgentRef, chat_view::Model>,
    answering: HashMap<AgentRef, ChatAskId>,
    errors: HashMap<AgentRef, String>,
    tells: chat::subagents::Tells,
    composer: composer::Shown,
    reading: Vec<earlier::Reading>,
    attached: HashMap<AgentRef, images::Attached>,
    images_supported: bool,
    #[cfg(test)]
    archive_agents: Option<Vec<(krad_domain::AcpAgentId, String)>>,
}

impl Bridge {
    pub(crate) fn poll_settings(&mut self, model: &mut live_settings::Model) -> bool {
        if let Some(reason) = &self.offline {
            self.settings.clear();
            if self.settings_offline {
                return false;
            }
            model.set_read_only(reason.clone());
            self.settings_offline = true;
            return true;
        }
        if !self.connected {
            return false;
        }
        if std::mem::take(&mut self.settings_offline) {
            model.reconnect();
        }
        let changed = !self.settings.is_empty();
        for update in self.settings.drain(..) {
            model.apply(update);
        }
        while let Some(action) = model.take_action() {
            if self
                .link
                .as_ref()
                .is_none_or(|link| link.send.send(Request::Settings(action)).is_err())
            {
                model.set_read_only("Runtime unavailable");
                return true;
            }
        }
        changed
    }
    pub(crate) fn waker(&self) -> Option<Waker> {
        self.wake.clone()
    }

    pub(crate) fn enable(&mut self, wake: Waker) {
        self.wake = Some(wake);
    }
    #[cfg(test)]
    pub(crate) fn disconnected() -> Self {
        Self {
            offline: Some("Profile in use".into()),
            ..Self::default()
        }
    }
    pub(crate) fn retry(&mut self) {
        self.offline = None;
    }
    fn start(&mut self, wake: Waker) {
        let (send, input) = channel();
        let (output, receive) = channel();
        let worker = std::thread::Builder::new()
            .name("rune-runtime".into())
            .spawn(move || {
                let emit = |event| {
                    if output.send(event).is_ok() {
                        wake();
                    }
                };
                if let Err(error) = run(&input, emit) {
                    emit(Update::ReadOnly(error));
                }
            });
        match worker {
            Ok(worker) => {
                self.link = Some(Link {
                    send,
                    receive,
                    worker: Some(worker),
                });
            }
            Err(error) => self.offline = Some(error.to_string()),
        }
    }
    pub(crate) fn give_up(&mut self) -> Option<JoinHandle<()>> {
        self.phase = Phase::Quitting;
        let Link {
            send,
            receive,
            worker,
        } = self.link.take()?;
        drop((send, receive));
        worker
    }
    pub(crate) fn keep_switch_draft(
        &mut self,
        current: &mut chat_view::Model,
        key: &AgentRef,
        handoff: &mut chat_view::start::Model,
    ) {
        let draft = if self.active.as_ref() == Some(key) || self.saved_chat.as_ref() == Some(key) {
            Some(current)
        } else {
            self.drafts.get_mut(key)
        };
        if let Some(model) = draft {
            model.voice = std::mem::take(&mut handoff.voice);
            if !model.sending() && model.draft_text() != handoff.draft.text {
                model.restore_draft(handoff.draft.text.clone());
            }
        }
    }

    pub(crate) fn handoff(&self, change: krad_runtime::ChatHandoff) -> bool {
        self.connected
            && !self.read_only()
            && self.active.as_ref() == Some(&change.chat)
            && self
                .link
                .as_ref()
                .is_some_and(|link| link.send.send(Request::Handoff(Box::new(change))).is_ok())
    }
    pub(crate) fn submit(
        &mut self,
        key: Option<AgentRef>,
        text: String,
        pictures: &[String],
    ) -> bool {
        let Some(key) = key.filter(|k| self.active.as_ref() == Some(k)) else {
            return false;
        };
        let idle = self
            .summary
            .as_ref()
            .is_some_and(|chat| !chat.state.working && chat.asks.is_empty());
        let Some(attached) = self.images_to_send(&key, pictures).filter(|_| idle) else {
            return false;
        };
        let request = if attached.is_empty() {
            Request::Send(key.clone(), text)
        } else {
            Request::Images(images::Job::Send(key.clone(), text, attached))
        };
        self.link
            .as_ref()
            .is_some_and(|link| link.send.send(request).is_ok())
    }
    pub(crate) fn interrupt(&self, key: Option<AgentRef>) {
        if let (Some(key), Some(link), Some(summary)) = (key, &self.link, &self.summary) {
            if summary.tail.chat == key && summary.state.working {
                let _ = link.send.send(Request::Interrupt(key));
            }
        }
    }
    pub(crate) fn connected(&self) -> bool {
        self.connected
    }
    pub(crate) fn terminal(&self, mut query: terminal::Query) -> bool {
        query.profile_dir.clone_from(&self.profile_dir);
        query.wake.clone_from(&self.wake);
        self.connected
            && self
                .link
                .as_ref()
                .is_some_and(|link| link.send.send(Request::Terminal(query)).is_ok())
    }
    pub(crate) fn save(&self, job: crate::features::drafts::Save) -> bool {
        self.connected
            && self
                .link
                .as_ref()
                .is_some_and(|link| link.send.send(Request::Save(Box::new(job))).is_ok())
    }
    pub(crate) fn chat_failed(&self) -> bool {
        self.summary.is_none() && self.problem.is_some()
    }
    pub(crate) fn read_only(&self) -> bool {
        self.offline.is_some()
    }
    #[cfg(test)]
    pub(crate) fn linked(&self) -> bool {
        self.link.is_some()
    }
    pub(crate) fn answer(&mut self, key: Option<AgentRef>, command: ChatCommand) -> bool {
        let Some(key) = key.filter(|k| self.active.as_ref() == Some(k)) else {
            return false;
        };
        let Some(ask) = self.summary.as_ref().and_then(|chat| chat.asks.first()) else {
            return false;
        };
        if ask.chat != key {
            return false;
        }
        self.queue_answer(ask.clone(), command)
    }
}

pub(crate) use chat::beside::Shown as Beside;
use chat::creation;
#[cfg(test)]
pub(crate) use chat::subagents::Told;
pub(crate) use creation::templates::{Launch as SessionLaunch, Plan as TemplatePlan};
#[cfg(test)]
#[path = "../../tests/flows/bridge/suite.rs"]
mod tests;
pub(crate) use creation::Created;

use super::Problem;
use crate::ui::Load;
use krad_domain::{ExtensionEntry, JavaEngine, ProblemSeverity, ServerRuntimePaths};
use krad_extensions::{trusted_manifest_folders, BundledManifest, LanguageTools};
use krad_host::HostLink;
use krad_lsp::{DocumentChange, LanguageServer};
use rune::Tx;
use std::{
    collections::{HashMap, HashSet},
    path::{Path, PathBuf},
    sync::{
        mpsc::{channel, Receiver, Sender},
        Arc,
    },
    time::{Duration, Instant},
};

mod adapter;
mod scoped;
use scoped::Key as ServerPlan;
mod document;
mod fixes;
mod install;
mod server;
mod sync;
#[cfg(test)]
#[path = "../../../tests/flows/editor_lsp/suite.rs"]
mod tests;

use document::Held;
#[cfg(test)]
pub(crate) use document::Stamp;
pub(crate) use document::{DraftChange, DraftRevision};
pub(crate) use fixes::{FixRefused, FixState, QuickFix};
pub(super) use install::Notice;
use server::{Event, Launch, Message, Reply, StartId};

struct WakeEditor(rune::Waker);

impl std::task::Wake for WakeEditor {
    fn wake(self: Arc<Self>) {
        (self.0)();
    }
}

pub(super) fn server_waker(wake: rune::Waker) -> std::task::Waker {
    Arc::new(WakeEditor(wake)).into()
}

const EVENT_POLL: Duration = Duration::from_millis(120);
const TOOLS_FAILED: &str = "Language servers are off";

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct LanguageSetup {
    pub(crate) project: (String, PathBuf),
    pub(crate) link: HostLink,
    pub(crate) timeout: Duration,
    pub(crate) config_dir: PathBuf,
    pub(crate) extensions: Vec<ExtensionEntry>,
    pub(crate) java_engine: JavaEngine,
    pub(crate) server_runtimes: ServerRuntimePaths,
}

impl LanguageSetup {
    pub(crate) fn local(
        environment: &str,
        root: &Path,
        config: &Path,
        settings: &krad_domain::Settings,
    ) -> Self {
        Self {
            project: (environment.to_owned(), root.to_owned()),
            link: HostLink::Local,
            config_dir: config.to_owned(),
            timeout: settings.host_timeouts.command.duration(),
            extensions: settings.extensions.clone(),
            java_engine: settings.java_engine,
            server_runtimes: settings.server_runtimes.clone(),
        }
    }

    #[must_use]
    pub(crate) fn on(mut self, link: HostLink) -> Self {
        self.link = link;
        self
    }

    fn bundled(&self) -> Vec<BundledManifest> {
        match self.java_engine {
            JavaEngine::IntelliJ => vec![BundledManifest::IntellijJava],
            JavaEngine::Jdtls => Vec::new(),
        }
    }

    pub(crate) fn load(&self) -> Result<Arc<LanguageTools>, String> {
        self.tools().map(Arc::new)
    }

    fn tools(&self) -> Result<LanguageTools, String> {
        let folders = trusted_manifest_folders(&self.config_dir, &self.extensions);
        LanguageTools::load_with(&self.config_dir, &folders, &self.bundled())
            .map_err(|error| error.to_string())
    }
}

enum Slot {
    Starting {
        start: StartId,
        server: Option<Box<LanguageServer>>,
    },
    Running {
        start: StartId,
        server: Box<LanguageServer>,
        pulls: bool,
        roots: Arc<adapter::Roots>,
    },
    Unavailable(install::Missing),
    Failed(String),
}

impl Slot {
    const fn start(&self) -> Option<StartId> {
        match self {
            Self::Starting { start, .. } | Self::Running { start, .. } => Some(*start),
            Self::Unavailable(_) | Self::Failed(_) => None,
        }
    }

    fn notice(&self) -> Option<Problem> {
        let (severity, message) = match self {
            Self::Unavailable(missing) => (ProblemSeverity::Info, &missing.message),
            Self::Failed(message) => (ProblemSeverity::Error, message),
            Self::Starting { .. } | Self::Running { .. } => return None,
        };
        Some(Problem {
            severity,
            message: message.clone(),
            path: None,
            line: None,
        })
    }
}

#[derive(Clone)]
struct Target {
    plan: ServerPlan,
    language: String,
}

enum Life {
    Closed,
    Reading(Load<String>),
    Open(Held),
    Reverting(Load<String>),
    Unreadable,
}

impl Life {
    const fn shared(&self) -> bool {
        matches!(self, Self::Open(_) | Self::Reverting(_))
    }
}

struct Document {
    target: Option<Target>,
    life: Life,
}

struct Inbox<T> {
    send: Sender<T>,
    receive: Receiver<T>,
}

impl<T> Default for Inbox<T> {
    fn default() -> Self {
        let (send, receive) = channel();
        Self { send, receive }
    }
}

#[derive(Default)]
pub(super) struct LanguageServers {
    setup: Option<LanguageSetup>,
    tools: Load<Arc<LanguageTools>>,
    resolving: HashMap<PathBuf, Load<krad_domain::ToolchainScope>>,
    slots: HashMap<ServerPlan, Slot>,
    documents: HashMap<PathBuf, Document>,
    store: adapter::Store<ServerPlan>,
    last_start: StartId,
    pending: Vec<server::Pending>,
    inbox: Inbox<Message>,
    pub(super) waker: Option<std::task::Waker>,
    drafts: document::Drafts,
    edits: Inbox<DraftChange>,
    diagnosed: fixes::Diagnosed,
    fixing: Option<fixes::Fixing>,
    last_ask: fixes::FixAsk,
    install: install::Install,
    dismissed: HashSet<String>,
}

impl LanguageServers {
    pub(super) fn use_setup(&mut self, setup: Option<LanguageSetup>) -> bool {
        if self.setup == setup {
            return false;
        }
        self.leave_project();
        self.drafts = document::Drafts::default();
        self.edits = Inbox::default();
        self.install = install::Install::default();
        self.dismissed.clear();
        self.tools = Load::Idle;
        if let Some(setup) = &setup {
            let loading = setup.clone();
            self.tools.start(move || loading.load());
        }
        self.setup = setup;
        true
    }

    pub(super) fn draft_sink(&self) -> Sender<DraftChange> {
        self.edits.send.clone()
    }

    pub(super) fn leave_project(&mut self) -> bool {
        let had = !self.slots.is_empty() || !self.documents.is_empty();
        self.pending.clear();
        self.resolving.clear();
        self.inbox = Inbox::default();
        self.slots.clear();
        self.documents.clear();
        self.diagnosed.clear();
        self.fixing = None;
        self.store.clear() || had
    }

    pub(super) fn problems(&self) -> Vec<Problem> {
        let tools = match &self.tools {
            Load::Failed(reason) => Some(Problem {
                severity: ProblemSeverity::Warning,
                message: format!("{TOOLS_FAILED}: {reason}"),
                path: None,
                line: None,
            }),
            _ => None,
        };
        let mut notices: Vec<Problem> = self.slots.values().filter_map(Slot::notice).collect();
        notices.sort_by(|a, b| a.message.cmp(&b.message));
        tools
            .into_iter()
            .chain(notices)
            .chain(self.store.problems())
            .collect()
    }

    pub(super) fn poll<'a>(
        &mut self,
        root: &Path,
        open: impl Iterator<Item = &'a Path>,
        tx: &mut Tx,
    ) -> Option<Vec<Problem>> {
        self.setup.as_ref()?;
        let now = Instant::now();
        let mut changed = self.receive_drafts(root, now);
        changed |= self.poll_install(tx);
        changed |= self.tools.poll(tx) && matches!(self.tools, Load::Failed(_));
        let Load::Ready(tools) = &self.tools else {
            return changed.then(|| self.problems());
        };
        let tools = Arc::clone(tools);
        changed |= self.follow_documents(&tools, root, open, tx);
        changed |= self.receive();
        if let Some(delay) = self.pending.iter().filter_map(|task| task.delay(now)).min() {
            tx.wake_after(delay);
        }
        let (synced, wait) = self.sync_documents(root, tx, now);
        changed |= synced;
        if let Some(wait) = wait {
            tx.wake_after(wait);
        }
        if self.waker.is_none() && self.slots.values().any(|slot| slot.start().is_some()) {
            tx.wake_after(EVENT_POLL);
        }
        changed.then(|| self.problems())
    }

    fn reply(&self, plan: &ServerPlan, start: StartId) -> Reply {
        Reply {
            plan: plan.clone(),
            start,
            events: self.inbox.send.clone(),
            waker: self.waker.clone(),
        }
    }

    pub(super) fn forget_missing(&mut self, path: &Path) {
        self.forget_fixes_at(path);
        self.store.forget_path(path);
    }

    fn close(&mut self, root: &Path, path: &Path) -> bool {
        let Some(document) = self.documents.remove(path) else {
            return false;
        };
        let running = document
            .target
            .filter(|_| document.life.shared())
            .and_then(|target| match self.slots.get(&target.plan) {
                Some(Slot::Running { server, .. }) => Some(server),
                _ => None,
            });
        if let Some(server) = running {
            server
                .client
                .document(DocumentChange::Closed {
                    path: root.join(path),
                })
                .unwrap_or_default();
        }
        self.pending
            .retain(|task| task.path.as_deref() != Some(path));
        self.forget_fixes_at(path);
        self.store.forget_path(path)
    }

    fn ensure_server(
        &mut self,
        tools: &Arc<LanguageTools>,
        root: &Path,
        plan: &ServerPlan,
    ) -> bool {
        if self.slots.contains_key(plan) {
            return false;
        }
        let Some(setup) = &self.setup else {
            return false;
        };
        let start = self.last_start.next();
        self.last_start = start;
        let launch = Launch {
            search: super::toolchains::Search {
                tools: Arc::clone(tools),
                config: setup.config_dir.clone(),
                timeout: setup.timeout,
                link: setup.link.clone(),
            },
            root: root.to_path_buf(),
            chosen: setup.server_runtimes.clone(),
            reply: self.reply(plan, start),
        };
        let slot = match server::spawn(launch) {
            Ok(()) => Slot::Starting {
                start,
                server: None,
            },
            Err(error) => Slot::Failed(format!("{}: {error}", plan.server.package)),
        };
        let failed = slot.start().is_none();
        self.slots.insert(plan.clone(), slot);
        failed
    }

    fn receive(&mut self) -> bool {
        let mut changed = self.drain_messages();
        let now = std::time::Instant::now();
        let waker = self.waker.as_ref().unwrap_or(std::task::Waker::noop());
        self.pending.retain_mut(|task| task.waiting(now, waker));
        changed |= self.drain_messages();
        changed
    }

    fn drain_messages(&mut self) -> bool {
        let mut changed = false;
        while let Ok(message) = self.inbox.receive.try_recv() {
            changed |= self.apply(message);
        }
        changed
    }

    fn apply(&mut self, message: Message) -> bool {
        let Message { plan, start, event } = message;
        let Some(slot) = self.slots.get_mut(&plan) else {
            return false;
        };
        if slot.start() != Some(start) {
            return false;
        }
        match event {
            Event::Pending(task) => {
                if let Some(path) = &task.path {
                    if !self.documents.contains_key(path) {
                        return false;
                    }
                    self.pending
                        .retain(|old| old.start != start || old.path != task.path);
                }
                self.pending.push(task);
                false
            }
            Event::Spawned(spawned) => {
                if let Slot::Starting { server, .. } = slot {
                    *server = Some(spawned);
                }
                false
            }
            Event::Ready { pulls, roots } => {
                let Slot::Starting {
                    server: Some(server),
                    ..
                } = std::mem::replace(slot, Slot::Failed(String::new()))
                else {
                    *slot = Slot::Failed(format!("{} did not start", plan.server.package));
                    return true;
                };
                *slot = Slot::Running {
                    start,
                    server,
                    pulls,
                    roots,
                };
                false
            }
            Event::Unavailable(reason) => self.settle(&plan, Slot::Unavailable(reason)),
            Event::Failed(reason) => self.settle(&plan, Slot::Failed(reason)),
            Event::Diagnostics { path, diagnostics } => {
                let problems = adapter::problems(&path, &diagnostics);
                self.diagnosed.set(plan.clone(), path.clone(), diagnostics);
                self.store.set(plan, path, problems)
            }
            Event::Fixes { ask, found } => self.offered(ask, found),
        }
    }

    fn settle(&mut self, plan: &ServerPlan, slot: Slot) -> bool {
        if let Some(start) = self.slots.get(plan).and_then(Slot::start) {
            self.pending.retain(|task| task.start != start);
        }
        self.slots.insert(plan.clone(), slot);
        for document in self.documents.values_mut() {
            if document
                .target
                .as_ref()
                .is_some_and(|target| target.plan == *plan)
            {
                document.life = Life::Closed;
            }
        }
        self.abandon_fixes_of(plan);
        self.store.forget_source(plan);
        true
    }
}

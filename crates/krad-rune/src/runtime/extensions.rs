mod calls;
mod events;
mod launch;
mod lifecycle;
mod machines;
mod menus;
mod questions;
mod records;
mod terminals;
#[cfg(test)]
mod tests;
mod titlebar;
mod tools;
mod views;
pub(crate) mod wire;

use crate::features::extension_view::{OpenId, RowsWanted};
use futures::executor::block_on;
use krad_domain::{
    EnvironmentName, EventRecord, ExtensionEntry, ExtensionId, ExtensionSettings, ExtensionTab,
    PromptReply, PromptSpec, ServerRuntimePaths, ShownExtensionViews, TerminalId,
};
use krad_extensions::api::manifest::{ExtensionManifest, KeybindingContribution};
use krad_extensions::api::protocol::{
    AppEventKind, CommandTarget, ExecuteCommand, ExecuteCommandParams, FilePosition, GroupInfo,
    ProgressParams, RowsResult,
};
use krad_extensions::api::view::{Node, Tone};
use krad_extensions::api::{QualifiedCommand, TerminalHandle};
use krad_extensions::program::{CallId, ProgramConnection, ProgramEvent, RestartPolicy};
use krad_host::{HostLink, MachineChannel};
use krad_runtime::Delegated;
use krad_store::Secrets;
use rune::Waker;
use std::collections::{BTreeSet, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{sync_channel, Receiver, SyncSender};
use std::sync::Arc;
use std::time::{Duration, Instant};

pub(crate) use launch::Program;
use launch::{Failure, Programs, Start};
use lifecycle::{slot_key, Slot};
pub(crate) use lifecycle::{Activity, Phase, Status};
pub(crate) use machines::{HostKind, MachineChoice};
pub(crate) use menus::{MenuEntry, MenuPlace};
pub(crate) use questions::{Listener, QuestionId};
use records::Record;
pub(crate) use terminals::{TerminalRequest, TerminalSpot};
pub(crate) use titlebar::{Button, ItemId};
pub(crate) use tools::{SessionPlace, ToolSettings};
use views::Views;
pub(crate) use views::{Content, Dock, DockItem, TabPlace};

const MESSAGE_QUEUE: usize = 256;
const MESSAGES_PER_POLL: usize = 128;
const JOB_THREAD: &str = "rune-extension-job";
const NO_SUCH_COMMAND: &str = "no enabled extension declares that command";
const NOT_CONNECTED: &str = "Connect to the workspace to run this extension.";

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(crate) struct SlotKey {
    pub(crate) extension: ExtensionId,
    pub(crate) environment: Option<EnvironmentName>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct RunId(u64);

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Place {
    pub(crate) name: EnvironmentName,
    pub(crate) title: String,
    pub(crate) host: krad_domain::Host,
    pub(crate) is_ready: bool,
    pub(crate) groups: Vec<GroupInfo>,
    pub(crate) tabs: Vec<TabPlace>,
    pub(crate) terminals: Vec<TerminalId>,
    pub(crate) sessions: Vec<SessionPlace>,
    pub(crate) shown: ShownExtensionViews,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct World {
    pub(crate) active: Option<EnvironmentName>,
    pub(crate) active_root: Option<PathBuf>,
    pub(crate) places: Vec<Place>,
    pub(crate) active_file: Option<PathBuf>,
}

impl World {
    fn place(&self, name: &EnvironmentName) -> Option<&Place> {
        self.places.iter().find(|place| place.name == *name)
    }

    fn active_place(&self) -> Option<&Place> {
        self.place(self.active.as_ref()?)
    }
}

pub(crate) type LinkReply = Receiver<Result<HostLink, String>>;
pub(crate) type Reach<'a> = &'a dyn Fn(&Place) -> Option<LinkReply>;

pub(crate) enum Change {
    Settings {
        entries: Vec<ExtensionEntry>,
        runtimes: ServerRuntimePaths,
        tools: ToolSettings,
    },
    AppEvent(Box<EventRecord>),
    AgentAsked(Box<Delegated>),
    MachineWanted(EnvironmentName),
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Effect {
    Toast {
        extension: String,
        tone: Tone,
        message: String,
    },
    Progress {
        key: SlotKey,
        extension: String,
        params: ProgressParams,
    },
    Stopped(SlotKey),
    ViewOpened,
    ShowDocked(Dock, EnvironmentName),
    OpenTab {
        environment: EnvironmentName,
        tab: ExtensionTab,
        title: String,
    },
    ShowTab {
        environment: EnvironmentName,
        terminal: TerminalId,
    },
    CloseTab {
        environment: EnvironmentName,
        terminal: TerminalId,
    },
    RememberViews {
        environment: EnvironmentName,
        shown: ShownExtensionViews,
    },
    OpenFile {
        key: SlotKey,
        call: CallId,
        path: PathBuf,
        position: Option<FilePosition>,
    },
    OpenTerminal {
        handle: TerminalHandle,
        request: Box<TerminalRequest>,
        spot: TerminalSpot,
    },
    WriteTerminal {
        environment: EnvironmentName,
        terminal: TerminalId,
        text: String,
    },
    Ask {
        question: QuestionId,
        spec: Box<PromptSpec>,
    },
    WatchCodeHosts(bool),
    HandChannel {
        environment: EnvironmentName,
        channel: Result<MachineChannel, String>,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct PaletteCommand {
    pub(crate) title: String,
    pub(crate) extension: String,
    pub(crate) command: QualifiedCommand,
}

enum Message {
    Loaded {
        load: u64,
        records: Vec<Record>,
        values: Option<ExtensionSettings>,
    },
    Marked(Vec<SlotKey>),
    Spawned {
        key: SlotKey,
        run: RunId,
        program: Program,
    },
    Ready {
        key: SlotKey,
        run: RunId,
    },
    Refused {
        key: SlotKey,
        run: RunId,
        failure: Failure,
    },
    Program {
        key: SlotKey,
        run: RunId,
        event: ProgramEvent,
    },
    CommandFailed {
        extension: ExtensionId,
        problem: String,
    },
    Rendered {
        id: OpenId,
        result: Result<Box<Node>, String>,
    },
    Rows {
        id: OpenId,
        wanted: RowsWanted,
        result: Option<RowsResult>,
    },
    Answered {
        id: QuestionId,
        reply: Option<PromptReply>,
    },
    Installed {
        key: SlotKey,
        run: RunId,
        result: Result<(), Failure>,
    },
}

enum Work {
    Command(ExecuteCommandParams),
    Tool(tools::ToolCall),
    Machine(machines::MachineCall),
}

#[derive(Clone)]
struct Post {
    sender: SyncSender<Message>,
    waker: Option<Waker>,
}

impl Post {
    fn send(&self, message: Message) -> bool {
        let is_sent = self.sender.send(message).is_ok();
        if let Some(waker) = self.waker.as_ref().filter(|_| is_sent) {
            waker();
        }
        is_sent
    }
}

fn in_background(work: impl FnOnce() + Send + 'static) {
    let spawned = std::thread::Builder::new()
        .name(JOB_THREAD.to_owned())
        .spawn(work);
    if let Err(error) = spawned {
        tracing::warn!(%error, "extension job could not start");
    }
}

pub(crate) struct Host {
    dir: Option<PathBuf>,
    secrets: Secrets,
    starter: Arc<dyn Start>,
    post: Post,
    inbox: Receiver<Message>,
    entries: Vec<ExtensionEntry>,
    runtimes: ServerRuntimePaths,
    load: u64,
    loaded: u64,
    is_stale: bool,
    records: Vec<Record>,
    values: Option<ExtensionSettings>,
    world: World,
    wanted: HashSet<SlotKey>,
    marked: HashSet<(ExtensionId, PathBuf)>,
    slots: HashMap<SlotKey, Slot>,
    restarts: HashMap<SlotKey, RestartPolicy>,
    installs: Vec<SlotKey>,
    last_run: RunId,
    subscriptions: HashMap<SlotKey, BTreeSet<AppEventKind>>,
    watches_code_hosts: bool,
    titlebar: titlebar::Titlebar,
    views: Views,
    questions: questions::Questions,
    terminals: terminals::Terminals,
    tools: tools::Tools,
    machines: machines::Machines,
    toasted: HashMap<SlotKey, Instant>,
    effects: Vec<Effect>,
    has_more: bool,
}

impl Default for Host {
    fn default() -> Self {
        Self::with(Arc::new(Programs), Secrets::system())
    }
}

impl Host {
    fn with(starter: Arc<dyn Start>, secrets: Secrets) -> Self {
        let (sender, inbox) = sync_channel(MESSAGE_QUEUE);
        Self {
            dir: None,
            secrets,
            starter,
            post: Post {
                sender,
                waker: None,
            },
            inbox,
            entries: Vec::new(),
            runtimes: ServerRuntimePaths::default(),
            load: 0,
            loaded: 0,
            is_stale: false,
            records: Vec::new(),
            values: None,
            world: World::default(),
            wanted: HashSet::new(),
            marked: HashSet::new(),
            slots: HashMap::new(),
            restarts: HashMap::new(),
            installs: Vec::new(),
            last_run: RunId::default(),
            subscriptions: HashMap::new(),
            watches_code_hosts: false,
            titlebar: titlebar::Titlebar::default(),
            views: Views::default(),
            questions: questions::Questions::default(),
            terminals: terminals::Terminals::default(),
            tools: tools::Tools::default(),
            machines: machines::Machines::default(),
            toasted: HashMap::new(),
            effects: Vec::new(),
            has_more: false,
        }
    }

    pub(crate) fn settle(&mut self, dir: &Path, waker: Option<Waker>) {
        if self.dir.as_deref() != Some(dir) {
            self.dir = Some(dir.to_owned());
        }
        if self.post.waker.is_none() {
            self.post.waker = waker;
        }
    }

    pub(crate) fn change(&mut self, change: Change) {
        match change {
            Change::Settings {
                entries,
                runtimes,
                tools,
            } => {
                self.runtimes = runtimes;
                self.tools.set(tools);
                if self.entries != entries {
                    self.entries = entries;
                    self.is_stale = true;
                }
            }
            Change::AppEvent(record) => self.announce_app_event(&record),
            Change::AgentAsked(asked) => self.tools.ask(*asked),
            Change::MachineWanted(environment) => self.machines.want(environment),
        }
    }

    pub(crate) fn is_idle(&self) -> bool {
        self.records.is_empty()
            && self.slots.is_empty()
            && !self.is_stale
            && self.tools.is_quiet()
            && self.machines.is_quiet()
            && self.loaded == self.load
    }

    fn is_loaded(&self) -> bool {
        self.tools.are_settled() && !self.is_stale && self.loaded == self.load
    }

    pub(crate) fn poll(&mut self, now: Instant, world: World, reach: Reach) -> bool {
        self.reload();
        let mut changed = false;
        self.has_more = true;
        for _ in 0..MESSAGES_PER_POLL {
            let Ok(message) = self.inbox.try_recv() else {
                self.has_more = false;
                break;
            };
            self.receive(message, now);
            changed = true;
        }
        let moved = self.look_at(world);
        self.answer_tools();
        self.connect_machines();
        let changed = self.reconcile(now, reach) | moved | changed;
        let changed = self.settle_views() | changed;
        self.settle_terminals();
        self.hand_channels();
        self.advance_views(now);
        changed
    }

    pub(crate) fn due(&self, now: Instant) -> Option<Duration> {
        if self.has_more {
            return Some(Duration::ZERO);
        }
        self.slots
            .values()
            .filter_map(Slot::rests_until)
            .map(|until| until.saturating_duration_since(now))
            .chain(self.view_step(now))
            .min()
    }

    pub(crate) fn take_effects(&mut self) -> Vec<Effect> {
        std::mem::take(&mut self.effects)
    }

    fn receive(&mut self, message: Message, now: Instant) {
        match message {
            Message::Loaded {
                load,
                records,
                values,
            } => {
                if self.values.is_none() {
                    self.values = values;
                }
                if load == self.load {
                    self.loaded = load;
                    self.replace_records(records);
                }
            }
            Message::Marked(keys) => self.wanted.extend(keys),
            Message::Spawned { key, run, program } => self.spawned(&key, run, program),
            Message::Ready { key, run } => self.ready(&key, run),
            Message::Refused { key, run, failure } => self.refused(&key, run, failure),
            Message::Program { key, run, event } => {
                if self.slots.get(&key).and_then(Slot::run) != Some(run) {
                    return;
                }
                match event {
                    ProgramEvent::Call { id, call } => self.call(&key, id, call),
                    ProgramEvent::Notice(notice) => self.notice(&key, notice, now),
                    ProgramEvent::Stopped => self.stopped(&key, now),
                }
            }
            Message::CommandFailed { extension, problem } => {
                self.toast(&extension, Tone::Error, problem);
            }
            Message::Rendered { id, result } => self.show_view(id, result, now),
            Message::Rows { id, wanted, result } => self.show_rows(id, &wanted, result, now),
            Message::Answered { id, reply } => self.answered(id, reply),
            Message::Installed { key, run, result } => self.installed(&key, run, result),
        }
    }

    fn record(&self, id: &ExtensionId) -> Option<&Record> {
        self.records.iter().find(|record| record.entry.id == *id)
    }

    fn manifest(&self, id: &ExtensionId) -> Option<&ExtensionManifest> {
        self.record(id)?.manifest()
    }

    fn manifests(&self) -> impl Iterator<Item = &ExtensionManifest> {
        self.records.iter().filter_map(Record::manifest)
    }

    fn folder(&self, id: &ExtensionId) -> Option<PathBuf> {
        self.record(id)?.folder().map(Path::to_owned)
    }

    fn title_of(&self, id: &ExtensionId) -> String {
        self.manifest(id)
            .map_or_else(|| id.to_string(), |manifest| manifest.name.clone())
    }

    fn connection(&self, key: &SlotKey) -> Option<&ProgramConnection> {
        self.slots.get(key)?.connection()
    }

    fn running(&self) -> impl Iterator<Item = (&SlotKey, &ProgramConnection)> {
        self.slots.iter().filter_map(|(key, slot)| match slot {
            Slot::Running { program, .. } => Some((key, &program.connection)),
            _ => None,
        })
    }

    fn toast(&mut self, extension: &ExtensionId, tone: Tone, message: String) {
        let extension = self.title_of(extension);
        self.effects.push(Effect::Toast {
            extension,
            tone,
            message,
        });
    }

    pub(crate) fn commands(&self) -> Vec<PaletteCommand> {
        self.manifests()
            .flat_map(|manifest| {
                manifest
                    .contributes
                    .commands
                    .iter()
                    .map(|command| PaletteCommand {
                        title: command.title.clone(),
                        extension: manifest.name.clone(),
                        command: QualifiedCommand {
                            extension: manifest.id.clone(),
                            command: command.id.clone(),
                        },
                    })
            })
            .collect()
    }

    pub(crate) fn shortcuts(
        &self,
    ) -> impl Iterator<Item = (QualifiedCommand, &KeybindingContribution)> {
        self.manifests().flat_map(|manifest| {
            manifest.contributes.keybindings.iter().map(|binding| {
                let command = QualifiedCommand {
                    extension: manifest.id.clone(),
                    command: binding.command.clone(),
                };
                (command, binding)
            })
        })
    }

    pub(crate) fn run_command(
        &mut self,
        command: QualifiedCommand,
        target: Option<CommandTarget>,
    ) -> Result<(), &'static str> {
        self.run_command_from(None, command, target)
    }

    fn run_command_from(
        &mut self,
        environment: Option<&EnvironmentName>,
        command: QualifiedCommand,
        target: Option<CommandTarget>,
    ) -> Result<(), &'static str> {
        let environment = environment.or(self.world.active.as_ref());
        let key = self
            .manifest(&command.extension)
            .filter(|manifest| {
                manifest
                    .contributes
                    .commands
                    .iter()
                    .any(|declared| declared.id == command.command)
            })
            .and_then(|manifest| slot_key(manifest, environment))
            .ok_or(NO_SUCH_COMMAND)?;
        if !self.can_run(&key) {
            self.toast(&key.extension, Tone::Warning, NOT_CONNECTED.to_owned());
            return Err(NOT_CONNECTED);
        }
        let params = ExecuteCommandParams {
            command: command.command,
            target,
        };
        self.hand_over(key, Work::Command(params));
        Ok(())
    }

    fn hand_over(&mut self, key: SlotKey, work: Work) {
        self.wanted.insert(key.clone());
        match self.slots.get_mut(&key) {
            Some(Slot::Running { program, .. }) => {
                let connection = program.connection.clone();
                self.carry_out(&key, connection, work);
            }
            Some(slot) => {
                if let Some((work, refused)) = slot.defer(work) {
                    self.turn_down(&key, work, refused);
                }
            }
            None => {
                self.slots.insert(key, Slot::Waiting(vec![work]));
            }
        }
    }

    fn carry_out(&self, key: &SlotKey, connection: ProgramConnection, work: Work) {
        match work {
            Work::Command(params) => self.execute(key, connection, params),
            Work::Tool(call) => call.run(connection, &self.tools),
            Work::Machine(call) => call.run(connection),
        }
    }

    fn turn_down(&mut self, key: &SlotKey, work: Work, reason: String) {
        match work {
            Work::Command(_) => self.toast(&key.extension, Tone::Error, reason),
            Work::Tool(call) => call.refuse(&reason),
            Work::Machine(call) => call.refuse(&reason),
        }
    }

    fn execute(&self, key: &SlotKey, connection: ProgramConnection, params: ExecuteCommandParams) {
        let post = self.post.clone();
        let extension = key.extension.clone();
        in_background(move || {
            if let Err(error) = block_on(connection.request::<ExecuteCommand>(&params)) {
                post.send(Message::CommandFailed {
                    extension,
                    problem: error.to_string(),
                });
            }
        });
    }
}

use super::lifecycle::slot_key;
use super::records::State;
use super::{in_background, Effect, Host, SlotKey, Work};
use crate::ui::plain_text::plain_title;
use crate::ui::Load;
use futures::executor::block_on;
use krad_domain::{EnvironmentName, ExtensionId, ExtensionMachine};
use krad_extensions::api::protocol::{
    ConnectMachine, ConnectMachineParams, ListMachines, ListMachinesParams, Machine, MachineState,
};
use krad_extensions::api::HostKindId;
use krad_extensions::program::ProgramConnection;
use krad_host::MachineChannel;
use rune::Waker;
use std::collections::HashSet;
use std::sync::mpsc::{channel, Receiver, Sender};

const MISSING: &str = "is not installed; add it again in Settings to reach this machine";
const DISABLED: &str = "is disabled; enable it in Settings to reach this machine";
const UNTRUSTED: &str = "is not trusted; review it in Settings to reach this machine";
const NO_KIND: &str = "no longer offers this kind of machine";
const NO_LOCAL_WORKSPACE: &str = "needs an open workspace on this computer to reach this machine";
const NOT_LISTED: &str = "could not list its machines";
const NOT_CONNECTED: &str = "could not open a channel to";
const STOPPED: &str = "stopped before it answered";
const WORKSPACE_CHANGED: &str = "Workspace changed";

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct HostKind {
    pub(crate) extension: ExtensionId,
    pub(crate) kind: HostKindId,
    pub(crate) title: String,
    pub(crate) offered_by: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct MachineChoice {
    pub(crate) machine: ExtensionMachine,
    pub(crate) detail: Option<String>,
    pub(crate) state: MachineState,
}

type Channel = Result<MachineChannel, String>;

pub(super) struct Machines {
    wanted: Vec<EnvironmentName>,
    waiting: HashSet<EnvironmentName>,
    sender: Sender<(EnvironmentName, Channel)>,
    answers: Receiver<(EnvironmentName, Channel)>,
}

impl Default for Machines {
    fn default() -> Self {
        let (sender, answers) = channel();
        Self {
            wanted: Vec::new(),
            waiting: HashSet::new(),
            sender,
            answers,
        }
    }
}

impl Machines {
    pub(super) fn is_quiet(&self) -> bool {
        self.wanted.is_empty() && self.waiting.is_empty()
    }

    pub(super) fn want(&mut self, environment: EnvironmentName) {
        if !self.waiting.contains(&environment) && !self.wanted.contains(&environment) {
            self.wanted.push(environment);
        }
    }

    fn pending(
        &self,
        environment: EnvironmentName,
        title: String,
        waker: Option<Waker>,
    ) -> Pending<MachineChannel> {
        let sender = self.sender.clone();
        Pending::new(title, move |channel| {
            if sender.send((environment, channel)).is_err() {
                tracing::debug!("the window closed before a machine's channel was opened");
            } else if let Some(waker) = waker {
                waker();
            }
        })
    }
}

type Reply<T> = Box<dyn FnOnce(Result<T, String>) + Send>;

pub(super) struct Pending<T> {
    title: String,
    reply: Option<Reply<T>>,
}

impl<T> Pending<T> {
    fn new(title: String, reply: impl FnOnce(Result<T, String>) + Send + 'static) -> Self {
        Self {
            title,
            reply: Some(Box::new(reply)),
        }
    }

    fn answer(mut self, result: Result<T, String>) {
        if let Some(reply) = self.reply.take() {
            reply(result.map_err(|reason| format!("{} {reason}", self.title)));
        }
    }

    fn refuse(self, reason: &str) {
        self.answer(Err(format!("is not running: {reason}")));
    }
}

impl<T> Drop for Pending<T> {
    fn drop(&mut self) {
        if let Some(reply) = self.reply.take() {
            reply(Err(format!("{} {STOPPED}", self.title)));
        }
    }
}

pub(super) enum MachineCall {
    List {
        extension: ExtensionId,
        params: ListMachinesParams,
        pending: Pending<Vec<MachineChoice>>,
    },
    Connect {
        label: String,
        params: ConnectMachineParams,
        pending: Pending<MachineChannel>,
    },
}

impl MachineCall {
    pub(super) fn refuse(self, reason: &str) {
        match self {
            Self::List { pending, .. } => pending.refuse(reason),
            Self::Connect { pending, .. } => pending.refuse(reason),
        }
    }

    pub(super) fn run(self, connection: ProgramConnection) {
        in_background(move || match self {
            Self::List {
                extension,
                params,
                pending,
            } => {
                let listed = block_on(connection.request::<ListMachines>(&params));
                pending.answer(
                    listed
                        .map(|machines| choices(&extension, &params.kind, machines))
                        .map_err(|error| format!("{NOT_LISTED}: {error}")),
                );
            }
            Self::Connect {
                label,
                params,
                pending,
            } => {
                let opened = block_on(connection.request::<ConnectMachine>(&params));
                pending.answer(
                    opened
                        .map(|channel| MachineChannel {
                            program: channel.command.program,
                            args: channel.command.args,
                            env: channel.command.env.into_iter().collect(),
                        })
                        .map_err(|error| format!("{NOT_CONNECTED} {label}: {error}")),
                );
            }
        });
    }
}

fn choices(
    extension: &ExtensionId,
    kind: &HostKindId,
    machines: Vec<Machine>,
) -> Vec<MachineChoice> {
    let mut choices: Vec<MachineChoice> = machines
        .into_iter()
        .map(|machine| MachineChoice {
            machine: ExtensionMachine {
                extension: extension.to_string(),
                kind: kind.to_string(),
                id: machine.id.to_string(),
                label: plain_title(&machine.label),
            },
            detail: machine.description.as_deref().map(plain_title),
            state: machine.state,
        })
        .collect();
    choices.sort_by(|a, b| {
        let is_stopped = |choice: &MachineChoice| choice.state == MachineState::Stopped;
        is_stopped(a)
            .cmp(&is_stopped(b))
            .then_with(|| a.machine.label.cmp(&b.machine.label))
    });
    choices
}

impl Host {
    pub(crate) fn host_kinds(&self) -> Vec<HostKind> {
        self.manifests()
            .flat_map(|manifest| {
                let kinds = manifest.contributes.host_kinds.iter();
                kinds.map(|kind| HostKind {
                    extension: manifest.id.clone(),
                    kind: kind.id.clone(),
                    title: plain_title(&kind.title),
                    offered_by: plain_title(&manifest.name),
                })
            })
            .collect()
    }

    pub(crate) fn list_machines(&mut self, kind: &HostKind) -> Load<Vec<MachineChoice>> {
        let key = match self.machine_slot(&kind.extension, &kind.kind) {
            Ok(key) => key,
            Err(reason) => return Load::Failed(reason),
        };
        let (sender, listed) = channel();
        let pending = Pending::new(kind.offered_by.clone(), move |machines| {
            if sender.send(machines).is_err() {
                tracing::debug!("the list of machines was closed before it was answered");
            }
        });
        let call = MachineCall::List {
            extension: kind.extension.clone(),
            params: ListMachinesParams {
                kind: kind.kind.clone(),
            },
            pending,
        };
        self.hand_over(key, Work::Machine(call));
        Load::Pending(listed)
    }

    pub(super) fn connect_machines(&mut self) {
        if !self.is_loaded() || self.world.places.is_empty() {
            return;
        }
        for environment in std::mem::take(&mut self.machines.wanted) {
            self.machines.waiting.insert(environment.clone());
            match self.connection_to(&environment) {
                Ok((key, call)) => self.hand_over(key, Work::Machine(call)),
                Err(reason) => self.hand_channel(environment, Err(reason)),
            }
        }
    }

    pub(super) fn hand_channels(&mut self) {
        while let Ok((environment, channel)) = self.machines.answers.try_recv() {
            self.hand_channel(environment, channel);
        }
    }

    fn hand_channel(&mut self, environment: EnvironmentName, channel: Channel) {
        self.machines.waiting.remove(&environment);
        self.effects.push(Effect::HandChannel {
            environment,
            channel,
        });
    }

    fn connection_to(
        &self,
        environment: &EnvironmentName,
    ) -> Result<(SlotKey, MachineCall), String> {
        let machine = self
            .world
            .place(environment)
            .and_then(|place| place.host.machine())
            .ok_or(WORKSPACE_CHANGED)?;
        let id = machine
            .extension
            .parse::<ExtensionId>()
            .map_err(|_| format!("{} {MISSING}", machine.extension))?;
        let no_kind = || format!("{} {NO_KIND}", self.title_of(&id));
        let kind = machine.kind.parse::<HostKindId>().map_err(|_| no_kind())?;
        let key = self.machine_slot(&id, &kind)?;
        let params = ConnectMachineParams {
            kind,
            machine: machine.id.parse().map_err(|_| no_kind())?,
        };
        let waker = self.post.waker.clone();
        let call = MachineCall::Connect {
            label: machine.label.clone(),
            params,
            pending: self
                .machines
                .pending(environment.clone(), self.title_of(&id), waker),
        };
        Ok((key, call))
    }

    fn machine_slot(&self, id: &ExtensionId, kind: &HostKindId) -> Result<SlotKey, String> {
        let explain = |name: &str, reason: &str| Err(format!("{name} {reason}"));
        let Some(entry) = self.entries.iter().find(|entry| entry.id == *id) else {
            return explain(id.as_ref(), MISSING);
        };
        if !entry.enabled {
            return explain(id.as_ref(), DISABLED);
        }
        let manifest = match self.record(id).map(|record| &record.state) {
            None => return explain(id.as_ref(), UNTRUSTED),
            Some(State::Changed { name }) => return explain(name, UNTRUSTED),
            Some(State::Problem(problem)) => return Err(format!("{id}: {problem}")),
            Some(State::NoProgram) => return explain(id.as_ref(), NO_KIND),
            Some(State::Program { manifest, .. }) => manifest,
        };
        let mut kinds = manifest.contributes.host_kinds.iter();
        if !kinds.any(|offered| offered.id == *kind) {
            return explain(&manifest.name, NO_KIND);
        }
        let mut places = self.world.places.iter();
        let local = places.find(|place| place.host.is_local());
        slot_key(manifest, local.map(|place| &place.name))
            .ok_or_else(|| format!("{} {NO_LOCAL_WORKSPACE}", manifest.name))
    }
}

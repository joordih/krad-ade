use super::super::{Bridge, Update};
use super::extension_tabs;
use super::extension_terminals::{Asking, Opening};
use crate::runtime::extensions::{Change, LinkReply, ToolSettings};
use crate::runtime::files;
use krad_client::{InProcess, RuntimeClient};
use krad_domain::{EnvironmentData, EnvironmentName, Host, Settings, Switch};
use krad_host::{HostLink, MachineChannel};
use krad_protocol::{
    Command, EventKind, EventsCommand, Feed, HostState, Snapshot, TerminalCommand,
};
use krad_runtime::Delegated;
use std::sync::mpsc::{channel, Receiver, Sender};

fn settings(settings: &Settings) -> Change {
    Change::Settings {
        entries: settings.extensions.clone(),
        runtimes: settings.server_runtimes.clone(),
        tools: ToolSettings {
            code: settings.code_tools,
            extensions: settings.extension_tools,
        },
    }
}

fn wanting_machines(snapshot: &Snapshot) -> impl Iterator<Item = Change> + '_ {
    let connecting = snapshot
        .hosts
        .hosts
        .iter()
        .filter(|entry| entry.state == HostState::Connecting);
    connecting
        .filter(|entry| {
            let mut environments = snapshot.environments.iter();
            environments.any(|env| env.name == entry.environment && env.host.machine().is_some())
        })
        .map(|entry| Change::MachineWanted(entry.environment.clone()))
}

pub(in crate::runtime::bridge) fn observe(feed: &Feed, emit: &impl Fn(Update)) {
    let change = match feed {
        Feed::Snapshot(snapshot) => {
            for wanted in wanting_machines(snapshot) {
                emit(Update::Extension(wanted));
            }
            settings(&snapshot.settings)
        }
        Feed::Event(event) => match &event.kind {
            EventKind::SettingsChanged { settings: changed } => settings(changed),
            EventKind::MachineChannelWanted { environment } => {
                Change::MachineWanted(environment.clone())
            }
            EventKind::AppEvent(record) => Change::AppEvent(Box::new(record.clone())),
            _ => return,
        },
    };
    emit(Update::Extension(change));
}

pub(in crate::runtime::bridge) fn forward(
    asks: Option<&Receiver<Delegated>>,
    emit: &impl Fn(Update),
) {
    for asked in asks.into_iter().flat_map(Receiver::try_iter) {
        emit(Update::Extension(Change::AgentAsked(Box::new(asked))));
    }
}

pub(in crate::runtime::bridge) enum Job {
    Reach(Reaching),
    WatchCodeHosts(Switch),
    Views(Box<extension_tabs::Job>),
    Terminal(Box<Opening>),
    Write(TerminalCommand),
    Ask(Asking),
    Channel(EnvironmentName, Result<MachineChannel, String>),
}

impl Job {
    pub(in crate::runtime::bridge) fn run(
        self,
        client: &InProcess,
        environments: &[EnvironmentData],
    ) {
        match self {
            Self::Reach(reaching) => reaching.run(client, environments),
            Self::WatchCodeHosts(watch) => {
                client.post(Command::Events(EventsCommand::WatchCodeHosts { watch }));
            }
            Self::Views(job) => job.run(client),
            Self::Terminal(opening) => opening.run(client),
            Self::Write(command) => client.post(Command::Terminal(command)),
            Self::Ask(asking) => asking.start(client),
            Self::Channel(environment, channel) => {
                client.handle().hand_machine_channel(environment, channel);
            }
        }
    }
}

pub(in crate::runtime::bridge) struct Reaching {
    environment: EnvironmentName,
    host: Host,
    reply: Sender<Result<HostLink, String>>,
}

impl Reaching {
    fn run(self, client: &InProcess, environments: &[EnvironmentData]) {
        let link = environments
            .iter()
            .find(|env| env.name == self.environment && env.host == self.host)
            .ok_or_else(|| "Workspace changed".to_owned())
            .and_then(|env| files::connected_host(client, env));
        if self.reply.send(link).is_err() {
            tracing::debug!("the extension stopped before its host answered");
        }
    }
}

impl Bridge {
    pub(crate) fn take_extension_changes(&mut self) -> Vec<Change> {
        std::mem::take(&mut self.extensions)
    }

    pub(crate) fn reach_host(
        &self,
        environment: &EnvironmentName,
        host: &Host,
    ) -> Option<LinkReply> {
        if !host.is_remote_shell() {
            return None;
        }
        let (reply, receiver) = channel();
        let reaching = Reaching {
            environment: environment.clone(),
            host: host.clone(),
            reply,
        };
        self.send_extension_job(Job::Reach(reaching))
            .then_some(receiver)
    }

    pub(crate) fn hand_machine_channel(
        &self,
        environment: EnvironmentName,
        channel: Result<MachineChannel, String>,
    ) {
        if !self.send_extension_job(Job::Channel(environment, channel)) {
            tracing::debug!("the runtime left before a machine's channel was handed to it");
        }
    }

    pub(crate) fn watch_code_hosts(&self, watch: Switch) {
        if !self.send_extension_job(Job::WatchCodeHosts(watch)) {
            tracing::debug!("code host events were not asked for");
        }
    }
}

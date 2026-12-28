use super::super::{Bridge, Request, Update};
use crate::runtime::extensions::{Change, LinkReply};
use crate::runtime::files;
use krad_client::{InProcess, RuntimeClient};
use krad_domain::{EnvironmentData, EnvironmentName, Host, Settings, Switch};
use krad_host::HostLink;
use krad_protocol::{Command, EventKind, EventsCommand, Feed};
use std::sync::mpsc::{channel, Sender};

fn settings(settings: &Settings) -> Change {
    Change::Settings {
        entries: settings.extensions.clone(),
        runtimes: settings.server_runtimes.clone(),
    }
}

pub(in crate::runtime::bridge) fn observe(feed: &Feed, emit: &impl Fn(Update)) {
    let change = match feed {
        Feed::Snapshot(snapshot) => settings(&snapshot.settings),
        Feed::Event(event) => match &event.kind {
            EventKind::SettingsChanged { settings: changed } => settings(changed),
            EventKind::AppEvent(record) => Change::AppEvent(Box::new(record.clone())),
            _ => return,
        },
    };
    emit(Update::Extension(change));
}

pub(in crate::runtime::bridge) struct Reaching {
    environment: EnvironmentName,
    host: Host,
    reply: Sender<Result<HostLink, String>>,
}

impl Reaching {
    pub(in crate::runtime::bridge) fn run(
        self,
        client: &InProcess,
        environments: &[EnvironmentData],
    ) {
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

pub(in crate::runtime::bridge) fn watch_code_hosts(client: &InProcess, watch: Switch) {
    client.post(Command::Events(EventsCommand::WatchCodeHosts { watch }));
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
        if !self.connected() || self.read_only() || !host.is_remote_shell() {
            return None;
        }
        let (reply, receiver) = channel();
        let request = Request::ReachHost(Box::new(Reaching {
            environment: environment.clone(),
            host: host.clone(),
            reply,
        }));
        self.link
            .as_ref()
            .is_some_and(|link| link.send.send(request).is_ok())
            .then_some(receiver)
    }

    pub(crate) fn watch_code_hosts(&self, watch: Switch) {
        let is_sent = self
            .link
            .as_ref()
            .is_some_and(|link| link.send.send(Request::WatchCodeHosts(watch)).is_ok());
        if !is_sent {
            tracing::debug!("code host events were not asked for");
        }
    }
}

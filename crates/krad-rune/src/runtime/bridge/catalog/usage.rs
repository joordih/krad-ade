use super::{Catalog, Key};
use crate::runtime::bridge::{Bridge, Request};
use krad_client::{InProcess, RuntimeClient};
use krad_domain::{
    AgentPreset, EnvironmentName, Host, UsageIndicator, WarnPercent, PLAN_USAGE_HARNESSES,
};
use krad_protocol::{Command, HarnessSpot, UsageCommand, UsageShown};
use std::{collections::HashMap, sync::Arc};

#[derive(Default, Debug, Clone, PartialEq)]
pub(super) struct Readings {
    pub(super) preferences: Option<(UsageIndicator, WarnPercent)>,
    pub(super) entries: HashMap<Key, Arc<UsageShown>>,
}

impl Readings {
    pub(super) fn set(&mut self, shown: UsageShown) {
        self.entries
            .insert((shown.host.clone(), shown.harness), Arc::new(shown));
    }
}

pub(super) struct Target {
    environment: EnvironmentName,
    host: Host,
    agents: Vec<(AgentPreset, Option<Arc<UsageShown>>)>,
}

impl Catalog {
    fn target(&self, id: &str) -> Option<Target> {
        self.usage.preferences?;
        let (environment, host) = self.hosts.iter().find(|(name, _)| name.as_str() == id)?;
        let agents: Vec<_> = PLAN_USAGE_HARNESSES
            .into_iter()
            .filter_map(|h| {
                let entry = self.usage.entries.get(&(host.clone(), h));
                (self.listings.installed(host, h) || entry.is_some_and(|e| e.reading.is_some()))
                    .then(|| (h, entry.cloned()))
            })
            .collect();
        (!agents.is_empty()).then(|| Target {
            environment: environment.clone(),
            host: host.clone(),
            agents,
        })
    }
}

impl Bridge {
    pub(crate) fn usage_indicator(&self) -> Option<UsageIndicator> {
        self.composer
            .catalog
            .usage
            .preferences
            .map(|(indicator, _)| indicator)
    }

    pub(crate) fn place_usage(&mut self, environment: Option<&str>) {
        if !self.connected() || self.read_only() {
            return;
        }
        let shown = &mut self.composer;
        if shown.usage_environment.as_deref() == environment && !shown.usage_changed {
            return;
        }
        shown.usage_environment = environment.map(str::to_owned);
        shown.usage_changed = false;
        let target = environment.and_then(|id| shown.catalog.target(id));
        if let (Some(next), Some(previous)) = (&target, &shown.placed) {
            if next.environment == previous.environment
                && next.host == previous.host
                && next
                    .agents
                    .iter()
                    .map(|a| a.0)
                    .eq(previous.agents.iter().map(|a| a.0))
            {
                shown.placed = target;
                return;
            }
        } else if target.is_none() && shown.placed.is_none() {
            return;
        }
        let spot = target
            .as_ref()
            .map(|t| HarnessSpot::at(t.environment.clone(), None));
        if let Some(link) = &self.link {
            if link
                .send
                .send(Request::Usage(UsageCommand::Place { spot }))
                .is_ok()
            {
                shown.placed = target;
            }
        }
    }

    pub(crate) fn renew_usage(&self) {
        if let (Some(link), Some(target)) = (&self.link, &self.composer.placed) {
            if self.connected() && !self.read_only() {
                let spot = Some(HarnessSpot::at(target.environment.clone(), None));
                let _ = link.send.send(Request::Usage(UsageCommand::Place { spot }));
            }
        }
    }

    pub(crate) fn refresh_usage(&self) {
        self.renew_usage();
        if let (Some(link), Some(_)) = (&self.link, &self.composer.placed) {
            if self.connected() && !self.read_only() {
                let _ = link.send.send(Request::Usage(UsageCommand::Refresh));
            }
        }
    }

    pub(crate) fn usage(
        &self,
        id: &str,
    ) -> Option<(
        WarnPercent,
        impl Iterator<Item = (AgentPreset, Option<&UsageShown>)>,
    )> {
        let target = self.composer.placed.as_ref()?;
        let readings = &self.composer.catalog.usage;
        let (_, warn) = readings.preferences?;
        if target.environment.as_str() != id || !self.connected() || self.read_only() {
            return None;
        }
        Some((
            warn,
            target
                .agents
                .iter()
                .map(|(h, entry)| (*h, entry.as_deref())),
        ))
    }
}

pub(in crate::runtime::bridge) fn send(client: &InProcess, command: UsageCommand) {
    client.post(Command::Usage(command));
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum SpendSource {
    Provider(AgentPreset),
    Unknown,
    Closed,
}

pub(crate) struct SpendRow {
    pub(crate) environment: String,
    pub(crate) source: SpendSource,
    pub(crate) spent: krad_domain::Spend,
}

fn totals(data: Vec<krad_domain::EnvironmentData>) -> Vec<SpendRow> {
    let mut rows = Vec::new();
    for env in data {
        let mut providers = HashMap::new();
        let closed = env.retired_spend.total();
        if !closed.is_empty() {
            providers.insert(SpendSource::Closed, closed);
        }
        for node in env.nodes {
            let spent = node.usage.spent();
            if !spent.is_empty() {
                *providers
                    .entry(
                        node.harness
                            .map_or(SpendSource::Unknown, SpendSource::Provider),
                    )
                    .or_insert_with(krad_domain::Spend::default) += spent;
            }
        }
        rows.extend(providers.into_iter().map(|(source, spent)| SpendRow {
            environment: env.name.as_str().to_owned(),
            source,
            spent,
        }));
    }

    rows
}

impl Bridge {
    pub(crate) fn load_spend(&self) -> crate::ui::Load<Vec<SpendRow>> {
        let (sender, receiver) = std::sync::mpsc::channel();
        if self.connected()
            && self
                .link
                .as_ref()
                .is_some_and(|link| link.send.send(Request::Spend(sender)).is_ok())
        {
            crate::ui::Load::Pending(receiver)
        } else {
            crate::ui::Load::Failed("Connect to the runtime to view chat usage.".into())
        }
    }

    pub(crate) fn cached_usage(&self, id: &str) -> Vec<(AgentPreset, Arc<UsageShown>)> {
        let catalog = &self.composer.catalog;
        let Some((_, host)) = catalog.hosts.iter().find(|(name, _)| name.as_str() == id) else {
            return Vec::new();
        };
        PLAN_USAGE_HARNESSES
            .into_iter()
            .filter_map(|h| {
                catalog
                    .usage
                    .entries
                    .get(&(host.clone(), h))
                    .map(|entry| (h, entry.clone()))
            })
            .collect()
    }
}

pub(in crate::runtime::bridge) fn read_spend(
    client: &InProcess,
    reply: std::sync::mpsc::Sender<Result<Vec<SpendRow>, String>>,
) {
    let client = client.clone();
    let _ = std::thread::Builder::new().spawn(move || {
        let result = crate::runtime::bridge::workspace::snapshot(&client).map(totals);
        let _ = reply.send(result);
    });
}

impl Bridge {
    pub(crate) fn context_chat(&self) -> Option<&Arc<crate::runtime::chat::feed::SharedChat>> {
        self.summary.as_ref()
    }

    pub(crate) fn chat_spend(
        &self,
        key: &krad_protocol::AgentRef,
    ) -> crate::ui::Load<krad_domain::Spend> {
        let (sender, receiver) = std::sync::mpsc::channel();
        if self.link.as_ref().is_some_and(|link| {
            link.send
                .send(Request::ChatSpend(ChatSpend {
                    key: key.clone(),
                    reply: sender,
                }))
                .is_ok()
        }) {
            crate::ui::Load::Pending(receiver)
        } else {
            crate::ui::Load::Failed("Runtime unavailable".into())
        }
    }
}

pub(in crate::runtime::bridge) struct ChatSpend {
    key: krad_protocol::AgentRef,
    reply: std::sync::mpsc::Sender<Result<krad_domain::Spend, String>>,
}

impl ChatSpend {
    pub(super) fn answer(self, data: &[krad_domain::EnvironmentData]) {
        let result = crate::runtime::bridge::service::lookup(data, &self.key).and_then(|env| {
            env.nodes
                .iter()
                .find(|node| node.id == self.key.terminal)
                .map(|node| node.usage.spent())
                .ok_or_else(|| "Chat unavailable".to_owned())
        });
        let _ = self.reply.send(result);
    }
}

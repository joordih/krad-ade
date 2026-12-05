use krad_protocol::{
    BusSnapshot, HostedSummary, HostsSnapshot, RunnersSnapshot, Scope, Seq, Snapshot,
    TerminalSummary,
};

use super::Runtime;
use crate::bus::Bus;

impl Runtime {
    pub(super) fn snapshot(&self, scope: Scope) -> Snapshot {
        Snapshot {
            scope,
            seq: self.applied_seq(),
            bus: self
                .bus
                .as_ref()
                .map_or_else(BusSnapshot::default, Bus::snapshot),
            attention: self.attention.snapshot(),
            health: self.health.snapshot(),
            usage: self.usage.snapshot(),
            models: self.models.snapshot(),
            environments: self.environments.snapshot(),
            terminals: self
                .terminals
                .snapshot()
                .into_iter()
                .map(|summary| TerminalSummary {
                    program: self
                        .agent_states
                        .track(&summary.terminal)
                        .map_or_default(|track| track.records().sorted()),
                    ..summary
                })
                .collect(),
            hosts: Box::new(HostsSnapshot {
                adapters: self.adapters.snapshot(),
                asked: self.prompted.snapshot(),
                ..self.hosts.snapshot()
            }),
            chats: self.chats.snapshot(),
            opencode: self.opencode.snapshot(),
            gateway: self.gateway.snapshot(),
            settings: self.settings.snapshot(),
            git: self.git.snapshot(),
            kraddies: Box::new(self.kraddies.snapshot()),
            runners: Box::new(RunnersSnapshot {
                shown: self.runners.snapshot(),
                buses: self.runners.buses.snapshot(),
                logins: self.runners.logins_snapshot(),
            }),
            hosted: self.hosted_snapshot(),
            problems: self.problems.clone(),
        }
    }

    fn hosted_snapshot(&self) -> Vec<HostedSummary> {
        self.runners
            .own
            .as_ref()
            .and_then(|own| self.environments.data(own))
            .map_or_else(Vec::new, |data| {
                self.chats.hosted(data, &self.runners.activity)
            })
    }

    fn applied_seq(&self) -> Seq {
        self.outbox.iter().fold(self.seq, |seq, _| seq.next())
    }
}

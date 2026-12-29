use krad_agents::{Caller, Incoming, Request};
use krad_domain::{AgentPreset, EnvironmentName, Host};
use krad_protocol::HarnessSpot;

use super::spawning::subagent_harnesses;
use crate::harnesses::models::lists_models;
use crate::runtime::Runtime;
use crate::workers::{harnesses_to_list, HeldSpawn, WantedModel};

fn asked_model(request: &Request) -> Option<WantedModel<'_>> {
    match request {
        Request::Spawn { agent, model, .. } => Some(WantedModel {
            model: model.as_ref()?,
            harness: agent.map(AgentPreset::as_subagent),
        }),
        Request::Elsewhere { request, .. } => asked_model(request),
        _ => None,
    }
}

impl Runtime {
    pub(in crate::runtime) fn hold_for_models(&mut self, incoming: Incoming) -> Option<Incoming> {
        let Some((place, host)) = self.spawn_place(&incoming) else {
            return Some(incoming);
        };
        for harness in self.unlisted_for(&incoming, &host) {
            self.list_for_spawn(&place, harness);
        }
        if !self.awaits_models(&incoming, &host) {
            return Some(incoming);
        }
        self.workers.held.push(HeldSpawn { incoming, place });
        None
    }

    pub(in crate::runtime) fn release_spawns(&mut self) {
        for held in std::mem::take(&mut self.workers.held) {
            if held.incoming.reply.is_canceled() {
                continue;
            }
            let waits = self
                .environments
                .host_of(&held.place)
                .is_some_and(|host| self.awaits_models(&held.incoming, &host));
            if waits {
                self.workers.held.push(held);
            } else {
                self.answer_ready(held.incoming);
            }
        }
    }

    fn spawn_place(&self, incoming: &Incoming) -> Option<(EnvironmentName, Host)> {
        asked_model(&incoming.request)?;
        let place = match (&incoming.request, &incoming.from) {
            (Request::Elsewhere { environment, .. }, _) => {
                self.environment_named(environment).ok()?
            }
            (_, Caller::Terminal(caller)) => EnvironmentName::new(caller.environment.clone()),
            (_, Caller::Lead(lead)) => EnvironmentName::new(lead.environment.clone()),
            (_, Caller::Git(_) | Caller::Client) => return None,
        };
        let host = self.environments.host_of(&place)?;
        Some((place, host))
    }

    fn unlisted_for(&self, incoming: &Incoming, host: &Host) -> Vec<AgentPreset> {
        let Some(wanted) = asked_model(&incoming.request) else {
            return Vec::new();
        };
        let own = self
            .asking_agent(&incoming.from)
            .and_then(|asker| self.own_harness(&asker));
        let harnesses: Vec<_> = match wanted.harness {
            Some(named) => vec![named],
            None => subagent_harnesses(own).collect(),
        };
        let listings: Vec<_> = harnesses
            .into_iter()
            .map(|harness| (harness, self.models.offers(host, harness)))
            .collect();
        let gateway = self.subagent_offers(host, AgentPreset::Gateway);
        let mut unlisted = harnesses_to_list(wanted, &listings, &gateway);
        unlisted.retain(|harness| lists_models(*harness) || harness.acp_agent().is_some());
        unlisted
    }

    fn awaits_models(&self, incoming: &Incoming, host: &Host) -> bool {
        self.unlisted_for(incoming, host)
            .into_iter()
            .any(|harness| self.models.is_listing(host, harness))
    }

    fn list_for_spawn(&mut self, place: &EnvironmentName, harness: AgentPreset) {
        let Some(spotted) = self.spotted(&HarnessSpot::at(place.clone(), None)) else {
            return;
        };
        if let Some(agent) = harness.acp_agent() {
            self.list_acp_offers(&spotted, agent);
            return;
        }
        if let Ok((runner, cwd)) = self.spot_runner(&spotted, harness) {
            let key = (spotted.link.host(), harness);
            self.models.list_again(key, runner, cwd, &self.jobs);
        }
    }
}

use gpui_kit::{App, Context};
use krad_domain::{
    AcpAgentId, AgentPreset, EnvironmentName, Host, ModelOffer, OfferedTwin, ToastKind,
};
use krad_protocol::{
    AcpListing as Listing, AcpOffers, Command, HarnessSpot, ListedModels as Listed, ModelsCommand,
};
use std::collections::HashMap;

use super::surface::AcpSeed;
use super::EnvironmentShell;

fn acp_agents_of(harnesses: impl IntoIterator<Item = AgentPreset>) -> Vec<AcpAgentId> {
    let mut agents: Vec<AcpAgentId> = harnesses
        .into_iter()
        .filter_map(AgentPreset::acp_agent)
        .collect();
    agents.sort_unstable();
    agents.dedup();
    agents
}

fn unlisted_acp_agents(
    available: &[AgentPreset],
    twin: OfferedTwin,
    is_known: impl Fn(AcpAgentId) -> bool,
) -> Vec<AcpAgentId> {
    let offered = available
        .iter()
        .copied()
        .filter(|preset| preset.is_offered(available, twin));
    acp_agents_of(offered)
        .into_iter()
        .filter(|agent| !is_known(*agent))
        .collect()
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum AcpListing {
    Listing,
    NoModels,
    Failed(String),
}

#[derive(Default)]
pub(super) struct ListedModels {
    acp: HashMap<(Host, AcpAgentId), AcpListing>,
    acp_seeds: HashMap<(Host, AcpAgentId), AcpSeed>,
}

impl ListedModels {
    pub(super) fn acp_listing(&self, host: &Host, agent: AcpAgentId) -> Option<&AcpListing> {
        self.acp.get(&(host.clone(), agent))
    }

    pub(super) fn acp_seed(&self, host: &Host, agent: AcpAgentId) -> Option<&AcpSeed> {
        self.acp_seeds.get(&(host.clone(), agent))
    }

    pub(super) fn heard(&mut self, offers: &AcpOffers) {
        let key = (offers.host.clone(), offers.agent);
        match &offers.listing {
            Listing::Listing => {
                self.acp.insert(key, AcpListing::Listing);
            }
            Listing::Waiting | Listing::Unknown => {
                self.acp.remove(&key);
            }
            Listing::Failed { error } => {
                self.acp.insert(key, AcpListing::Failed(error.clone()));
            }
            Listing::Offered { offered } => {
                self.acp_seeds.insert(key.clone(), AcpSeed::from(offered));
                if offered.models.is_empty() {
                    self.acp.insert(key, AcpListing::NoModels);
                } else {
                    self.acp.remove(&key);
                }
            }
        }
    }
}

#[derive(Default)]
pub(super) struct ModelsMirror(HashMap<(Host, AgentPreset), Vec<ModelOffer>>);

impl ModelsMirror {
    pub(super) fn of(&self, host: &Host, harness: AgentPreset) -> &[ModelOffer] {
        self.0
            .get(&(host.clone(), harness))
            .map_or(&[], Vec::as_slice)
    }

    pub(super) fn apply(&mut self, listed: Listed) {
        self.0.insert((listed.host, listed.harness), listed.models);
    }

    pub(super) fn replace(&mut self, listed: Vec<Listed>) {
        self.0.clear();
        for listed in listed {
            self.apply(listed);
        }
    }
}

impl EnvironmentShell {
    pub(super) fn list_offered_acp_models(&mut self, cx: &mut Context<Self>) {
        let host = self.active_host();
        let installed = self.installed_agents(cx).to_vec();
        let twin = self.runtime.settings.offered_twin;
        let unlisted = {
            let model = self.runtime.view.read(cx);
            unlisted_acp_agents(&installed, twin, |agent| {
                model.acp.acp_listing(&host, agent).is_some()
                    || !model.models.of(&host, AgentPreset::Acp(agent)).is_empty()
            })
        };
        for agent in unlisted {
            self.list_acp_models(agent, cx);
        }
    }

    pub(super) fn list_harness_models(&self, cx: &App) {
        for harness in AgentPreset::NATIVE {
            if self.agents(cx).native().contains(&harness) {
                self.list_models_at(HarnessSpot::default(), harness);
            }
        }
    }

    pub(super) fn list_host_models(&self, env: &EnvironmentName, cx: &App) {
        let host = self.env_host(env);
        let Some(found) = self.agents(cx).on_host(&host).map(<[AgentPreset]>::to_vec) else {
            return;
        };
        for harness in found {
            self.list_models_at(HarnessSpot::at(env.clone(), None), harness);
        }
    }

    fn list_models_at(&self, spot: HarnessSpot, harness: AgentPreset) {
        self.runtime
            .client
            .post(Command::Models(ModelsCommand::List { spot, harness }));
    }

    pub(super) fn model_list_failed(&mut self, error: &str, cx: &mut Context<Self>) {
        self.toast(ToastKind::Error, error, cx);
    }

    pub(super) fn list_acp_models(&mut self, agent: AcpAgentId, cx: &mut Context<Self>) {
        let env = self.active.clone();
        let host = self.env_host(&env);
        let preset = AgentPreset::Acp(agent);
        let key = (host.clone(), agent);
        let model = self.runtime.view.read(cx);
        let busy_or_known = matches!(
            model.acp.acp.get(&key),
            Some(AcpListing::Listing | AcpListing::NoModels)
        ) || (!model.models.of(&host, preset).is_empty()
            && model.acp.acp_seeds.contains_key(&key));
        if busy_or_known
            || !self.installed_agents(cx).contains(&preset)
            || self.runtime.settings.acp.agent(agent).is_none()
        {
            return;
        }
        let root = self.active_group().map(|group| group.root.clone());
        self.list_models_at(HarnessSpot::at(env, root), preset);
    }

    pub(super) fn acp_offers_heard(&mut self, offers: &AcpOffers, cx: &mut Context<Self>) {
        if matches!(offers.listing, Listing::Offered { .. }) {
            self.seed_acp_chats(cx);
        }
        cx.notify();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_fresh_chat_lists_the_offered_acp_agents_whose_models_are_not_known_yet() {
        let id = |id: &str| {
            id.parse::<AcpAgentId>()
                .unwrap_or_else(|_| unreachable!("a valid id"))
        };
        let (antigravity, claude, gemini) =
            (id("antigravity"), id("claude-code-acp"), id("gemini-cli"));
        let available = [
            AgentPreset::ClaudeCode,
            AgentPreset::Antigravity,
            AgentPreset::Acp(claude),
            AgentPreset::Acp(antigravity),
            AgentPreset::Acp(gemini),
        ];
        let mut both = vec![antigravity, gemini];
        both.sort_unstable();
        assert_eq!(
            unlisted_acp_agents(&available, OfferedTwin::Native, |_| false),
            both
        );
        assert_eq!(
            unlisted_acp_agents(&available, OfferedTwin::Native, |agent| agent == gemini),
            vec![antigravity]
        );
        let mut with_claude = vec![antigravity, claude, gemini];
        with_claude.sort_unstable();
        assert_eq!(
            unlisted_acp_agents(&available, OfferedTwin::Acp, |_| false),
            with_claude
        );
    }
}

use krad_domain::{
    model_label, split_context, AcpAgentId, AgentPreset, EnvironmentData, Host, ModelId,
    ModelOffer, Settings,
};
use krad_protocol::{AgentPlace, HostsSnapshot, LocalAgents};
use std::collections::HashMap;

pub(in crate::runtime::bridge) type Key = (Host, AgentPreset);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ModelListing<'a> {
    Unavailable,
    Listing,
    Listed,
    Failed(&'a str),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::runtime::bridge) enum Asked {
    Pending(std::time::Instant),
    Refused(String),
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(in crate::runtime::bridge) struct Listings {
    pub(super) runners: Vec<krad_domain::CloudRunner>,
    configured: Vec<AgentPreset>,
    usable_here: Vec<AgentPreset>,
    pub(super) acp_agents: Vec<(AcpAgentId, String)>,
    found: HashMap<Host, Vec<AgentPreset>>,
    pub(super) appearance: Option<std::sync::Arc<crate::ui::theme::Source>>,
    pub(super) terminal: (krad_domain::CopyMode, krad_domain::FontChoice),
    pub(super) code_size: Option<krad_domain::FontSize>,
    pub(super) families: Option<(String, String)>,
    failed: HashMap<Key, String>,
    saved: HashMap<AgentPreset, Vec<ModelOffer>>,
    pub(super) defaults: Option<crate::features::chat::start::Defaults>,
}

pub(in crate::runtime::bridge) const fn listed_by_runtime(harness: AgentPreset) -> bool {
    matches!(
        harness,
        AgentPreset::ClaudeCode
            | AgentPreset::Codex
            | AgentPreset::Antigravity
            | AgentPreset::Acp(_)
    )
}

fn saved_offer(id: &ModelId) -> ModelOffer {
    ModelOffer {
        value: id.as_str().to_owned(),
        name: model_label(id.as_str()),
        context: split_context(id.as_str()).1,
        ..ModelOffer::default()
    }
}

impl Listings {
    pub(in crate::runtime::bridge) fn installed(&self, host: &Host, harness: AgentPreset) -> bool {
        self.found
            .get(host)
            .is_some_and(|agents| agents.contains(&harness))
    }

    pub(super) fn is_missing(&self, host: &Host, harness: AgentPreset) -> bool {
        listed_by_runtime(harness)
            && self
                .found
                .get(host)
                .is_some_and(|agents| !agents.contains(&harness))
    }

    pub(in crate::runtime::bridge) fn failure(&self, key: &Key) -> Option<&str> {
        self.failed.get(key).map(String::as_str)
    }

    pub(in crate::runtime::bridge) fn saved(&self, harness: AgentPreset) -> &[ModelOffer] {
        self.saved.get(&harness).map_or(&[], Vec::as_slice)
    }

    pub(in crate::runtime::bridge) fn replace_hosts(
        &mut self,
        hosts: &HostsSnapshot,
        environments: &[EnvironmentData],
    ) {
        self.found.clear();
        for local in &hosts.local {
            self.found_here(local);
        }
        for found in &hosts.hosts {
            if let Some(env) = environments
                .iter()
                .find(|env| env.name == found.environment)
            {
                self.found_at(env.host.clone(), found.agents.clone());
            }
        }
        self.refresh_usable_here();
    }

    fn refresh_usable_here(&mut self) {
        let mut usable = self.found.get(&Host::Local).cloned().unwrap_or_default();
        for agent in AgentPreset::NATIVE {
            if self.configured.contains(&agent) && !usable.contains(&agent) {
                usable.push(agent);
            }
        }
        self.usable_here = usable;
    }

    pub(super) fn local_agents(&self) -> &[AgentPreset] {
        self.agents(&Host::Local)
    }

    pub(super) fn agents(&self, host: &Host) -> &[AgentPreset] {
        if host.is_local() {
            return &self.usable_here;
        }
        self.found.get(host).map_or(&[], Vec::as_slice)
    }

    pub(in crate::runtime::bridge) fn found_here(&mut self, local: &LocalAgents) {
        if local.place == AgentPlace::Native {
            self.found_at(Host::Local, local.agents.clone());
        }
    }

    pub(in crate::runtime::bridge) fn found_at(&mut self, host: Host, agents: Vec<AgentPreset>) {
        self.found.insert(host, agents);
        self.refresh_usable_here();
    }

    pub(in crate::runtime::bridge) fn listed(&mut self, key: &Key) {
        self.failed.remove(key);
    }

    pub(in crate::runtime::bridge) fn failed(&mut self, key: Key, error: String) {
        self.failed.insert(key, error);
    }

    pub(in crate::runtime::bridge) fn settings(&mut self, settings: &Settings) {
        self.code_size = settings.editor_font.size;
        self.terminal.0 = settings.copy_mode;
        self.terminal.1.clone_from(&settings.terminal_font);
        self.runners.clone_from(&settings.cloud.runners);
        self.configured = settings
            .harness_commands
            .iter()
            .filter_map(|(agent, cmd)| (!cmd.trim().is_empty()).then_some(*agent))
            .collect();
        self.refresh_usable_here();
        self.acp_agents = settings
            .acp
            .all_agents()
            .into_iter()
            .map(|agent| (agent.id, agent.name))
            .collect();
        let family = |name: Option<&str>, fallback: &str| {
            name.map(str::trim)
                .filter(|name| !name.is_empty())
                .unwrap_or(fallback)
                .to_owned()
        };
        self.families = Some((
            family(
                settings.interface_font.family.as_deref(),
                crate::FONT_FAMILIES.0,
            ),
            family(
                settings.editor_font.family.as_deref(),
                crate::FONT_FAMILIES.1,
            ),
        ));
        if self
            .appearance
            .as_ref()
            .is_none_or(|source| !source.matches(settings))
        {
            self.appearance = Some(std::sync::Arc::new(crate::ui::theme::Source::read(
                settings,
            )));
        }
        self.defaults = Some(settings.into());
        self.saved = settings
            .harness_models
            .iter()
            .filter(|(harness, _)| harness.takes_settings_models())
            .map(|(harness, models)| (*harness, models.iter().map(saved_offer).collect()))
            .filter(|(_, offers): &(_, Vec<_>)| !offers.is_empty())
            .collect();
    }
}

pub(in crate::runtime::bridge) fn state<'a>(
    listings: &'a Listings,
    asked: Option<&'a Asked>,
    key: &Key,
    listed: bool,
) -> ModelListing<'a> {
    if listed {
        return ModelListing::Listed;
    }
    if let Some(error) = listings.failure(key) {
        return ModelListing::Failed(error);
    }
    match asked {
        Some(Asked::Refused(error)) => ModelListing::Failed(error),
        Some(Asked::Pending(since)) if since.elapsed() >= super::REPLY_TIMEOUT => {
            ModelListing::Unavailable
        }
        Some(Asked::Pending(_)) => ModelListing::Listing,
        None => ModelListing::Unavailable,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_agent_with_its_own_command_counts_as_installed_here_only(
    ) -> Result<(), Box<dyn std::error::Error>> {
        let mut settings = Settings::default();
        settings
            .harness_commands
            .insert(AgentPreset::ClaudeCode, "/opt/claude".into());
        settings
            .harness_commands
            .insert(AgentPreset::Opencode, "  ".into());
        let away = Host::Ssh {
            destination: "devbox".parse()?,
        };
        let mut listings = Listings::default();
        listings.found_at(Host::Local, vec![AgentPreset::Codex]);
        listings.found_at(away.clone(), vec![AgentPreset::Codex]);
        listings.settings(&settings);
        assert_eq!(
            listings.local_agents(),
            [AgentPreset::Codex, AgentPreset::ClaudeCode]
        );
        assert_eq!(listings.agents(&away), [AgentPreset::Codex]);
        listings.found_at(Host::Local, vec![AgentPreset::ClaudeCode]);
        assert_eq!(listings.local_agents(), [AgentPreset::ClaudeCode]);
        assert!(!listings.installed(&Host::Local, AgentPreset::Codex));
        Ok(())
    }
}

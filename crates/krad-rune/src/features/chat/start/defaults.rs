use super::{Model, HARNESSES};
use crate::features::chat::effort;
use krad_domain::{AgentPreset, Effort, ModelId, ModelOffer, Settings, DEFAULT_CHAT_HARNESS};
use std::collections::HashMap;
use std::sync::Arc;

#[derive(Default, Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Selection {
    #[default]
    Automatic,
    Harness,
    Explicit,
}

#[derive(Default, Clone, Debug, PartialEq, Eq)]
pub(crate) struct Defaults {
    harness: AgentPreset,
    twin: krad_domain::OfferedTwin,
    candidates: Arc<[AgentPreset]>,
    agents: Arc<[(AgentPreset, String)]>,
    preferred: krad_domain::ModelPreferences,
    recent: HashMap<AgentPreset, ModelId>,
    efforts: HashMap<AgentPreset, Effort>,
}

impl From<&Settings> for Defaults {
    fn from(settings: &Settings) -> Self {
        let agents = settings.acp.all_agents();
        Self {
            candidates: AgentPreset::chat_harnesses(&agents).into(),
            harness: settings.default_harness,
            twin: settings.offered_twin,
            agents: agents
                .into_iter()
                .map(|agent| (AgentPreset::Acp(agent.id), agent.name))
                .collect(),
            preferred: settings.model_preferences.clone(),
            recent: settings
                .chat_defaults
                .iter()
                .filter_map(|(agent, choice)| Some((*agent, choice.model.clone()?)))
                .collect(),
            efforts: settings
                .chat_defaults
                .iter()
                .filter_map(|(agent, choice)| Some((*agent, choice.effort?)))
                .collect(),
        }
    }
}

impl Defaults {
    pub(crate) fn workspace_harness(&self, available: &[AgentPreset]) -> AgentPreset {
        crate::features::settings::defaults::resolve_harness(
            self.harness,
            self.twin,
            available,
            self.candidates.iter().copied(),
        )
    }
    fn slots(
        &self,
        preferred: AgentPreset,
        available: &[AgentPreset],
    ) -> [AgentPreset; HARNESSES.len()] {
        HARNESSES.map(|native| {
            if preferred.adapted_harness() == native {
                return preferred;
            }
            available
                .iter()
                .copied()
                .find(|&agent| {
                    agent.adapted_harness() == native
                        && agent != native
                        && (!available.contains(&native)
                            || native.as_offered(available, self.twin) == agent)
                        && self.agents.iter().any(|&(preset, _)| preset == agent)
                })
                .unwrap_or(native)
        })
    }

    pub(crate) fn offered(
        &self,
        current: AgentPreset,
        available: &[AgentPreset],
    ) -> Vec<(AgentPreset, String)> {
        providers(&self.slots(current, available), &self.agents)
            .map(|agent| (agent, provider_name(&self.agents, agent).to_owned()))
            .collect()
    }

    fn model(&self, harness: AgentPreset, offers: &[ModelOffer]) -> Option<ModelId> {
        let offered = |id: &ModelId| offers.iter().any(|offer| offer.answers_to(id.as_str()));
        self.preferred.new_chat_model(
            harness,
            self.recent.get(&harness),
            if offers.is_empty() {
                None
            } else {
                Some(&offered)
            },
        )
    }
}

fn providers<'a>(
    primary: &'a [AgentPreset],
    agents: &'a [(AgentPreset, String)],
) -> impl Iterator<Item = AgentPreset> + 'a {
    primary.iter().copied().chain(
        agents.iter().filter_map(|&(agent, _)| {
            (!HARNESSES.contains(&agent.adapted_harness())).then_some(agent)
        }),
    )
}

fn provider_name(agents: &[(AgentPreset, String)], harness: AgentPreset) -> &str {
    agents
        .iter()
        .find(|(preset, _)| *preset == harness)
        .map_or_else(|| harness.display_name(), |(_, name)| name.as_str())
}

pub(super) struct Applied {
    generation: Arc<()>,
    harness: AgentPreset,
    choice: Option<ModelId>,
    active: super::models::Active,
}

impl Model {
    pub(super) fn effort_levels(&self, offers: &[ModelOffer]) -> Vec<Effort> {
        let model = self.choice.as_ref().map(ModelId::as_str);
        effort::offered(self.harness, model, offers)
    }

    pub(super) fn active_effort(&self, levels: &[Effort]) -> Option<Effort> {
        effort::fitted(self.effort.or(self.remembered_effort), levels)
    }

    pub(crate) fn chat_choice(&self, offers: &[ModelOffer]) -> krad_domain::ChatChoice {
        krad_domain::ChatChoice {
            model: self.choice.clone(),
            effort: self.active_effort(&self.effort_levels(offers)),
            mode: Some(self.permission_mode),
            ..Default::default()
        }
    }

    pub(crate) fn follow_chat(&mut self, agent: AgentPreset, model: Option<ModelId>) {
        self.harness = agent;
        self.effort = None;
        self.choice = model;
        self.selection = if self.choice.is_some() {
            Selection::Explicit
        } else {
            Selection::Harness
        };
    }

    pub(super) fn active_model(&self, offers: &[ModelOffer]) -> super::models::Active {
        self.applied
            .as_ref()
            .filter(|last| last.harness == self.harness && last.choice == self.choice)
            .map_or_else(
                || super::models::active(self.harness, self.choice.as_ref(), offers),
                |last| last.active.clone(),
            )
    }

    pub(crate) fn providers(&self) -> impl Iterator<Item = AgentPreset> + '_ {
        providers(&self.primary, &self.agents)
    }

    pub(crate) fn provider_name(&self, harness: AgentPreset) -> &str {
        provider_name(&self.agents, harness)
    }

    pub(crate) fn sync_defaults<'a>(
        &mut self,
        generation: &Arc<()>,
        defaults: &Defaults,
        available: &[AgentPreset],
        offers: impl Fn(AgentPreset) -> &'a [ModelOffer],
    ) -> bool {
        if self.picker.is_some()
            || self.applied.as_ref().is_some_and(|last| {
                Arc::ptr_eq(&last.generation, generation)
                    && last.harness == self.harness
                    && last.choice == self.choice
            })
        {
            return false;
        }
        let mut changed = self.apply_defaults(defaults, available, &offers);
        let remembered = defaults.efforts.get(&self.harness).copied();
        changed |= self.remembered_effort != remembered;
        self.remembered_effort = remembered;
        let active =
            super::models::active(self.harness, self.choice.as_ref(), offers(self.harness));
        let updated = self
            .applied
            .as_ref()
            .is_none_or(|last| last.active != active);
        self.applied = Some(Applied {
            generation: Arc::clone(generation),
            harness: self.harness,
            choice: self.choice.clone(),
            active,
        });
        changed || updated
    }

    fn apply_defaults<'a>(
        &mut self,
        defaults: &Defaults,
        available: &[AgentPreset],
        offers: impl Fn(AgentPreset) -> &'a [ModelOffer],
    ) -> bool {
        let mut changed = !Arc::ptr_eq(&self.agents, &defaults.agents);
        if changed {
            self.agents = Arc::clone(&defaults.agents);
        }
        let selected = defaults.workspace_harness(available);
        let preferred = if self.selection == Selection::Automatic {
            selected
        } else {
            self.harness
        };
        let primary = defaults.slots(preferred, available);
        changed |= self.primary != primary;
        self.primary = primary;
        let harness = match self.selection {
            Selection::Automatic if self.providers().any(|preset| preset == selected) => selected,
            Selection::Automatic => DEFAULT_CHAT_HARNESS,
            Selection::Harness => self.harness,
            Selection::Explicit => return changed,
        };
        let choice = defaults.model(harness, offers(harness));
        if self.harness == harness && self.choice == choice {
            return changed;
        }
        self.harness = harness;
        self.choice = choice;
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use krad_domain::{ChatChoice, PermissionMode};

    fn defaults() -> Result<Defaults, &'static str> {
        let mut settings = Settings {
            default_harness: AgentPreset::Codex,
            ..Settings::default()
        };
        settings.chat_defaults.insert(
            AgentPreset::Codex,
            ChatChoice {
                model: ModelId::parse("previous"),
                mode: Some(PermissionMode::Auto),
                ..ChatChoice::default()
            },
        );
        let preferred = ModelId::parse("preferred").ok_or("invalid model")?;
        settings
            .model_preferences
            .defaults
            .insert(AgentPreset::Codex, preferred);
        Ok(Defaults::from(&settings))
    }

    #[test]
    fn the_default_precedes_the_previous_model_and_respects_the_catalog() -> Result<(), &'static str>
    {
        let mut model = Model::default();
        let defaults = defaults()?;
        assert!(model.apply_defaults(&defaults, &[], |_| &[]));
        assert_eq!(model.harness, AgentPreset::Codex);
        assert_eq!(model.choice, ModelId::parse("preferred"));
        assert_eq!(model.permission_mode, PermissionMode::Manual);
        let mut catalog = [ModelOffer {
            value: "previous".into(),
            ..ModelOffer::default()
        }];
        assert!(model.apply_defaults(&defaults, &[], |_| &catalog));
        assert_eq!(model.choice, ModelId::parse("previous"));
        catalog[0].aliases.push("preferred".into());
        assert!(model.apply_defaults(&defaults, &[], |_| &catalog));
        assert_eq!(model.choice, ModelId::parse("preferred"));
        assert!(!model.apply_defaults(&defaults, &[], |_| &catalog));
        Ok(())
    }

    #[test]
    fn a_new_catalog_cannot_override_a_manual_choice_or_an_explicit_reset(
    ) -> Result<(), &'static str> {
        let defaults = defaults()?;
        let mut model = Model {
            agents: defaults.agents.clone(),
            selection: Selection::Explicit,
            choice: ModelId::parse("mine"),
            ..Model::default()
        };
        model.draft.replace_text("unsent");
        assert!(!model.apply_defaults(&defaults, &[], |_| &[]));
        assert_eq!(model.harness, DEFAULT_CHAT_HARNESS);
        assert_eq!(model.choice, ModelId::parse("mine"));
        model.choice = None;
        assert!(!model.apply_defaults(&defaults, &[], |_| &[]));
        assert_eq!(model.choice, None);
        assert_eq!(model.draft.text, "unsent");
        Ok(())
    }

    #[test]
    fn choosing_another_provider_uses_its_own_model() -> Result<(), &'static str> {
        let defaults = defaults()?;
        let mut model = Model::default();
        model.apply_defaults(&defaults, &[], |_| &[]);
        model.selection = Selection::Harness;
        model.harness = AgentPreset::ClaudeCode;
        assert!(model.apply_defaults(&defaults, &[], |_| &[]));
        assert_eq!(model.harness, AgentPreset::ClaudeCode);
        assert_eq!(model.choice, None);
        Ok(())
    }

    #[test]
    fn unchanged_frames_reuse_the_model_label_until_the_catalog_changes() -> Result<(), &'static str>
    {
        let defaults = defaults()?;
        let mut model = Model::default();
        let generation = Arc::default();
        let mut offers = [ModelOffer {
            value: "preferred".into(),
            name: "First".into(),
            ..ModelOffer::default()
        }];
        assert!(model.sync_defaults(&generation, &defaults, &[], |_| &offers));
        let calls = std::cell::Cell::new(0);
        for _ in 0..60 {
            assert!(!model.sync_defaults(&generation, &defaults, &[], |_| {
                calls.set(calls.get() + 1);
                &offers
            }));
            assert_eq!(model.active_model(&[]).name, "First");
        }
        assert_eq!(calls.get(), 0);
        offers[0].name = "Updated".into();
        assert!(model.sync_defaults(&Arc::default(), &defaults, &[], |_| &offers));
        assert_eq!(model.active_model(&[]).name, "Updated");
        Ok(())
    }

    #[test]
    fn providers_share_one_slot_with_their_adapters_and_keep_the_selected_backend() {
        let defaults = Defaults::from(&Settings {
            default_harness: AgentPreset::ClaudeCode,
            ..Settings::default()
        });
        let mut model = Model::default();
        model.apply_defaults(&defaults, &HARNESSES, |_| &[]);
        for native in [
            AgentPreset::ClaudeCode,
            AgentPreset::Codex,
            AgentPreset::Opencode,
        ] {
            assert_eq!(
                model
                    .providers()
                    .filter(|h| h.adapted_harness() == native)
                    .collect::<Vec<_>>(),
                [native]
            );
        }
        for &(agent, _) in defaults
            .agents
            .iter()
            .filter(|(h, _)| HARNESSES.contains(&h.adapted_harness()))
        {
            model.harness = agent;
            model.selection = Selection::Explicit;
            model.apply_defaults(&defaults, &HARNESSES, |_| &[]);
            let name = model.provider_name(agent);
            assert_eq!(
                model
                    .providers()
                    .filter(|&h| model.provider_name(h) == name)
                    .collect::<Vec<_>>(),
                [agent]
            );
        }
    }
}

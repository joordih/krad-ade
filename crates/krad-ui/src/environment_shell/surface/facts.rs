use gpui_kit::App;
use krad_domain::{
    model_label, AgentPreset, AgentStatus, ContextSize, Effort, EffortSnap, EnvironmentName,
    ModelId, ModelOffer, ModelSource, TerminalId,
};
use std::path::Path;

use super::super::model_picker::{ModelChoice, ModelMarks};
use super::super::EnvironmentShell;
use super::structured::StructuredChat;
use super::transcript::TRANSCRIPT_HARNESS;
use super::{Backend, ChatView};

pub(super) struct ModelPick {
    pub(super) id: ModelId,
    pub(super) label: String,
    pub(super) current: bool,
    pub(super) harness: AgentPreset,
    pub(super) source: Option<ModelSource>,
    pub(super) description: Option<String>,
    pub(super) recommended: bool,
    pub(super) context: Option<ContextSize>,
    pub(super) missing: bool,
}

pub(super) struct Facts {
    pub(super) model: Option<String>,
    pub(super) model_missing: bool,
    pub(super) models: Vec<ModelPick>,
    pub(super) effort: Option<Effort>,
    pub(super) efforts: Vec<Effort>,
    pub(super) default_effort: Option<Effort>,
    pub(super) offers_effort: bool,
    pub(super) effort_notice: Option<EffortSnap>,
    pub(super) fast: Option<bool>,
    pub(super) thinking: Option<bool>,
    pub(super) context: Option<u16>,
    pub(super) reports_context: bool,
    pub(super) context_window: Option<u64>,
    pub(super) account: Option<String>,
}

fn settings_picks(
    models: Vec<ModelId>,
    current: Option<&str>,
    harness: AgentPreset,
) -> Vec<ModelPick> {
    models
        .into_iter()
        .map(|model| ModelPick {
            current: current.is_some_and(|current| current.contains(model.as_str())),
            label: model_label(model.as_str()),
            context: krad_domain::split_context(model.as_str()).1,
            id: model,
            harness,
            source: None,
            description: None,
            recommended: false,
            missing: false,
        })
        .collect()
}

fn offer_picks(
    offers: &[ModelOffer],
    current: Option<&str>,
    harness: AgentPreset,
) -> Vec<ModelPick> {
    offers
        .iter()
        .filter_map(|offer| {
            Some(ModelPick {
                id: ModelId::parse(&offer.value)?,
                label: offer.name.clone(),
                current: current.is_some_and(|current| offer.answers_to(current)),
                harness,
                source: offer.source.clone(),
                description: offer.description.clone(),
                recommended: offer.recommended,
                context: offer.context,
                missing: false,
            })
        })
        .collect()
}

fn missing_pick(model: &ModelId, harness: AgentPreset) -> ModelPick {
    ModelPick {
        id: model.clone(),
        label: model_label(model.as_str()),
        current: true,
        harness,
        source: None,
        description: None,
        recommended: false,
        context: krad_domain::split_context(model.as_str()).1,
        missing: true,
    }
}

fn transcript_facts(status: &AgentStatus, models: Vec<ModelId>) -> Facts {
    Facts {
        models: settings_picks(models, status.model_id.as_deref(), TRANSCRIPT_HARNESS),
        model: status.model_name.clone(),
        model_missing: false,
        default_effort: None,
        offers_effort: true,
        effort_notice: None,
        fast: None,
        effort: status
            .effort
            .as_deref()
            .and_then(|level| level.parse().ok()),
        efforts: TRANSCRIPT_HARNESS.offered_efforts().to_vec(),
        thinking: status.thinking,
        reports_context: status.context_used.is_some(),
        context: status.context_used,
        context_window: None,
        account: None,
    }
}

impl From<&ModelPick> for ModelChoice {
    fn from(pick: &ModelPick) -> Self {
        Self {
            id: Some(pick.id.clone()),
            label: pick.label.clone(),
            current: pick.current,
            section: pick.source.clone(),
            description: pick.description.clone(),
            recommended: pick.recommended,
            context: pick.context,
            missing: pick.missing,
            marks: ModelMarks::default(),
        }
    }
}

struct Offered<'a> {
    fallback: Option<&'a [ModelOffer]>,
    settings: Vec<ModelId>,
    others: Vec<ModelPick>,
}

impl StructuredChat {
    fn facts(&self, offered: Offered<'_>) -> Facts {
        let live = self.acp.live_models();
        let offers = live
            .as_ref()
            .map(|(offers, _)| offers.as_slice())
            .or_else(|| {
                self.catalog
                    .as_ref()
                    .map(|catalog| catalog.models.as_slice())
                    .filter(|models| !models.is_empty())
            })
            .or(offered.fallback);
        let chosen = live
            .as_ref()
            .and_then(|(_, current)| current.as_ref())
            .or(self.chosen_model.as_ref());
        let shown = offers.and_then(|offers| match chosen {
            Some(chosen) => offers
                .iter()
                .find(|offer| offer.answers_to(chosen.as_str())),
            None => offers
                .iter()
                .find(|offer| offer.recommended)
                .or_else(|| offers.first()),
        });
        let missing = chosen.filter(|_| offers.is_some() && shown.is_none());
        let mut models = offers.map_or_else(
            || settings_picks(offered.settings, chosen.map(ModelId::as_str), self.harness),
            |offers| {
                offer_picks(
                    offers,
                    shown.map(|shown| shown.value.as_str()),
                    self.harness,
                )
            },
        );
        if let Some(missing) = missing {
            models.insert(0, missing_pick(missing, self.harness));
        }
        models.extend(offered.others);
        let offers_effort = !self.harness.offered_efforts().is_empty()
            || offers.is_some_and(|offers| offers.iter().any(|offer| !offer.efforts.is_empty()));
        let facts = Facts {
            model: shown
                .map(|offer| offer.name.clone())
                .or_else(|| missing.map(|model| model_label(model.as_str())))
                .or_else(|| self.model.clone()),
            model_missing: missing.is_some(),
            models,
            effort: self.effort,
            efforts: shown.map_or_else(
                || self.harness.offered_efforts().to_vec(),
                |offer| offer.efforts.clone(),
            ),
            default_effort: shown.and_then(|offer| offer.default_effort),
            offers_effort,
            effort_notice: self.effort_notice,
            thinking: shown
                .filter(|offer| offer.thinking_off)
                .map(|_| self.thinking),
            context: self.context_used(),
            reports_context: self.reports_context(),
            context_window: self.context_window,
            fast: None,
            account: self
                .catalog
                .as_ref()
                .and_then(|catalog| catalog.subscription.clone()),
        };
        match self.acp.effort() {
            Some(acp) => Facts {
                effort: acp.current,
                efforts: acp.levels,
                default_effort: None,
                offers_effort: true,
                effort_notice: None,
                fast: acp.fast,
                ..facts
            },
            None => facts,
        }
    }
}

impl EnvironmentShell {
    pub(in crate::environment_shell) fn chats_on(
        &self,
        env: &EnvironmentName,
        root: Option<&Path>,
        harness: AgentPreset,
        cx: &App,
    ) -> bool {
        match harness {
            AgentPreset::Gateway => self.gateway(cx).ready(),
            AgentPreset::ClaudeCode
            | AgentPreset::Codex
            | AgentPreset::Opencode
            | AgentPreset::Antigravity
            | AgentPreset::CommandCode
            | AgentPreset::Acp(_) => self.agents_for(env, root, cx).contains(&harness),
            AgentPreset::Shell => false,
        }
    }

    pub(super) fn harness_offers<'a>(
        &'a self,
        harness: AgentPreset,
        cx: &'a App,
    ) -> Option<&'a [ModelOffer]> {
        let place = self.chat_place();
        if let Some(runner) = place.runner() {
            let offers = self
                .runtime
                .view
                .read(cx)
                .remotes
                .get(runner)
                .map_or(&[][..], |remote| remote.offers(&place.environment, harness));
            return (!offers.is_empty()).then_some(offers);
        }
        let host = self.active_host();
        let offers = match harness {
            AgentPreset::Gateway => self.gateway(cx).offers(),
            AgentPreset::ClaudeCode
            | AgentPreset::Codex
            | AgentPreset::Opencode
            | AgentPreset::Antigravity
            | AgentPreset::CommandCode
            | AgentPreset::Acp(_) => self.runtime.view.read(cx).models.of(&host, harness),
            AgentPreset::Shell => &[],
        };
        (!offers.is_empty()).then_some(offers)
    }

    fn settings_models(&self, harness: AgentPreset) -> Vec<ModelId> {
        if harness.takes_settings_models() {
            self.runtime.settings.models(harness)
        } else {
            Vec::new()
        }
    }

    pub(in crate::environment_shell) fn model_choices(
        &self,
        harness: AgentPreset,
        current: Option<&ModelId>,
        cx: &App,
    ) -> Vec<ModelChoice> {
        self.harness_picks(harness, current, cx)
            .iter()
            .map(ModelChoice::from)
            .collect()
    }

    fn harness_picks(
        &self,
        harness: AgentPreset,
        current: Option<&ModelId>,
        cx: &App,
    ) -> Vec<ModelPick> {
        let current = current.map(ModelId::as_str);
        match self.harness_offers(harness, cx) {
            Some(offers) => offer_picks(offers, current, harness),
            None => settings_picks(self.settings_models(harness), current, harness),
        }
    }

    pub(super) fn composer_facts(&self, id: TerminalId, chat: &ChatView, cx: &App) -> Facts {
        match &chat.chat.backend {
            Backend::Transcript(_) => {
                let status = self
                    .agent_status(&self.active, id, cx)
                    .cloned()
                    .unwrap_or_default();
                transcript_facts(&status, self.settings_models(TRANSCRIPT_HARNESS))
            }
            Backend::Structured(structured) => {
                let harness = structured.harness;
                let fresh = chat.chat.messages.is_empty() && structured.is_fresh();
                let root = self.active_group().map(|group| group.root.as_path());
                let others = if fresh {
                    let here = self
                        .chat_place()
                        .local()
                        .cloned()
                        .unwrap_or_else(|| self.active.clone());
                    let available = self.agents_for(&here, root, cx);
                    let in_cloud = self.cloud_placement_of(&here, id).is_some();
                    AgentPreset::chat_harnesses(&self.runtime.settings.acp.all_agents())
                        .into_iter()
                        .filter(|other| {
                            other.native_twin() != harness.native_twin()
                                && other.is_offered(available, self.runtime.settings.offered_twin)
                                && !(in_cloud && other.unavailable_in_cloud().is_some())
                                && self.chats_on(&here, root, *other, cx)
                        })
                        .flat_map(|other| self.harness_picks(other, None, cx))
                        .collect()
                } else {
                    Vec::new()
                };
                let offered = Offered {
                    fallback: self.harness_offers(harness, cx),
                    settings: self.settings_models(harness),
                    others,
                };
                structured.facts(offered)
            }
        }
    }
}

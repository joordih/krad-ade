use super::{
    accounts::Accounts, divider, dropdown, edit_settings, setting_row, Action, Model, HOVER,
};
use crate::{
    ui::widgets::{label, strip, WHITE},
    ui::widgets::{GOOD, MUTED, SUB},
    State,
};
use krad_domain::{
    model_label, AgentPreset, ChatChoice, Host, ModelId, ModelOffer, Settings, DEFAULT_CHAT_HARNESS,
};
use krad_protocol::ListedModels;
use rune::{col, El};
use std::collections::{HashMap, HashSet};

const HARNESS_DEFAULT: &str = "Harness default";
const NOT_OFFERED: &str = " · not offered";
const NO_MODELS: &str = "No models listed yet";
const OPTION_HEIGHT: f32 = 30.;
const OPTION_INSET: f32 = 10.;
const CHECK: &str = "✓";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Chooser {
    Harness,
    Model,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Defaults {
    pub(super) listed: HashMap<(Host, AgentPreset), Vec<ModelOffer>>,
    pub(super) agents: HashMap<Host, Vec<AgentPreset>>,
    pub(super) asked: HashSet<AgentPreset>,
    pub(super) chooser: Option<Chooser>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct NewChatDefaults {
    pub(crate) harness: AgentPreset,
    pub(crate) choice: ChatChoice,
}

const fn listed_by_runtime(harness: AgentPreset) -> bool {
    matches!(
        harness,
        AgentPreset::ClaudeCode
            | AgentPreset::Codex
            | AgentPreset::Antigravity
            | AgentPreset::Acp(_)
    )
}

fn chat_harnesses(settings: &Settings) -> Vec<AgentPreset> {
    AgentPreset::chat_harnesses(&settings.acp.all_agents())
        .into_iter()
        .filter(|preset| krad_runtime::runs_in_runtime(*preset))
        .collect()
}

pub(super) fn harness_name(settings: &Settings, harness: AgentPreset) -> String {
    harness
        .acp_agent()
        .and_then(|id| settings.acp.agent(id))
        .map_or_else(|| harness.display_name().to_owned(), |agent| agent.name)
}

fn offer_name(offer: &ModelOffer) -> String {
    let name = offer.name.trim();
    if name.is_empty() {
        model_label(&offer.value)
    } else {
        name.to_owned()
    }
}

fn saved_offer(id: &ModelId) -> ModelOffer {
    ModelOffer {
        value: id.as_str().to_owned(),
        name: model_label(id.as_str()),
        ..ModelOffer::default()
    }
}

pub(super) fn new_chat_harness(settings: &Settings, available: &[AgentPreset]) -> AgentPreset {
    resolve_harness(
        settings.default_harness,
        settings.offered_twin,
        available,
        AgentPreset::chat_harnesses(&settings.acp.all_agents()),
    )
}

pub(crate) fn resolve_harness(
    default: AgentPreset,
    twin: krad_domain::OfferedTwin,
    available: &[AgentPreset],
    candidates: impl IntoIterator<Item = AgentPreset>,
) -> AgentPreset {
    let chosen = default.as_offered(available, twin);
    chosen
        .has_structured_chat()
        .then_some(chosen)
        .into_iter()
        .chain(candidates)
        .find(|preset| krad_runtime::runs_in_runtime(*preset) && preset.is_offered(available, twin))
        .unwrap_or(DEFAULT_CHAT_HARNESS)
}

pub(super) fn new_chat_choice(
    settings: &Settings,
    harness: AgentPreset,
    offers: &[ModelOffer],
) -> ChatChoice {
    let remembered = settings
        .chat_defaults
        .get(&harness)
        .cloned()
        .unwrap_or_default();
    let offered = |model: &ModelId| offers.iter().any(|offer| offer.answers_to(model.as_str()));
    let listed: Option<&dyn Fn(&ModelId) -> bool> = if offers.is_empty() {
        None
    } else {
        Some(&offered)
    };
    let model =
        settings
            .model_preferences
            .new_chat_model(harness, remembered.model.as_ref(), listed);
    ChatChoice {
        model,
        ..remembered
    }
}

pub(super) fn new_chat_defaults<'a>(
    settings: &Settings,
    available: &[AgentPreset],
    offers: impl Fn(AgentPreset) -> &'a [ModelOffer],
) -> NewChatDefaults {
    let harness = new_chat_harness(settings, available);
    NewChatDefaults {
        harness,
        choice: new_chat_choice(settings, harness, offers(harness)),
    }
}

impl Model {
    pub(crate) fn new_chat_defaults<'a>(
        &self,
        available: &[AgentPreset],
        offers: impl Fn(AgentPreset) -> &'a [ModelOffer],
    ) -> NewChatDefaults {
        new_chat_defaults(&self.saved, available, offers)
    }

    fn listed_offers(&self, harness: AgentPreset) -> &[ModelOffer] {
        self.defaults
            .listed
            .get(&(self.host().clone(), harness))
            .map_or(&[][..], Vec::as_slice)
    }

    fn agents_here(&self) -> &[AgentPreset] {
        self.defaults
            .agents
            .get(self.host())
            .map_or(&[], Vec::as_slice)
    }

    pub(super) fn agents_found(&mut self, host: Host, agents: Vec<AgentPreset>) {
        let is_shown = host == *self.host();
        let is_new = self.defaults.agents.get(&host) != Some(&agents);
        self.defaults.agents.insert(host, agents);
        if is_shown && is_new && self.remote.is_some() {
            self.defaults.asked.clear();
            *self.accounts = Accounts::default();
            self.ask_host();
        }
    }

    pub(super) fn model_offers(&self, harness: AgentPreset) -> Vec<ModelOffer> {
        if harness == AgentPreset::Gateway {
            return super::gateway::offers(&self.gateway, &self.settings.gateway.models);
        }
        match self.listed_offers(harness) {
            [] => self
                .settings
                .harness_models
                .get(&harness)
                .map_or_else(Vec::new, |saved| saved.iter().map(saved_offer).collect()),
            listed => listed.to_vec(),
        }
    }

    pub(super) fn saved_new_chat(&self) -> NewChatDefaults {
        let gateway = super::gateway::offers(&self.gateway, &self.saved.gateway.models);
        self.new_chat_defaults(self.agents_here(), |harness| match harness {
            AgentPreset::Gateway => gateway.as_slice(),
            _ => self.listed_offers(harness),
        })
    }

    pub(super) fn chosen_harness(&self) -> AgentPreset {
        self.settings.default_harness
    }

    pub(super) fn request_models(&mut self) {
        let harness = self.chosen_harness();
        if !listed_by_runtime(harness)
            || !self.listed_offers(harness).is_empty()
            || self.defaults.asked.contains(&harness)
        {
            return;
        }
        if self.queue(Action::ListModels(self.spot(), harness)) {
            self.defaults.asked.insert(harness);
        }
    }

    pub(super) fn toggle_chooser(&mut self, chooser: Chooser) {
        if !self.editable() {
            self.defaults.chooser = None;
            return;
        }
        self.defaults.chooser = if self.defaults.chooser == Some(chooser) {
            None
        } else {
            Some(chooser)
        };
    }

    pub(super) fn choose_harness(&mut self, harness: AgentPreset) {
        self.defaults.chooser = None;
        self.mutate(|settings| settings.default_harness = harness);
        self.request_models();
    }

    pub(super) fn choose_model(&mut self, model: Option<ModelId>) {
        self.defaults.chooser = None;
        let harness = self.chosen_harness();
        self.mutate(|settings| {
            let defaults = &mut settings.model_preferences.defaults;
            match model {
                Some(model) => {
                    defaults.insert(harness, model);
                }
                None => {
                    defaults.remove(&harness);
                }
            }
        });
    }

    pub(super) fn listed(&mut self, listed: ListedModels) {
        if listed.host == *self.host() {
            self.defaults.asked.remove(&listed.harness);
        }
        let key = (listed.host, listed.harness);
        if listed.models.is_empty() {
            self.defaults.listed.remove(&key);
        } else {
            self.defaults.listed.insert(key, listed.models);
        }
    }
}

fn option_row(
    key: String,
    text: &str,
    selected: bool,
    on_press: impl Fn(&mut State) + 'static,
) -> El {
    strip(8.)
        .h(OPTION_HEIGHT)
        .px(OPTION_INSET)
        .radius(6.)
        .key(key)
        .label(text)
        .role("menuitemradio")
        .checked(selected)
        .focusable(true)
        .hover_fill(crate::ui::theme::overlay(HOVER))
        .on_press(on_press)
        .child(
            label(text, 14., if selected { WHITE } else { SUB })
                .grow(1.)
                .min_w(0.)
                .truncate_fade(),
        )
        .child(label(if selected { CHECK } else { "" }, 13., GOOD))
}

fn options(rows: Vec<El>) -> El {
    rows.into_iter()
        .fold(col().key("default-options").pb(12.).gap(2.), El::child)
        .role("menu")
        .modal(true, |s: &mut State| {
            edit_settings(s, |model| model.defaults.chooser = None);
        })
}

fn harness_choices(m: &Model) -> Vec<AgentPreset> {
    let current = m.chosen_harness();
    let mut harnesses = if m.current_section() == Some(super::GENERAL) {
        AgentPreset::listed(&m.settings.acp.all_agents()).collect()
    } else {
        chat_harnesses(&m.settings)
    };
    if !harnesses.contains(&current) {
        harnesses.insert(0, current);
    }
    let mut choices: Vec<AgentPreset> = Vec::new();
    for agent in harnesses {
        let native = agent.adapted_harness();
        let Some(slot) = choices
            .iter_mut()
            .find(|item| item.adapted_harness() == native)
        else {
            choices.push(agent);
            continue;
        };
        let available = m.agents_here();
        let preferred = native.as_offered(available, m.settings.offered_twin);
        let rank = |candidate| {
            (
                candidate == current,
                available.contains(&candidate),
                candidate == preferred,
            )
        };
        if rank(agent) > rank(*slot) {
            *slot = agent;
        }
    }
    choices
}

fn harness_options(m: &Model) -> El {
    let current = m.chosen_harness();
    options(
        harness_choices(m)
            .into_iter()
            .enumerate()
            .map(|(index, harness)| {
                option_row(
                    format!("default-harness-option-{index}"),
                    &harness_name(&m.settings, harness),
                    harness == current,
                    move |s: &mut State| edit_settings(s, |model| model.choose_harness(harness)),
                )
            })
            .collect(),
    )
}

fn model_options(m: &Model) -> El {
    let harness = m.chosen_harness();
    let current = m.settings.model_preferences.default_for(harness).cloned();
    let offers = m.model_offers(harness);
    let mut rows = vec![option_row(
        "default-model-option-none".to_owned(),
        HARNESS_DEFAULT,
        current.is_none(),
        |s: &mut State| edit_settings(s, |model| model.choose_model(None)),
    )];
    if let Some(stale) = current
        .as_ref()
        .filter(|model| !offers.iter().any(|offer| offer.answers_to(model.as_str())))
    {
        let model = stale.clone();
        rows.push(option_row(
            "default-model-option-kept".to_owned(),
            &format!("{}{NOT_OFFERED}", model_label(stale.as_str())),
            true,
            move |s: &mut State| {
                let model = model.clone();
                edit_settings(s, move |m| m.choose_model(Some(model)));
            },
        ));
    }
    for (index, offer) in offers.iter().enumerate() {
        let Some(id) = ModelId::parse(&offer.value) else {
            continue;
        };
        let selected = current
            .as_ref()
            .is_some_and(|model| offer.answers_to(model.as_str()));
        rows.push(option_row(
            format!("default-model-option-{index}"),
            &offer_name(offer),
            selected,
            move |s: &mut State| {
                let model = id.clone();
                edit_settings(s, move |m| m.choose_model(Some(model)));
            },
        ));
    }
    if offers.is_empty() {
        rows.push(
            label(NO_MODELS, 13., MUTED)
                .key("default-model-empty")
                .px(OPTION_INSET)
                .py(6.),
        );
    }
    options(rows)
}

fn model_value(m: &Model) -> String {
    m.settings
        .model_preferences
        .default_for(m.chosen_harness())
        .map_or_else(
            || HARNESS_DEFAULT.to_owned(),
            |model| model_label(model.as_str()),
        )
}

fn saved_summary(m: &Model) -> String {
    let start = m.saved_new_chat();
    let harness = harness_name(&m.saved, start.harness);
    start.choice.model.map_or_else(
        || format!("{harness} · {HARNESS_DEFAULT}"),
        |model| format!("{harness} · {}", model_label(model.as_str())),
    )
}

pub(super) fn harness_row(m: &Model, title: &'static str, detail: &'static str) -> El {
    let harness = harness_name(&m.settings, m.chosen_harness());
    let mut rows = col().child(setting_row(
        title,
        detail,
        dropdown("pref-default-harness", &harness, |s: &mut State| {
            edit_settings(s, |model| model.toggle_chooser(Chooser::Harness));
        }),
    ));
    if m.defaults.chooser == Some(Chooser::Harness) {
        rows = rows.child(harness_options(m));
    }
    rows
}

pub(super) fn defaults_rows(m: &Model) -> El {
    let mut rows = harness_row(
        m,
        "Default harness for new chats",
        "Used when a session opens without a template",
    );
    rows = rows.child(divider()).child(setting_row(
        "Default model for new chats",
        "Preferred model of the default harness",
        dropdown("pref-default-model", &model_value(m), |s: &mut State| {
            edit_settings(s, |model| {
                model.request_models();
                model.toggle_chooser(Chooser::Model);
            });
        }),
    ));
    if m.defaults.chooser == Some(Chooser::Model) {
        rows = rows.child(model_options(m));
    }
    rows.child(divider()).child(setting_row(
        "New chats start with",
        "What settings.json holds now, after Apply",
        label(&saved_summary(m), 14., WHITE)
            .key("pref-new-chat-saved")
            .max_w(262.)
            .wrap(),
    ))
}

#[cfg(test)]
#[path = "../../../tests/flows/settings_defaults.rs"]
mod tests;

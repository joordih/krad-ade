use agent_client_protocol_schema::v1::{
    InitialSessionConfigOption, SessionConfigOption, SessionConfigSelect, SessionModeState,
};
use krad_domain::{
    AcpConfigCategory, AcpConfigChoice, AcpConfigOption, AcpConfigValue, AcpEffort, AcpMode,
    AcpModeId, AcpModel, AcpModelId, AcpModels, AcpModes, AcpOffered, AcpWanted, ModelOffer,
    SWITCH_OFF, SWITCH_ON,
};
use std::collections::BTreeSet;

use crate::harness::acp::config;
use crate::harness::acp::ids::domain_mode_id;
use crate::harness::acp::setup::SessionModelState;

const SWITCH_ON_NAME: &str = "On";
const SWITCH_OFF_NAME: &str = "Off";

#[derive(Clone, Debug, PartialEq, Eq)]
enum InitialValue {
    Select(String),
    Boolean(bool),
}

pub(super) fn switch_on(value: &AcpConfigValue) -> Option<bool> {
    match value.0.as_str() {
        SWITCH_ON => Some(true),
        SWITCH_OFF => Some(false),
        _ => None,
    }
}

pub(crate) fn offered(
    mode_state: Option<SessionModeState>,
    model_offers: Option<SessionModelState>,
    config: &[SessionConfigOption],
) -> AcpOffered {
    Choices::reported(mode_state, model_offers, config).offered()
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Setter {
    Method,
    Config(krad_domain::AcpConfigOptionId),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Offered<T> {
    pub(super) offer: T,
    pub(super) setter: Setter,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct Choices {
    pub(super) modes: Option<Offered<AcpModes>>,
    pub(super) models: Option<Offered<AcpModels>>,
    pub(super) others: Vec<AcpConfigOption>,
    boolean_options: BTreeSet<krad_domain::AcpConfigOptionId>,
}

fn modes_from_state(state: SessionModeState) -> AcpModes {
    AcpModes {
        current: domain_mode_id(&state.current_mode_id),
        available: state
            .available_modes
            .into_iter()
            .map(|mode| AcpMode {
                id: domain_mode_id(&mode.id),
                name: mode.name,
                description: mode.description,
            })
            .collect(),
    }
}

fn models_from_state(state: SessionModelState) -> AcpModels {
    AcpModels {
        current: state.current_model_id,
        available: state
            .available_models
            .into_iter()
            .map(|model| AcpModel {
                id: model.model_id,
                name: model.name,
                description: model.description,
            })
            .collect(),
    }
}

fn configured_modes(select: &SessionConfigSelect) -> AcpModes {
    AcpModes {
        current: AcpModeId(config::value(&select.current_value).0),
        available: config::choices(select)
            .into_iter()
            .map(|choice| AcpMode {
                id: AcpModeId(config::value(&choice.value).0),
                name: choice.name.clone(),
                description: choice.description.clone(),
            })
            .collect(),
    }
}

fn configured_models(select: &SessionConfigSelect) -> AcpModels {
    AcpModels {
        current: AcpModelId(config::value(&select.current_value).0),
        available: config::choices(select)
            .into_iter()
            .map(|choice| AcpModel {
                id: AcpModelId(config::value(&choice.value).0),
                name: choice.name.clone(),
                description: choice.description.clone(),
            })
            .collect(),
    }
}

fn select_option(option: &SessionConfigOption, select: &SessionConfigSelect) -> AcpConfigOption {
    AcpConfigOption {
        id: config::option_id(option),
        name: config::option_name(option).to_owned(),
        description: config::option_description(option).map(str::to_owned),
        category: config::category(option),
        current: config::value(&select.current_value),
        choices: config::choices(select)
            .into_iter()
            .map(|choice| AcpConfigChoice {
                value: config::value(&choice.value),
                name: choice.name.clone(),
                description: choice.description.clone(),
            })
            .collect(),
    }
}

fn switch_value(on: bool) -> AcpConfigValue {
    AcpConfigValue(if on { SWITCH_ON } else { SWITCH_OFF }.to_owned())
}

fn boolean_option(
    option: &SessionConfigOption,
    boolean: &agent_client_protocol_schema::v1::SessionConfigBoolean,
) -> AcpConfigOption {
    AcpConfigOption {
        id: config::option_id(option),
        name: config::option_name(option).to_owned(),
        description: config::option_description(option).map(str::to_owned),
        category: config::category(option),
        current: switch_value(boolean.current_value),
        choices: vec![
            AcpConfigChoice {
                value: AcpConfigValue(SWITCH_ON.to_owned()),
                name: SWITCH_ON_NAME.to_owned(),
                description: None,
            },
            AcpConfigChoice {
                value: AcpConfigValue(SWITCH_OFF.to_owned()),
                name: SWITCH_OFF_NAME.to_owned(),
                description: None,
            },
        ],
    }
}

fn other_option(option: &SessionConfigOption) -> Option<AcpConfigOption> {
    if let Some(select) = config::select_kind(option) {
        return Some(select_option(option, select));
    }
    config::boolean_kind(option).map(|boolean| boolean_option(option, boolean))
}

fn selected(
    options: &[SessionConfigOption],
    category: AcpConfigCategory,
) -> Option<(&SessionConfigOption, &SessionConfigSelect)> {
    options.iter().find_map(|option| {
        if config::category(option) != Some(category) {
            return None;
        }
        config::select_kind(option).map(|select| (option, select))
    })
}

impl Choices {
    pub(super) fn reported(
        reported_modes: Option<SessionModeState>,
        offered_models: Option<SessionModelState>,
        config: &[SessionConfigOption],
    ) -> Self {
        let mut choices = Self {
            modes: reported_modes.map(|state| Offered {
                offer: modes_from_state(state),
                setter: Setter::Method,
            }),
            models: offered_models.map(|state| Offered {
                offer: models_from_state(state),
                setter: Setter::Method,
            }),
            others: Vec::new(),
            boolean_options: BTreeSet::new(),
        };
        choices.configure(config);
        choices
    }

    pub(super) fn configure(&mut self, config: &[SessionConfigOption]) {
        let mode = selected(config, AcpConfigCategory::Mode)
            .map(|(option, select)| (option.clone(), select.clone()));
        let model = selected(config, AcpConfigCategory::Model)
            .map(|(option, select)| (option.clone(), select.clone()));
        let taken = |id: &krad_domain::AcpConfigOptionId| {
            [
                mode.as_ref().map(|(option, _)| option),
                model.as_ref().map(|(option, _)| option),
            ]
            .into_iter()
            .flatten()
            .any(|taken| config::option_id(taken) == *id)
        };
        self.others = config
            .iter()
            .filter(|option| match config::select_kind(option) {
                Some(_) => !taken(&config::option_id(option)),
                None => true,
            })
            .filter_map(other_option)
            .collect();
        self.boolean_options = config
            .iter()
            .filter(|option| config::boolean_kind(option).is_some())
            .map(config::option_id)
            .collect();
        if let Some((option, select)) = mode {
            self.modes = Some(Offered {
                offer: configured_modes(&select),
                setter: Setter::Config(config::option_id(&option)),
            });
        }
        if let Some((option, select)) = model {
            self.models = Some(Offered {
                offer: configured_models(&select),
                setter: Setter::Config(config::option_id(&option)),
            });
        }
    }

    pub(super) fn mode_is(&mut self, current: AcpModeId) -> Option<&AcpModes> {
        let modes = &mut self.modes.as_mut()?.offer;
        modes.current = current;
        Some(modes)
    }

    pub(super) fn offers_other(
        &self,
        id: &krad_domain::AcpConfigOptionId,
        value: &AcpConfigValue,
    ) -> bool {
        self.others
            .iter()
            .any(|option| &option.id == id && option.offers(value))
    }

    pub(super) fn other_is_already(
        &self,
        id: &krad_domain::AcpConfigOptionId,
        value: &AcpConfigValue,
    ) -> bool {
        self.others
            .iter()
            .any(|option| &option.id == id && &option.current == value)
    }

    pub(super) fn option_is(
        &mut self,
        id: &krad_domain::AcpConfigOptionId,
        current: AcpConfigValue,
    ) {
        if let Some(option) = self.others.iter_mut().find(|option| &option.id == id) {
            option.current = current;
        }
    }

    pub(super) fn is_boolean(&self, id: &krad_domain::AcpConfigOptionId) -> bool {
        self.boolean_options.contains(id)
    }

    pub(super) fn model_is(&mut self, current: AcpModelId) -> Option<&AcpModels> {
        let models = &mut self.models.as_mut()?.offer;
        models.current = current;
        Some(models)
    }

    pub(crate) fn offered(&self) -> AcpOffered {
        AcpOffered {
            models: self.models.as_ref().map_or_else(Vec::new, |models| {
                models
                    .offer
                    .available
                    .iter()
                    .map(ModelOffer::from)
                    .collect()
            }),
            modes: self.modes.as_ref().map(|modes| modes.offer.clone()),
            options: self.others.clone(),
        }
    }

    pub(super) fn initial_config_options(
        &self,
        config: &[SessionConfigOption],
        wanted: &AcpWanted,
        model: Option<&AcpModelId>,
    ) -> Vec<InitialSessionConfigOption> {
        let mut desired: Vec<(krad_domain::AcpConfigOptionId, InitialValue)> = Vec::new();
        let put = |desired: &mut Vec<(krad_domain::AcpConfigOptionId, InitialValue)>,
                   id: krad_domain::AcpConfigOptionId,
                   value: InitialValue| {
            if let Some(existing) = desired.iter_mut().find(|(kept, _)| *kept == id) {
                existing.1 = value;
            } else {
                desired.push((id, value));
            }
        };
        if let Some(effort) = wanted.effort {
            for (id, value) in AcpEffort::choose(&self.others, effort) {
                if wanted.options.iter().any(|(chosen, _)| chosen == &id) {
                    continue;
                }
                if let Some(initial) = self.initial_value(&id, &value) {
                    put(&mut desired, id, initial);
                }
            }
        }
        for (id, value) in &wanted.options {
            if let Some(initial) = self.initial_value(id, value) {
                put(&mut desired, id.clone(), initial);
            }
        }
        if let Some(mode) = &wanted.mode {
            if let Some(modes) = &self.modes {
                if let Setter::Config(id) = &modes.setter {
                    if modes.offer.current != *mode
                        && modes.offer.available.iter().any(|known| &known.id == mode)
                    {
                        put(
                            &mut desired,
                            id.clone(),
                            InitialValue::Select(mode.0.clone()),
                        );
                    }
                }
            }
        }
        if let Some(model) = model {
            if let Some(models) = &self.models {
                if let Setter::Config(id) = &models.setter {
                    if let Some(offered) = models.offer.answering(&model.0) {
                        if offered.id != models.offer.current {
                            put(
                                &mut desired,
                                id.clone(),
                                InitialValue::Select(offered.id.0.clone()),
                            );
                        }
                    }
                }
            }
        }
        config
            .iter()
            .filter_map(|option| {
                let id = config::option_id(option);
                let (_, value) = desired.iter().find(|(kept, _)| kept == &id)?;
                Some(match value {
                    InitialValue::Select(value) => config::initial_select(&id, value.clone()),
                    InitialValue::Boolean(value) => config::initial_boolean(&id, *value),
                })
            })
            .collect()
    }

    fn initial_value(
        &self,
        id: &krad_domain::AcpConfigOptionId,
        value: &AcpConfigValue,
    ) -> Option<InitialValue> {
        if self.other_is_already(id, value) {
            return None;
        }
        if self.is_boolean(id) {
            return switch_on(value).map(InitialValue::Boolean);
        }
        self.offers_other(id, value)
            .then(|| InitialValue::Select(value.0.clone()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use krad_domain::AcpOptionRole;
    use serde_json::json;

    fn config(value: serde_json::Value) -> Vec<SessionConfigOption> {
        serde_json::from_value(value).unwrap_or_default()
    }

    #[test]
    fn config_options_win_over_the_mode_and_model_lists() {
        let modes: Option<SessionModeState> = serde_json::from_value(json!({
            "currentModeId": "ask",
            "availableModes": [{"id": "ask", "name": "Ask"}]
        }))
        .ok();
        let options = config(json!([
            {"id": "mode", "name": "Session Mode", "category": "mode", "type": "select",
             "currentValue": "build",
             "options": [{"value": "build", "name": "Build"}, {"value": "plan", "name": "Plan"}]},
            {"id": "model", "name": "Model", "category": "model", "type": "select",
             "currentValue": "big-pickle", "options": [{"value": "big-pickle", "name": "Big Pickle"}]},
            {"id": "effort", "name": "Thought level", "category": "thought_level", "type": "select",
             "currentValue": "high", "options": [{"value": "low", "name": "Low"}, {"value": "high", "name": "High"}]}
        ]));
        let choices = Choices::reported(modes, None, &options);
        let others: Vec<(&str, &str)> = choices
            .others
            .iter()
            .map(|option| (option.id.0.as_str(), option.current.0.as_str()))
            .collect();
        assert_eq!(others, [("effort", "high")]);
        assert!(choices.offers_other(
            &krad_domain::AcpConfigOptionId("effort".to_owned()),
            &AcpConfigValue("low".to_owned())
        ));
        assert!(!choices.offers_other(
            &krad_domain::AcpConfigOptionId("mode".to_owned()),
            &AcpConfigValue("build".to_owned())
        ));
        let modes = choices
            .modes
            .as_ref()
            .map(|modes| (&modes.offer.current, &modes.setter));
        assert_eq!(
            modes,
            Some((
                &AcpModeId("build".to_owned()),
                &Setter::Config(krad_domain::AcpConfigOptionId("mode".to_owned()))
            ))
        );
        assert_eq!(
            choices
                .models
                .and_then(|models| models.offer.current_model().map(|model| model.name.clone())),
            Some("Big Pickle".to_owned())
        );
    }

    #[test]
    fn claude_agent_acp_s_options_keep_their_category_for_the_composer() {
        let options = config(json!([
            {"id": "mode", "name": "Mode", "category": "mode", "type": "select", "currentValue": "auto",
             "options": [{"value": "default", "name": "Manual"}, {"value": "auto", "name": "Auto"}]},
            {"id": "model", "name": "Model", "category": "model", "type": "select", "currentValue": "opus",
             "options": [{"value": "default", "name": "Default (recommended)"}, {"value": "opus", "name": "Opus 5.5"}]},
            {"id": "effort", "name": "Effort", "category": "thought_level", "type": "select",
             "currentValue": "medium",
             "options": [{"value": "default", "name": "Default"}, {"value": "low", "name": "Low"},
                         {"value": "medium", "name": "Medium"}, {"value": "high", "name": "High"},
                         {"value": "xhigh", "name": "Xhigh"}, {"value": "max", "name": "Max"}]},
            {"id": "fast", "name": "Fast mode", "category": "model_config", "type": "select",
             "currentValue": "off", "options": [{"value": "on", "name": "On"}, {"value": "off", "name": "Off"}]},
            {"id": "ultracode", "name": "Ultracode", "category": "model_config", "type": "select",
             "currentValue": "off", "options": [{"value": "on", "name": "On"}, {"value": "off", "name": "Off"}]},
            {"id": "agent", "name": "Agent", "type": "select", "currentValue": "default",
             "options": [{"value": "default", "name": "Default"}]}
        ]));
        let choices = Choices::reported(None, None, &options);
        let roles: Vec<(&str, AcpOptionRole)> = choices
            .others
            .iter()
            .map(|option| (option.id.0.as_str(), option.role()))
            .collect();
        assert_eq!(
            roles,
            [
                ("effort", AcpOptionRole::Effort),
                ("fast", AcpOptionRole::Fast),
                ("ultracode", AcpOptionRole::Ultracode),
                ("agent", AcpOptionRole::Persona),
            ]
        );
        assert!(choices.modes.is_some() && choices.models.is_some());
    }

    #[test]
    fn boolean_config_options_show_as_on_off_choices_and_keep_their_wire_kind() {
        let options = config(json!([
            {"id": "fast", "name": "Fast mode", "category": "model_config", "type": "boolean",
             "currentValue": true},
            {"id": "color", "name": "Colour", "type": "select", "currentValue": "red",
             "options": [{"value": "red", "name": "Red"}]}
        ]));
        let choices = Choices::reported(None, None, &options);
        let fast = choices
            .others
            .iter()
            .find(|option| option.id.0 == "fast")
            .unwrap_or_else(|| unreachable!("the boolean option is offered"));
        assert_eq!(fast.current.0, SWITCH_ON);
        let values: Vec<&str> = fast
            .choices
            .iter()
            .map(|choice| choice.value.0.as_str())
            .collect();
        assert_eq!(values, [SWITCH_ON, SWITCH_OFF]);
        let names: Vec<&str> = fast
            .choices
            .iter()
            .map(|choice| choice.name.as_str())
            .collect();
        assert_eq!(names, [SWITCH_ON_NAME, SWITCH_OFF_NAME]);
        assert!(choices.is_boolean(&krad_domain::AcpConfigOptionId("fast".to_owned())));
        assert!(!choices.is_boolean(&krad_domain::AcpConfigOptionId("color".to_owned())));
    }

    #[test]
    fn the_stable_lists_are_set_through_their_own_methods() {
        let models: Option<SessionModelState> = serde_json::from_value(json!({
            "currentModelId": "sonnet",
            "availableModels": [{"modelId": "sonnet", "name": "Sonnet"}, {"modelId": "opus", "name": "Opus"}]
        }))
        .ok();
        let mut choices = Choices::reported(None, models, &[]);
        assert_eq!(
            choices.models.as_ref().map(|models| &models.setter),
            Some(&Setter::Method)
        );
        let current = choices
            .model_is(AcpModelId("opus".to_owned()))
            .map(|models| models.current.clone());
        assert_eq!(current, Some(AcpModelId("opus".to_owned())));
        assert!(choices.mode_is(AcpModeId("x".to_owned())).is_none());
    }
}

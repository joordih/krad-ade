use super::{card, edit_settings, label, strip, Model, State, GOOD, HOVER, SUB, WHITE};
use krad_domain::{GatewayModel, ModelId, ModelOffer};
use krad_protocol::GatewayState;
use rune::{col, el, El, ScrollSpec};

const ROW: f32 = 34.;
const MAX_HEIGHT: f32 = ROW * 6.;

pub(crate) fn offers(state: &GatewayState, chosen: &[ModelId]) -> Vec<ModelOffer> {
    let GatewayState::Ready { models, .. } = state else {
        return Vec::new();
    };
    chosen
        .iter()
        .filter_map(|id| {
            models
                .iter()
                .find(|m| m.offer.value == id.as_str())
                .map(|m| m.offer.clone())
        })
        .collect()
}

impl Model {
    fn served(&self, index: usize) -> Option<&GatewayModel> {
        match &self.gateway {
            GatewayState::Ready { models, .. } => models.get(index),
            _ => None,
        }
    }

    fn toggle_gateway(&mut self, index: usize, id: &ModelId) {
        if self
            .served(index)
            .is_none_or(|m| m.offer.value != id.as_str())
        {
            return;
        }
        self.mutate(|settings| {
            let chosen = &mut settings.gateway.models;
            if chosen.contains(id) {
                chosen.retain(|model| model != id);
            } else {
                chosen.push(id.clone());
            }
        });
    }
}

fn option(s: &State, index: usize) -> El {
    let Some(m) = s.home.settings_ref() else {
        return el();
    };
    let Some(model) = m.served(index) else {
        return el();
    };
    let value = model.offer.value.as_str();
    let Some(id) = ModelId::parse(value) else {
        return el();
    };
    let selected = m.settings.gateway.models.contains(&id);
    let name = model.offer.name.trim();
    let mut row = strip(8.)
        .h(ROW)
        .px(8.)
        .radius(6.)
        .role("checkbox")
        .label(value.to_owned())
        .checked(selected)
        .child(label(if selected { "✓" } else { "" }, 14., GOOD).w(16.))
        .child(label(value, 14., WHITE).min_w(0.).grow(1.).truncate_fade());
    if !name.is_empty() && name != value {
        row = row.child(label(name, 13., SUB).max_w(200.).truncate_fade());
    }
    if m.editable() {
        row = row
            .focusable(true)
            .press_on_return()
            .hover_fill(crate::ui::theme::overlay(HOVER))
            .on_press(move |s: &mut State| edit_settings(s, |m| m.toggle_gateway(index, &id)));
    }
    row
}

pub(super) fn choices(m: &Model) -> Option<El> {
    let GatewayState::Ready { models, .. } = &m.gateway else {
        return None;
    };
    let title = if models.is_empty() {
        "Gateway returned no models"
    } else {
        "Choose Gateway models for Home and chat"
    };
    let mut panel = card().py(12.).gap(8.).child(label(title, 14., WHITE));
    if !models.is_empty() {
        let list = col()
            .w_full()
            .focus_group()
            .growth(rune::GrowthSpec::default())
            .virtual_rows_version(models.len())
            .virtual_rows(
                models.len(),
                ROW,
                |_: &State, i| format!("gateway-model-{i}").into(),
                option,
            );
        panel = panel.child(
            col()
                .max_h(MAX_HEIGHT)
                .scroll(ScrollSpec::default())
                .child(list),
        );
    }
    Some(panel)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::features::settings::{Access, Action};
    use krad_domain::{LoginPlace, Settings, Vendor};

    fn endpoint(ids: &[&str]) -> GatewayState {
        GatewayState::Ready {
            place: LoginPlace::Keyring,
            models: ids
                .iter()
                .map(|id| GatewayModel {
                    offer: ModelOffer {
                        value: (*id).into(),
                        ..ModelOffer::default()
                    },
                    vendor: Vendor::Other,
                })
                .collect(),
        }
    }

    #[test]
    fn gateway_choices_require_apply_and_ignore_stale_rows() -> Result<(), &'static str> {
        let mut m = Model::from_settings(Settings::default());
        m.pending.clear();
        m.access = Access::Live;
        m.gateway = endpoint(&["one", "two"]);
        m.show(crate::shell::SettingsPage::Gateway);
        assert_eq!(m.sections[m.selected].name, "Gateway");
        let id = ModelId::parse("one").ok_or("model")?;
        m.toggle_gateway(0, &id);
        assert_eq!(m.saved.gateway.models, []);
        assert!(m.dirty());
        assert!(m.take_action().is_none());
        m.discard();
        assert!(!m.dirty());
        m.gateway = endpoint(&["two", "one"]);
        m.toggle_gateway(0, &id);
        assert!(!m.dirty());
        m.toggle_gateway(1, &id);
        m.toggle_gateway(1, &id);
        assert!(!m.dirty());
        m.toggle_gateway(1, &id);
        m.request_apply();
        let Some(Action::Save(sent)) = m.take_action() else {
            return Err("save");
        };
        assert_eq!(sent.gateway.models, std::slice::from_ref(&id));
        m.set_read_only("locked");
        m.toggle_gateway(1, &id);
        assert_eq!(m.settings.gateway.models, []);
        Ok(())
    }
}

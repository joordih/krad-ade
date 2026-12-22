use super::{
    c, card, edit_settings, font, label, strip, Model, State, INPUT_BORDER, MUTED, SUB, WHITE,
};
use crate::ui::widgets::{button, BAD};
use krad_domain::{ContextWindow, ModelId};
use rune::{col, text_input, El, TextEdit};
use std::collections::{BTreeMap, BTreeSet};

const PAGE: usize = 4;

#[derive(Default)]
pub(super) struct Windows {
    ids: Vec<ModelId>,
    fields: BTreeMap<ModelId, TextEdit>,
    page: usize,
}

fn parse(text: &str) -> Result<Option<ContextWindow>, ()> {
    let value = text.trim();
    if value.is_empty() {
        return Ok(None);
    }
    value
        .parse::<u64>()
        .ok()
        .and_then(|n| ContextWindow::try_from(n).ok())
        .map(Some)
        .ok_or(())
}

impl Windows {
    pub(super) fn sync(&mut self, gateway: &krad_domain::GatewaySettings) {
        let ids: BTreeSet<_> = gateway
            .models
            .iter()
            .chain(gateway.context_windows.keys())
            .chain(self.fields.keys())
            .collect();
        self.ids = ids.into_iter().cloned().collect();
    }

    pub(super) fn invalid(&self) -> bool {
        self.fields
            .values()
            .any(|field| parse(&field.text).is_err())
    }
}

impl Model {
    fn window_input(&mut self, id: &ModelId) -> Option<&mut TextEdit> {
        if !self.editable() || self.windows.ids.binary_search(id).is_err() {
            return None;
        }
        let text = self.window_text(id);
        Some(
            self.windows
                .fields
                .entry(id.clone())
                .or_insert_with(|| TextEdit::new(&text)),
        )
    }

    fn window_text(&self, id: &ModelId) -> String {
        self.settings
            .gateway
            .context_windows
            .get(id)
            .map_or_else(String::new, |w| w.tokens().to_string())
    }

    fn update_window(&mut self, id: &ModelId) {
        if !self.editable() {
            return;
        }
        let Some(field) = self.windows.fields.get(id) else {
            return;
        };
        let Ok(value) = parse(&field.text) else {
            return;
        };
        self.mutate(|settings| {
            let limits = &mut settings.gateway.context_windows;
            if let Some(window) = value {
                limits.insert(id.clone(), window);
            } else {
                limits.remove(id);
            }
        });
    }
}

fn field_row(m: &Model, id: &ModelId) -> El {
    let fallback = TextEdit::new(m.window_text(id));
    let field = m.windows.fields.get(id).unwrap_or(&fallback);
    let invalid = parse(&field.text).is_err();
    let default = ContextWindow::DEFAULT.tokens().to_string();
    let edit = id.clone();
    let changed = id.clone();
    let reset = id.clone();
    let input = text_input(field, font(13., 400.))
        .key(format!("gateway-limit-{}", id.as_str()))
        .label(format!("Context tokens for {}", id.as_str()))
        .single_line()
        .read_only(!m.editable())
        .invalid(invalid)
        .color(c(WHITE))
        .placeholder(&default, c(MUTED))
        .grow(1.)
        .on_edit_opt(move |s: &mut State| s.home.settings_mut()?.window_input(&edit))
        .on_input_change(move |s: &mut State, _| edit_settings(s, |m| m.update_window(&changed)));
    let border = if invalid {
        c(BAD)
    } else {
        crate::ui::theme::overlay(INPUT_BORDER)
    };
    let row = strip(10.)
        .key(format!("gateway-window-{}", id.as_str()))
        .child(
            label(id.as_str(), 14., WHITE)
                .min_w(0.)
                .grow(1.)
                .truncate_fade(),
        )
        .child(
            strip(0.)
                .w(118.)
                .h(32.)
                .px(8.)
                .radius(6.)
                .border(1., border)
                .child(input),
        )
        .child(
            button("Default", false)
                .key(format!("gateway-reset-{}", id.as_str()))
                .role("button")
                .label(format!("Reset context window for {}", id.as_str()))
                .focusable(m.editable())
                .press_on_return()
                .on_press(move |s: &mut State| {
                    edit_settings(s, |m| {
                        if let Some(field) = m.window_input(&reset) {
                            *field = TextEdit::new("");
                            m.update_window(&reset);
                        }
                    });
                }),
        );
    if invalid {
        return col().gap(4.).child(row).child(
            label(
                "Enter a positive whole number or leave blank for the default.",
                13.,
                BAD,
            )
            .wrap(),
        );
    }
    row
}

pub(super) fn view(m: &Model) -> Option<El> {
    let ids = &m.windows.ids;
    let last = ids.len().checked_sub(1)? / PAGE;
    let page = m.windows.page.min(last);
    let mut heading = strip(8.).child(label("Context window · tokens", 14., WHITE).grow(1.));
    for (next, title) in [
        (page.checked_sub(1), "Previous"),
        ((page < last).then_some(page + 1), "Next"),
    ] {
        if let Some(n) = next {
            heading = heading.child(
                button(title, false)
                    .key(format!("gateway-limits-{title}"))
                    .role("button")
                    .label(title)
                    .focusable(true)
                    .press_on_return()
                    .on_press(move |s: &mut State| edit_settings(s, |m| m.windows.page = n)),
            );
        }
    }
    let mut panel = card()
        .key("gateway-limits")
        .py(14.)
        .gap(10.)
        .child(heading)
        .child(
            label(
                &format!(
                    "New Gateway chats use {} tokens unless you set a limit here.",
                    ContextWindow::DEFAULT.tokens()
                ),
                13.,
                SUB,
            )
            .wrap(),
        );
    for id in ids.iter().skip(page * PAGE).take(PAGE) {
        panel = panel.child(field_row(m, id));
    }
    Some(panel)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::features::settings::{Access, Action};
    use krad_domain::Settings;

    fn enter(m: &mut Model, id: &ModelId, text: &str) -> Result<(), &'static str> {
        *m.window_input(id).ok_or("no input")? = TextEdit::new(text);
        m.update_window(id);
        Ok(())
    }

    #[test]
    fn only_valid_limits_can_be_applied_and_discard_clears_invalid_text() -> Result<(), &'static str>
    {
        let id = ModelId::parse("example").ok_or("id")?;
        let mut settings = Settings::default();
        settings.gateway.models.push(id.clone());
        let mut m = Model::from_settings(settings);
        m.pending.clear();
        m.access = Access::Live;
        m.show(crate::shell::SettingsPage::Gateway);
        for bad in ["0", "-1", "1.5", "200k", "18446744073709551616"] {
            enter(&mut m, &id, bad)?;
            assert!(m.windows.invalid());
            assert!(m.dirty());
            m.request_apply();
            assert!(m.take_action().is_none());
        }
        m.discard();
        assert!(!m.dirty());
        assert_eq!(m.window_input(&id).ok_or("reset")?.text, "");
        enter(&mut m, &id, "128000")?;
        assert_eq!(m.settings.gateway.context_windows[&id].tokens(), 128_000);
        enter(&mut m, &id, "invalid")?;
        m.request_apply();
        assert!(m.take_action().is_none());
        enter(&mut m, &id, "32000")?;
        m.request_apply();
        let Some(Action::Save(saved)) = m.take_action() else {
            return Err("save");
        };
        assert_eq!(saved.gateway.context_windows[&id].tokens(), 32_000);
        assert!(m.window_input(&id).is_none());
        Ok(())
    }

    #[test]
    fn unavailable_models_keep_editable_limits_and_reset_independently() -> Result<(), &'static str>
    {
        let id = ModelId::parse("old").ok_or("id")?;
        let other = ModelId::parse("new").ok_or("id")?;
        let mut settings = Settings::default();
        settings.gateway.models.push(other.clone());
        settings
            .gateway
            .context_windows
            .insert(id.clone(), ContextWindow::DEFAULT);
        let mut m = Model::from_settings(settings);
        m.access = Access::Live;
        enter(&mut m, &other, "4096")?;
        enter(&mut m, &id, "")?;
        assert!(!m.settings.gateway.context_windows.contains_key(&id));
        assert_eq!(m.settings.gateway.context_windows[&other].tokens(), 4096);
        m.set_read_only("locked");
        assert!(m.window_input(&other).is_none());
        assert_eq!(
            m.settings.gateway.context_windows[&id],
            ContextWindow::DEFAULT
        );
        Ok(())
    }
}

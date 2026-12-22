use super::{caption, input, item, Form, Model, State, AGENTS, INK, MUTED};
use crate::{shell::team::Picker, ui::provider, ui::theme::wash};
use krad_domain::{AgentPreset, Effort, ModelOffer};
use rune::{col, row, spacer, El, ScrollSpec, TextEdit};

const ROLES: [&str; 4] = ["Leader", "Planner", "Coder", "Reviewer"];
const FUNCTIONS: [&str; 4] = [
    "Directs & summarizes",
    "Designs the approach",
    "Implements & tests",
    "Checks the result",
];
const CODEX: &[Effort] = &[Effort::Low, Effort::Medium, Effort::High, Effort::ExtraHigh];
const LIST_HEIGHT: f32 = 128.;
const COMPACT: f32 = 620.;
const AGENT_WIDTH: f32 = 156.;
const EFFORT_WIDTH: f32 = 124.;
const ROLE_WIDTH: f32 = 150.;

fn levels<'a>(agent: AgentPreset, id: &str, offers: &'a [ModelOffer]) -> &'a [Effort] {
    if let Some(model) = offers.iter().find(|offer| offer.answers_to(id.trim())) {
        if !model.efforts.is_empty() || agent != AgentPreset::ClaudeCode {
            return &model.efforts;
        }
    }
    match agent {
        AgentPreset::Codex => CODEX,
        AgentPreset::Opencode if !id.trim().is_empty() => &Effort::ALL,
        _ => agent.offered_efforts(),
    }
}

fn allowed<'a>(m: &'a Model, form: &Form, index: usize) -> &'a [Effort] {
    let (agent, edit) = &form.roles[index];
    levels(*agent, &edit.text, m.bridge.local_models(*agent))
}

pub(super) fn incompatible(m: &Model, form: &Form) -> Option<&'static str> {
    form.efforts.iter().enumerate().find_map(|(index, level)| {
        level
            .is_some_and(|value| !allowed(m, form, index).contains(&value))
            .then_some(ROLES[index])
    })
}

fn trigger(form: &Form, picker: Picker, label: String) -> El {
    item(form.list == Some(picker))
        .key(picker.trigger())
        .role("button")
        .label(label)
        .press_on_return()
        .on_press(move |s: &mut State| {
            if let Some(form) = &mut s.home.teams.form {
                form.list = (form.list != Some(picker)).then_some(picker);
            }
        })
}

fn agents(form: &Form, index: usize) -> El {
    let mut list = row().gap(4.).w_full().flex_wrap();
    for (i, agent) in AGENTS.into_iter().enumerate() {
        let name = agent.display_name();
        list = list.child(
            item(agent == form.roles[index].0)
                .key(format!("team-agent-option-{index}-{i}"))
                .role("button")
                .label(name)
                .press_on_return()
                .child(provider::mark(name))
                .child(caption(name, INK))
                .on_press(move |s: &mut State| {
                    if let Some(form) = &mut s.home.teams.form {
                        if form.roles[index].0 != agent {
                            form.roles[index] = (agent, TextEdit::new(""));
                            form.efforts[index] = None;
                        }
                        form.list = Some(Picker::Model(index));
                    }
                }),
        );
    }
    list
}

fn efforts(m: &Model, form: &Form, index: usize) -> El {
    let levels = allowed(m, form, index);
    let mut list = row().items_center().gap(4.).w_full().flex_wrap();
    let default = if index == 0 { "Chat effort" } else { "Default" };
    for (i, value) in std::iter::once(None)
        .chain(levels.iter().copied().map(Some))
        .enumerate()
    {
        let name = value.map_or(default, Effort::label);
        let selected = form.efforts[index] == value;
        list = list.child(
            item(selected)
                .key(format!("team-effort-option-{index}-{i}"))
                .role("button")
                .label(name)
                .press_on_return()
                .child(caption(name, if selected { INK } else { MUTED }))
                .on_press(move |s: &mut State| {
                    if let Some(form) = &mut s.home.teams.form {
                        form.efforts[index] = value;
                        form.list = None;
                    }
                }),
        );
    }
    if levels.is_empty() {
        list = list.child(caption("Select a model that supports effort.", MUTED).wrap());
    }
    list
}

fn models(m: &Model, form: &Form, index: usize) -> El {
    let (agent, edit) = &form.roles[index];
    let offers = m.bridge.local_models(*agent);
    let mut list = col()
        .key(format!("models-for-{index}"))
        .max_h(LIST_HEIGHT)
        .scroll(ScrollSpec::default());
    for (i, (name, value)) in std::iter::once(("Default model", ""))
        .chain(offers.iter().map(|o| (o.name.as_str(), o.value.as_str())))
        .enumerate()
    {
        let id = value.to_owned();
        let name = if name.is_empty() { value } else { name };
        let selected = edit.text == id;
        list = list.child(
            item(selected)
                .key(format!("team-offer-{index}-{i}"))
                .label(name.to_owned())
                .role("button")
                .press_on_return()
                .child(caption(name, INK).grow(1.).min_w(0.).truncate_fade())
                .child(caption(if selected { "✓" } else { "" }, INK))
                .on_press(move |s: &mut State| {
                    if let Some(form) = &mut s.home.teams.form {
                        let (agent, edit) = &mut form.roles[index];
                        edit.replace_text(id.clone());
                        let options = levels(*agent, &id, s.home.bridge.local_models(*agent));
                        form.efforts[index] = form.efforts[index].filter(|e| options.contains(e));
                        form.list = None;
                    }
                }),
        );
    }
    list
}

pub(super) fn view(m: &Model, form: &Form, index: usize, width: f32) -> El {
    let (agent, edit) = &form.roles[index];
    let label = ROLES[index];
    let name = agent.display_name();
    let harness = trigger(form, Picker::Agent(index), format!("{label} agent"))
        .w(AGENT_WIDTH)
        .child(provider::mark(name))
        .child(caption(name, INK).grow(1.).min_w(0.).truncate_fade())
        .child(caption("⌄", MUTED));
    let field = input(edit)
        .key(format!("team-model-{index}"))
        .label(format!("{label} model"))
        .placeholder("Default model", crate::ui::theme::color(MUTED))
        .on_edit_opt(move |s: &mut State| Some(&mut s.home.teams.form.as_mut()?.roles[index].1));
    let picker =
        trigger(form, Picker::Model(index), format!("{label} model list")).child(caption("⌄", INK));
    let value = form.efforts[index];
    let default = if index == 0 { "From chat" } else { "Default" };
    let effort = trigger(form, Picker::Effort(index), format!("{label} effort"))
        .w(EFFORT_WIDTH)
        .child(
            caption(value.map_or(default, Effort::label), INK)
                .grow(1.)
                .min_w(0.)
                .truncate_fade(),
        )
        .child(caption("⌄", MUTED));
    let title = col()
        .w(ROLE_WIDTH)
        .child(caption(label, INK))
        .child(caption(FUNCTIONS[index], MUTED).truncate_fade());
    let model = row()
        .items_center()
        .grow(1.)
        .min_w(0.)
        .gap(4.)
        .child(field)
        .child(picker);
    let mut block = col()
        .key(format!("team-role-{index}"))
        .w_full()
        .gap(6.)
        .py(8.)
        .child(rune::el().w_full().h(1.).fill(wash().alpha(0.09)));
    let line = row().w_full().items_center().gap(6.).child(title);
    block = if width < COMPACT {
        block
            .child(
                line.child(spacer())
                    .child(caption("Effort", MUTED))
                    .child(effort),
            )
            .child(row().w_full().gap(6.).child(harness).child(model))
    } else {
        block.child(line.child(harness).child(model).child(effort))
    };
    match form.list {
        Some(Picker::Model(i)) if i == index => block.child(models(m, form, index)),
        Some(Picker::Agent(i)) if i == index => block.child(agents(form, index)),
        Some(Picker::Effort(i)) if i == index => block.child(efforts(m, form, index)),
        _ => block,
    }
}

pub(super) fn headings(width: f32) -> Option<El> {
    (width >= COMPACT).then(|| {
        row()
            .w_full()
            .gap(6.)
            .child(caption("Role", MUTED).w(ROLE_WIDTH))
            .child(caption("Agent", MUTED).w(AGENT_WIDTH).pl(10.))
            .child(caption("Model", MUTED).grow(1.).pl(8.))
            .child(caption("Effort", MUTED).w(EFFORT_WIDTH).pl(10.))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn team_orchestration_effort_uses_the_model_catalog_including_aliases() {
        let offers = [ModelOffer {
            value: "model".into(),
            aliases: vec!["alias".into()],
            efforts: vec![Effort::Low, Effort::High],
            ..ModelOffer::default()
        }];
        assert_eq!(
            levels(AgentPreset::Codex, " alias ", &offers),
            [Effort::Low, Effort::High]
        );
        assert_eq!(levels(AgentPreset::Opencode, "", &offers), &[]);
        assert_eq!(levels(AgentPreset::ClaudeCode, "", &[]), Effort::ALL);
    }
}

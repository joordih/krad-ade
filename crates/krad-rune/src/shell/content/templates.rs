use super::{caption, item, menu_surface, switcher, Model, INK, MUTED, SECONDARY};
use crate::{
    shell::{
        templates::{Picker, CANCEL},
        workspace::action,
        Load, Menu,
    },
    State,
};
use rune::{col, row, spacer, El, ScrollSpec, Tx};

const WIDTH: f32 = 490.;
const HEIGHT: f32 = 482.;
const MARGIN: f32 = 12.;
const ROW: f32 = 52.;
const START: &str = "Start session";
const SEND: &str = "Start and send";

fn entry(picker: &Picker, index: usize) -> El {
    let (title, detail, enabled) = if picker.selected.is_some() {
        let Load::Ready(issues) = &picker.issues else {
            return col();
        };
        let Some(issue) = issues.get(index) else {
            return col();
        };
        (
            format!("#{}  {}", issue.number, issue.title),
            issue.web_url.clone(),
            true,
        )
    } else {
        let Load::Ready(items) = &picker.catalog else {
            return col();
        };
        let Some(item) = items.get(index) else {
            return col();
        };
        match &item.template {
            Ok(t) => {
                let agent = t
                    .harness
                    .map_or("Default agent", krad_domain::AgentPreset::display_name);
                let mut detail = vec![agent];
                if let Some(model) = &t.model {
                    detail.push(model.as_str());
                }
                if t.uses_issue() {
                    detail.push("Choose issue");
                }
                if t.worktree.is_some() {
                    detail.push("New worktree");
                }
                (t.name.clone(), detail.join(" · "), true)
            }
            Err(error) => (item.id.as_str().to_owned(), error.to_string(), false),
        }
    };
    let body = col()
        .min_w(0.)
        .grow(1.)
        .shrink()
        .child(caption(&title, INK).truncate_fade())
        .child(caption(&detail, MUTED).truncate_fade());
    if !enabled {
        return item(false)
            .role("button")
            .press_on_return()
            .h(ROW)
            .px(10.)
            .items_center()
            .label(format!("Show template error · {title} · {detail}"))
            .on_press(move |s: &mut State| s.home.templates.problem = Some(detail.clone()))
            .child(body);
    }
    item(false)
        .h(ROW)
        .role("button")
        .label(title)
        .press_on_return()
        .child(body)
        .child(caption("›", MUTED))
        .on_press(move |s: &mut State, tx: &mut Tx| s.home.pick_template_row(index, tx))
}

fn list(picker: &Picker) -> El {
    let count = if picker.selected.is_some() {
        match &picker.issues {
            Load::Ready(items) if items.is_empty() => return caption("No issues found", MUTED),
            Load::Ready(items) => items.len(),
            Load::Failed(message) => return caption(message, SECONDARY).role("alert").wrap(),
            _ => return caption("Loading issues…", MUTED),
        }
    } else {
        match &picker.catalog {
            Load::Ready(items) if items.is_empty() => {
                return caption("No templates in .krad-ade/templates", MUTED)
            }
            Load::Ready(items) => items.len(),
            Load::Failed(message) => return caption(message, SECONDARY).role("alert").wrap(),
            _ => return caption("Reading templates…", MUTED),
        }
    };
    let issues = picker.selected.is_some();
    col()
        .key(if issues {
            "issue-list"
        } else {
            "template-list"
        })
        .min_h(0.)
        .shrink()
        .scroll(ScrollSpec::default())
        .child(
            col()
                .w_full()
                .focus_group()
                .no_focus_follows()
                .growth(rune::GrowthSpec::default())
                .virtual_rows_version((issues, count))
                .virtual_rows(
                    count,
                    ROW,
                    move |_: &State, i| {
                        format!("{}-{i}", if issues { "issue" } else { "template" }).into()
                    },
                    |s: &State, i| entry(&s.home.templates, i),
                ),
        )
}

fn preview(plan: &crate::runtime::bridge::TemplatePlan) -> El {
    let launch = &plan.launch;
    let model = plan
        .choice
        .model
        .as_ref()
        .map_or("Default model", krad_domain::ModelId::as_str);
    let mut details = col()
        .gap(6.)
        .padding(6.)
        .child(caption(&launch.session_name, INK).wrap())
        .child(
            caption(
                &format!("{} · {model} · Manual", plan.harness.display_name()),
                SECONDARY,
            )
            .wrap(),
        );
    if let Some(branch) = &launch.worktree {
        details = details.child(caption(&format!("New worktree · {branch}"), SECONDARY).wrap());
    }
    if let Some(servers) = &launch.mcp_servers {
        let names = servers
            .iter()
            .map(krad_domain::McpServerName::as_str)
            .collect::<Vec<_>>()
            .join(", ");
        details = details.child(
            caption(
                &format!("MCP · {}", if names.is_empty() { "None" } else { &names }),
                SECONDARY,
            )
            .wrap(),
        );
    }
    if let Some(text) = &launch.prompt {
        details = details
            .child(caption("First message", MUTED))
            .child(caption(text, INK).wrap());
    }
    col()
        .key("template-preview")
        .min_h(0.)
        .shrink()
        .scroll(ScrollSpec::default())
        .child(details)
}

pub(super) fn popup(m: &Model, width: f32, height: f32) -> El {
    let picker = &m.templates;
    let docs = picker.agent.docs.is_some();
    let w = (if docs { 620. } else { WIDTH }).min((width - 2. * MARGIN).max(0.));
    let title = if docs {
        "Generate documentation"
    } else if picker.agent.open {
        "New terminal agent"
    } else if picker.plan.is_some() {
        "New session"
    } else if picker.selected.is_some() {
        "Choose an issue"
    } else {
        "Session templates"
    };
    let project = m.group().map_or("", |g| g.name.as_str());
    let mut panel = menu_surface()
        .key("session-templates")
        .role("dialog")
        .label(title)
        .absolute((width - w) / 2., MARGIN)
        .w(w)
        .max_h((if docs { 660. } else { HEIGHT }).min((height - 2. * MARGIN).max(0.)))
        .padding(MARGIN)
        .gap(8.)
        .child(
            row()
                .key("template-title")
                .items_center()
                .gap(10.)
                .px(6.)
                .child(caption(title, INK))
                .child(caption(project, MUTED).min_w(0.).shrink().truncate_fade()),
        );
    if picker.pending() {
        return switcher::overlay_menu(
            panel.child(caption("Starting session…", MUTED).key("template-starting")),
            width,
            height,
        );
    }
    let mut actions = row().key("template-actions").gap(6.).items_center();
    if picker.plan.is_some()
        || picker.selected.is_some() && matches!(picker.catalog, Load::Ready(_))
    {
        actions = actions.child(
            action("Back")
                .press_on_return()
                .on_press(|s: &mut State, tx: &mut Tx| s.home.template_back(tx)),
        );
    }
    actions = actions.child(spacer()).child(
        action(CANCEL)
            .press_on_return()
            .on_press(|s: &mut State| s.home.menu = Menu::Closed),
    );
    if picker.agent.open {
        let (form, valid) = crate::shell::templates::agent::form(m);
        panel = panel.child(form);
        if m.can_use_templates() && valid {
            actions = actions.child(
                action(if docs {
                    "Generate notes"
                } else {
                    "Start agent"
                })
                .press_on_return()
                .fill(crate::ui::theme::color(super::SELECTED))
                .on_press(|s: &mut State| s.home.confirm_template()),
            );
        }
    } else if let Some(plan) = &picker.plan {
        panel = panel.child(preview(plan));
        if m.can_use_templates() {
            let label = if plan.launch.prompt.is_some() {
                SEND
            } else {
                START
            };
            actions = actions.child(
                action(label)
                    .press_on_return()
                    .fill(crate::ui::theme::color(super::SELECTED))
                    .on_press(|s: &mut State| s.home.confirm_template()),
            );
        } else {
            panel = panel.child(caption("Project unavailable", MUTED));
        }
    } else if picker.project.is_some() {
        panel = panel.child(list(picker));
    }
    if let Some(problem) = &picker.problem {
        panel = panel.child(
            caption(problem, SECONDARY)
                .key("template-error")
                .role("alert")
                .wrap(),
        );
    }
    switcher::overlay_menu(panel.child(actions), width, height)
}

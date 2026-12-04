use gpui_kit::{div, px, rgb, AnyElement, Context, IntoElement, ParentElement, Styled};
use krad_domain::{IntegrationItem, IntegrationReport, IntegrationTask};
use krad_protocol::{Answer, Command, IntegrationCommand};

use super::sections::settings_section;
use super::{panel_card, EnvironmentShell};
use crate::components::{Button, ButtonVariant, IconName};
use crate::theme::{palette, LINE_SM, TEXT_SM};

const SECTION_TITLE: &str = "Agent integration";
const SECTION_HINT: &str = "The krad skill teaches Claude Code, Codex and opencode the agents bus. It is installed on this environment's host only when you ask, and removing it touches only a skill krad installed.";
const CHECK: &str = "Check";
const INSTALL: &str = "Install";
const REMOVE: &str = "Remove";
const NOT_CHECKED: &str = "Not checked yet";
const CHECKING: &str = "Checking…";
const BTN_CHECK: &str = "integration-check";
const BTN_INSTALL: &str = "integration-install";
const BTN_REMOVE: &str = "integration-remove";
const AGENT_SEPARATOR: &str = ", ";

#[derive(Default)]
pub(super) enum IntegrationUi {
    #[default]
    Unchecked,
    Working,
    Shown(IntegrationReport),
    Failed(String),
}

fn item_line(item: &IntegrationItem) -> String {
    let agents: Vec<&str> = item.agents.iter().map(|agent| agent.label()).collect();
    let outcome = item
        .error
        .clone()
        .or_else(|| item.action.map(|action| action.name().to_owned()))
        .unwrap_or_else(|| item.state.name().to_owned());
    format!(
        "{}: {outcome} · {}",
        agents.join(AGENT_SEPARATOR),
        item.path.display()
    )
}

impl EnvironmentShell {
    fn run_integration(&mut self, task: IntegrationTask, cx: &mut Context<Self>) {
        let Some(ui) = self.settings_ui.as_mut() else {
            return;
        };
        ui.integration = IntegrationUi::Working;
        let command = Command::Integration(IntegrationCommand::Run {
            environment: self.active.clone(),
            task,
            agents: Vec::new(),
        });
        let asked = self.runtime.ask(command, cx);
        cx.spawn(async move |this, cx| {
            let answered = asked.await;
            this.update(cx, |shell, cx| {
                let Some(ui) = shell.settings_ui.as_mut() else {
                    return;
                };
                ui.integration = match answered {
                    Ok(Answer::Integration { report }) => IntegrationUi::Shown(*report),
                    Ok(_) => IntegrationUi::Unchecked,
                    Err(error) => IntegrationUi::Failed(error.to_string()),
                };
                cx.notify();
            })
            .unwrap_or_default();
        })
        .detach();
        cx.notify();
    }

    pub(super) fn integration_section(&self, cx: &mut Context<Self>) -> AnyElement {
        let pal = palette(cx);
        let shown = self.settings_ui.as_ref().map(|ui| &ui.integration);
        let lines: Vec<String> = match shown.unwrap_or(&IntegrationUi::Unchecked) {
            IntegrationUi::Unchecked => vec![NOT_CHECKED.to_owned()],
            IntegrationUi::Working => vec![CHECKING.to_owned()],
            IntegrationUi::Shown(report) => report.items.iter().map(item_line).collect(),
            IntegrationUi::Failed(error) => vec![error.clone()],
        };
        let mut rows: Vec<AnyElement> = lines
            .into_iter()
            .map(|line| {
                div()
                    .text_size(px(TEXT_SM))
                    .line_height(px(LINE_SM))
                    .text_color(rgb(pal.text_default))
                    .child(line)
                    .into_any_element()
            })
            .collect();
        let button = |id: &'static str, label: &'static str, task: IntegrationTask, icon| {
            Button::new(id)
                .label(label)
                .icon(icon)
                .small()
                .variant(ButtonVariant::Secondary)
                .on_click(cx.listener(move |this: &mut Self, _, _, cx| {
                    this.run_integration(task, cx);
                }))
                .into_any_element()
        };
        rows.push(
            div()
                .flex()
                .flex_row()
                .gap(px(TEXT_SM / 2.0))
                .child(button(
                    BTN_CHECK,
                    CHECK,
                    IntegrationTask::Status,
                    IconName::Refresh,
                ))
                .child(button(
                    BTN_INSTALL,
                    INSTALL,
                    IntegrationTask::Setup,
                    IconName::Add,
                ))
                .child(button(
                    BTN_REMOVE,
                    REMOVE,
                    IntegrationTask::Remove,
                    IconName::Minus,
                ))
                .into_any_element(),
        );
        settings_section(
            SECTION_TITLE,
            Some(SECTION_HINT),
            [panel_card(rows, pal)],
            pal,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use krad_domain::{IntegrationAgent, IntegrationItemKind, IntegrationState};
    use std::path::PathBuf;

    #[test]
    fn an_item_reads_as_its_agents_state_and_path() {
        let item = IntegrationItem {
            kind: IntegrationItemKind::Skill,
            agents: vec![IntegrationAgent::Codex, IntegrationAgent::Opencode],
            path: PathBuf::from("/home/me/.agents/skills/krad/SKILL.md"),
            state: IntegrationState::Missing,
            action: None,
            error: None,
        };
        assert_eq!(
            item_line(&item),
            "Codex, opencode: missing · /home/me/.agents/skills/krad/SKILL.md"
        );
    }
}

use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::{
    div, px, rgb, AnyElement, AppContext as _, Context, Entity, ParentElement, Styled,
    Subscription, Window,
};
use krad_domain::{PromptAsker, PromptForm, PromptItem, PromptReply, PromptText};
use krad_protocol::{Command, PendingPrompt, PromptCommand, PromptId};
use std::collections::BTreeSet;

use super::super::dialog_parts::{sheet_footer, sheet_overlay, sheet_panel, sheet_title};
use super::super::EnvironmentShell;
use super::HostDialog;
use crate::components::{Button, ButtonVariant};
use crate::theme::{palette, LINE_SM, SPACE_2, SPACE_5, SPACE_6, TEXT_SM, TEXT_XS};

const DIALOG_W: f32 = 460.0;
const CANCEL_LABEL: &str = "Cancel";
const ANSWER_LABEL: &str = "Answer";
const CONFIRM_LABEL: &str = "Confirm";
const OTHER_PLACEHOLDER: &str = "Or write your own answer";
const TEXT_PLACEHOLDER: &str = "Type your answer";
const ASKED_BY_AGENT: &str = "Asked by agent";
const ASKED_BY_EXTENSION: &str = "Asked by the extension";
const ASKED_BY_AUTOMATION: &str = "Asked by the automation";
const ASKED_BY_APP: &str = "Asked by Krad ADE";
const BTN_CLOSE: &str = "prompt-close";
const BTN_CANCEL: &str = "prompt-cancel";
const BTN_ANSWER: &str = "prompt-answer";
const BTN_ITEM: &str = "prompt-item";

pub(in crate::environment_shell) struct PromptSheet {
    pending: PendingPrompt,
    field: Entity<InputState>,
    picked: BTreeSet<String>,
    _events: Subscription,
}

impl PromptSheet {
    pub(in crate::environment_shell) const fn prompt(&self) -> PromptId {
        self.pending.prompt
    }
}

fn asked_by(asker: &PromptAsker) -> String {
    match asker {
        PromptAsker::Agent {
            environment,
            terminal,
        } => format!(
            "{ASKED_BY_AGENT} #{} ({})",
            terminal.as_u64(),
            environment.as_str()
        ),
        PromptAsker::Extension { extension } => format!("{ASKED_BY_EXTENSION} {extension}"),
        PromptAsker::Automation {
            kraddie,
            automation,
        } => format!("{ASKED_BY_AUTOMATION} {kraddie}/{automation}"),
        PromptAsker::Host { .. }
        | PromptAsker::Git
        | PromptAsker::Runner { .. }
        | PromptAsker::Runtime
        | PromptAsker::Unknown => ASKED_BY_APP.to_owned(),
    }
}

fn item_label(item: &PromptItem) -> String {
    item.title.clone().unwrap_or_else(|| item.id.clone())
}

fn close_sheet(this: &mut EnvironmentShell, _: &mut Window, cx: &mut Context<EnvironmentShell>) {
    this.hosts.dialog = HostDialog::Closed;
    cx.notify();
}

impl EnvironmentShell {
    pub(in crate::environment_shell) fn show_waiting_ask(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !matches!(self.hosts.dialog, HostDialog::Closed) {
            return;
        }
        let Some(pending) = self
            .runtime
            .view
            .update(cx, |model, _| model.hosts.next_asked())
        else {
            return;
        };
        let (placeholder, masked) = match &pending.spec.form {
            PromptForm::Text {
                placeholder,
                secret,
                ..
            } => (
                placeholder
                    .clone()
                    .unwrap_or_else(|| TEXT_PLACEHOLDER.to_owned()),
                *secret,
            ),
            PromptForm::Choice { .. } | PromptForm::Multi { .. } => {
                (OTHER_PLACEHOLDER.to_owned(), false)
            }
        };
        let field = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder(placeholder)
                .masked(masked)
        });
        let events = cx.subscribe_in(
            &field,
            window,
            move |this: &mut Self, _, event: &InputEvent, _, cx| {
                if matches!(event, InputEvent::PressEnter { .. }) {
                    this.answer_typed(cx);
                }
            },
        );
        self.hosts.dialog = HostDialog::Prompt(PromptSheet {
            pending,
            field,
            picked: BTreeSet::new(),
            _events: events,
        });
    }

    pub(in crate::environment_shell) fn ask_ended(&mut self, prompt: PromptId) {
        if matches!(&self.hosts.dialog, HostDialog::Prompt(sheet) if sheet.prompt() == prompt) {
            self.hosts.dialog = HostDialog::Closed;
        }
    }

    fn send_prompt_reply(&mut self, reply: PromptReply, cx: &mut Context<Self>) {
        let HostDialog::Prompt(sheet) = &self.hosts.dialog else {
            return;
        };
        let prompt = sheet.prompt();
        let command = if sheet.pending.spec.form.is_secret() {
            PromptCommand::AnswerSecret { prompt, reply }
        } else {
            PromptCommand::Answer { prompt, reply }
        };
        self.runtime.client.post(Command::Prompt(command));
        self.hosts.dialog = HostDialog::Closed;
        cx.notify();
    }

    fn answer_typed(&mut self, cx: &mut Context<Self>) {
        let HostDialog::Prompt(sheet) = &self.hosts.dialog else {
            return;
        };
        let typed = sheet.field.read(cx).value().to_string();
        let reply = match &sheet.pending.spec.form {
            PromptForm::Text { .. } => PromptReply::Text {
                text: PromptText::new(typed),
            },
            PromptForm::Choice { .. } => PromptReply::Other { text: typed },
            PromptForm::Multi { .. } => PromptReply::Picked {
                ids: sheet.picked.iter().cloned().collect(),
            },
        };
        self.send_prompt_reply(reply, cx);
    }

    fn pick_item(&mut self, id: String, cx: &mut Context<Self>) {
        let HostDialog::Prompt(sheet) = &mut self.hosts.dialog else {
            return;
        };
        if matches!(sheet.pending.spec.form, PromptForm::Multi { .. }) {
            if !sheet.picked.remove(&id) {
                sheet.picked.insert(id);
            }
            cx.notify();
            return;
        }
        self.send_prompt_reply(PromptReply::Chosen { id }, cx);
    }

    fn cancel_prompt(&mut self, cx: &mut Context<Self>) {
        let HostDialog::Prompt(sheet) = &self.hosts.dialog else {
            return;
        };
        let prompt = sheet.prompt();
        self.runtime
            .client
            .post(Command::Prompt(PromptCommand::Cancel { prompt }));
        self.hosts.dialog = HostDialog::Closed;
        cx.notify();
    }

    pub(in crate::environment_shell) fn prompt_sheet(
        sheet: &PromptSheet,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let pal = palette(cx);
        let spec = &sheet.pending.spec;
        let (items, typed) = match &spec.form {
            PromptForm::Text { .. } => (&[][..], true),
            PromptForm::Choice { items, allow_other } => (items.as_slice(), *allow_other),
            PromptForm::Multi { items } => (items.as_slice(), false),
        };
        let multi = matches!(spec.form, PromptForm::Multi { .. });
        let choices = items.iter().enumerate().map(|(index, item)| {
            let id = item.id.clone();
            let chosen = sheet.picked.contains(&item.id);
            Button::new((BTN_ITEM, index))
                .label(item_label(item))
                .variant(if chosen {
                    ButtonVariant::Primary
                } else {
                    ButtonVariant::Secondary
                })
                .on_click(cx.listener(move |this: &mut Self, _, _, cx| {
                    this.pick_item(id.clone(), cx);
                }))
        });
        let body = div()
            .flex()
            .flex_col()
            .gap(px(SPACE_2))
            .px(px(SPACE_6))
            .pb(px(SPACE_5))
            .when_some(spec.detail.clone(), |body, detail| {
                body.child(
                    div()
                        .text_size(px(TEXT_SM))
                        .line_height(px(LINE_SM))
                        .text_color(rgb(pal.text_default))
                        .child(detail),
                )
            })
            .child(
                div()
                    .text_size(px(TEXT_XS))
                    .text_color(rgb(pal.text_muted))
                    .child(asked_by(&spec.asker)),
            )
            .children(choices)
            .when(typed, |body| body.child(Input::new(&sheet.field)));
        let answers = typed || multi;
        let sheet_element = sheet_panel(DIALOG_W, pal)
            .child(sheet_title(
                spec.title.clone(),
                None,
                BTN_CLOSE,
                close_sheet,
                cx,
            ))
            .child(body)
            .child(
                sheet_footer(pal)
                    .justify_end()
                    .child(
                        Button::new(BTN_CANCEL)
                            .label(CANCEL_LABEL)
                            .variant(ButtonVariant::Secondary)
                            .on_click(cx.listener(|this: &mut Self, _, _, cx| {
                                this.cancel_prompt(cx);
                            })),
                    )
                    .when(answers, |footer| {
                        footer.child(
                            Button::new(BTN_ANSWER)
                                .label(if multi { CONFIRM_LABEL } else { ANSWER_LABEL })
                                .variant(ButtonVariant::Primary)
                                .on_click(cx.listener(|this: &mut Self, _, _, cx| {
                                    this.answer_typed(cx);
                                })),
                        )
                    }),
            );
        sheet_overlay(sheet_element, close_sheet, cx)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use krad_domain::{EnvironmentName, TerminalId};

    #[test]
    fn a_prompt_says_who_asks() {
        let agent = PromptAsker::Agent {
            environment: EnvironmentName::new("main".to_owned()),
            terminal: TerminalId(4),
        };
        assert_eq!(asked_by(&agent), "Asked by agent #4 (main)");
        assert_eq!(asked_by(&PromptAsker::Git), ASKED_BY_APP);
        assert_eq!(
            item_label(&PromptItem {
                id: "yes".to_owned(),
                title: None,
                detail: None
            }),
            "yes"
        );
    }
}

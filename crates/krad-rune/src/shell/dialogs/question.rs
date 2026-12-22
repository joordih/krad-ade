use super::super::{
    content::{caption, menu_surface},
    workspace::action,
    Load, Model,
};
use crate::{
    ui::theme::color,
    ui::{BACKDROP, INK, MUTED, SELECTED},
    State,
};
use krad_domain::{
    EnvironmentName, PromptAsker, PromptForm, PromptItem, PromptReply, PromptText, TerminalId,
};
use krad_protocol::{PendingPrompt, PromptId};
use rune::{col, row, spacer, text_input, Color, El, Key, ScrollSpec, TextEdit, TextStyle, Tx};
use std::collections::BTreeSet;

const CANCEL: &str = "question-cancel";
const SUBMIT: &str = "question-submit";
const INPUT: &str = "question-input";
const WIDTH: f32 = 450.;
const MARGIN: f32 = 18.;
const OPTIONS_HEIGHT: f32 = 320.;
const ANSWER: &str = "Answer";
const OTHER: &str = "Or write your own answer";
const TYPE_HERE: &str = "Type your answer";
const CHOSEN_MARK: &str = "\u{2713}";

#[derive(Default)]
pub(in crate::shell) struct Form {
    active: Option<PromptId>,
    text: TextEdit,
    picked: BTreeSet<String>,
    sending: bool,
    origin: Option<String>,
}

fn option_key(index: usize) -> String {
    format!("question-option-{index}")
}

const fn takes_text(form: &PromptForm) -> bool {
    matches!(
        form,
        PromptForm::Text { .. }
            | PromptForm::Choice {
                allow_other: true,
                ..
            }
    )
}

fn offered(form: &PromptForm) -> &[PromptItem] {
    match form {
        PromptForm::Text { .. } => &[],
        PromptForm::Choice { items, .. } | PromptForm::Multi { items } => items,
    }
}

impl Model {
    pub(in crate::shell) fn sync_question(&mut self, tx: &mut Tx) -> bool {
        let question = self.bridge.question();
        let form = &mut self.question;
        if form.active == question.map(|q| q.prompt) {
            return false;
        }
        let origin = if form.active.is_none() {
            tx.focused().map(str::to_owned)
        } else {
            form.origin.take()
        };
        *form = Form {
            active: question.map(|q| q.prompt),
            ..Form::default()
        };
        let Some(question) = question else {
            if let Some(key) = origin {
                tx.focus(key, false);
            }
            return true;
        };
        form.origin = origin;
        if let PromptForm::Text {
            value: Some(value), ..
        } = &question.spec.form
        {
            form.text = TextEdit::new(value);
        }
        if offered(&question.spec.form).is_empty() {
            tx.focus(INPUT, false);
        } else {
            tx.focus(CANCEL, false);
        }
        true
    }

    fn answer_question(&mut self, id: PromptId, reply: Option<PromptReply>) {
        if self.question.active == Some(id) && !self.question.sending {
            self.question.sending = self.bridge.answer_question(id, reply);
        }
    }

    fn submit_question(&mut self, id: PromptId) {
        let Some(question) = self.bridge.question().filter(|q| q.prompt == id) else {
            return;
        };
        let typed = self.question.text.text.trim().to_owned();
        let reply = match &question.spec.form {
            PromptForm::Multi { .. } => PromptReply::Picked {
                ids: self.question.picked.iter().cloned().collect(),
            },
            _ if typed.is_empty() => return,
            PromptForm::Text { .. } => PromptReply::Text {
                text: PromptText::new(typed),
            },
            PromptForm::Choice { .. } => PromptReply::Other { text: typed },
        };
        self.answer_question(id, Some(reply));
    }

    fn pick(&mut self, id: PromptId, option: &str) {
        let several = self
            .bridge
            .question()
            .is_some_and(|q| matches!(q.spec.form, PromptForm::Multi { .. }));
        if !several {
            let id_chosen = option.to_owned();
            return self.answer_question(id, Some(PromptReply::Chosen { id: id_chosen }));
        }
        let picked = &mut self.question.picked;
        if !picked.remove(option) {
            picked.insert(option.to_owned());
        }
    }

    pub(in crate::shell) fn question_key(&mut self, key: &Key) -> Option<bool> {
        let id = self.question.active?;
        if *key == Key::Escape {
            self.answer_question(id, None);
            return Some(true);
        }
        Some(false)
    }

    fn chat_title(&self, environment: &EnvironmentName, terminal: TerminalId) -> Option<&str> {
        let Load::Ready(profile) = &self.profile else {
            return None;
        };
        profile
            .environments
            .iter()
            .filter(|env| env.id == environment.as_str())
            .flat_map(|env| &env.groups)
            .flat_map(|group| &group.sessions)
            .flat_map(|session| &session.panes)
            .find(|pane| pane.id == terminal)
            .map(|pane| pane.title.as_str())
    }

    fn asker(&self, asker: &PromptAsker) -> String {
        match asker {
            PromptAsker::Agent {
                environment,
                terminal,
            } => self.chat_title(environment, *terminal).map_or_else(
                || format!("Asked by agent {}", terminal.as_u64()),
                |title| format!("Asked by {title}"),
            ),
            PromptAsker::Extension { extension } => {
                format!("Asked by the {extension} extension")
            }
            PromptAsker::Automation {
                kraddie,
                automation,
            } => format!("Asked by {kraddie}, in {automation}"),
            _ => "Asked by Krad".into(),
        }
    }
}

fn option(form: &Form, id: PromptId, index: usize, offered: &PromptItem) -> El {
    let picked = form.picked.contains(&offered.id);
    let title = offered.title.as_ref().unwrap_or(&offered.id);
    let mut words = col().grow(1.).min_w(0.).child(caption(title, INK).wrap());
    if let Some(detail) = &offered.detail {
        words = words.child(caption(detail, MUTED).wrap());
    }
    let chosen = offered.id.clone();
    let mut entry = row()
        .items_center()
        .gap(8.)
        .px(10.)
        .py(6.)
        .radius(6.)
        .fill(color(if picked { SELECTED } else { BACKDROP }))
        .hover_fill(color(SELECTED))
        .focusable(true)
        .key(option_key(index))
        .label(title.clone())
        .child(words)
        .on_press(move |s: &mut State| s.home.pick(id, &chosen));
    if picked {
        entry = entry.child(caption(CHOSEN_MARK, INK));
    }
    entry
}

fn input(form: &Form, id: PromptId, placeholder: &str) -> El {
    text_input(&form.text, TextStyle::new(14., 400.))
        .key(INPUT)
        .label("Your answer")
        .placeholder(placeholder, color(MUTED))
        .single_line()
        .h(36.)
        .px(10.)
        .radius(6.)
        .fill(color(BACKDROP))
        .color(color(INK))
        .on_edit(|s: &mut State| &mut s.home.question.text)
        .on_input_key(move |s: &mut State, event, _| {
            if event.key != Key::Enter {
                return false;
            }
            s.home.submit_question(id);
            true
        })
}

fn buttons(id: PromptId, submits: bool) -> El {
    let mut line = row().gap(6.).child(spacer()).child(
        action("Cancel")
            .key(CANCEL)
            .press_on_return()
            .on_press(move |s: &mut State| s.home.answer_question(id, None)),
    );
    if submits {
        line = line.child(
            action(ANSWER)
                .key(SUBMIT)
                .fill(color(SELECTED))
                .on_press(move |s: &mut State| s.home.submit_question(id)),
        );
    }
    line
}

fn answers(form: &Form, question: &PendingPrompt) -> El {
    let id = question.prompt;
    let spec = &question.spec.form;
    let items = offered(spec);
    let mut body = col().gap(12.);
    if !items.is_empty() {
        body = body.child(
            col()
                .key("question-options")
                .gap(4.)
                .max_h(OPTIONS_HEIGHT)
                .scroll(ScrollSpec::default())
                .children(
                    items
                        .iter()
                        .enumerate()
                        .map(|(index, offered)| option(form, id, index, offered)),
                ),
        );
    }
    if takes_text(spec) {
        let placeholder = match spec {
            PromptForm::Text { placeholder, .. } => placeholder.as_deref().unwrap_or(TYPE_HERE),
            _ => OTHER,
        };
        body = body.child(input(form, id, placeholder));
    }
    let submits = takes_text(spec) || matches!(spec, PromptForm::Multi { .. });
    body.child(buttons(id, submits))
}

pub(in crate::shell) fn view(m: &Model, (width, height): (f32, f32)) -> Option<El> {
    let question = m.bridge.question()?;
    let id = question.prompt;
    let spec = &question.spec;
    let mut panel = menu_surface()
        .key(format!("question-{}", id.0))
        .role("dialog")
        .label(spec.title.clone())
        .modal(false, move |s: &mut State| s.home.answer_question(id, None))
        .w(WIDTH.min((width - 2. * MARGIN).max(0.)))
        .max_h((height - 2. * MARGIN).max(0.))
        .scroll(ScrollSpec::default())
        .padding(MARGIN)
        .gap(12.)
        .child(
            col()
                .gap(2.)
                .child(caption(&spec.title, INK).wrap().selectable(true))
                .child(caption(&m.asker(&spec.asker), MUTED).wrap()),
        );
    if let Some(detail) = &spec.detail {
        panel = panel.child(caption(detail, MUTED).wrap().selectable(true));
    }
    panel = if m.question.sending {
        panel.child(caption("Waiting for the runtime…", MUTED))
    } else {
        panel.child(answers(&m.question, question))
    };
    Some(
        col()
            .key("question-overlay")
            .absolute(0., 0.)
            .size(width, height)
            .fill(Color::BLACK.alpha(0.46))
            .center()
            .items_center()
            .child(panel),
    )
}

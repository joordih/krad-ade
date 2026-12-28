use super::{
    col, ink, label, permission_commands, row, AskAnswer, AskKind, ChatAsk, ChatCommand, El,
    ScrollSpec, State, DARK, DECLINED_MESSAGE, DIM, FG, LIGHT, SOFT,
};
use krad_domain::{PermissionMode, PickedAnswer, Question};
use krad_protocol::{AgentRef, ChatAskId};
use rune::{text_input, TextEdit, TextStyle};
use std::collections::{HashMap, HashSet};

const SKIP: &str = "Skip";

type Target = (AgentRef, ChatAskId);

#[derive(Default)]
pub(crate) struct Response {
    target: Option<Target>,
    fields: HashMap<usize, Field>,
    reviewing: bool,
}

#[derive(Default)]
struct Field {
    choices: Vec<String>,
    own: Option<TextEdit>,
}

fn target(request: &ChatAsk) -> Target {
    (request.chat.clone(), request.ask)
}

fn command(request: &ChatAsk, answer: AskAnswer) -> ChatCommand {
    ChatCommand::AnswerAsk {
        chat: request.chat.clone(),
        ask: request.ask,
        answer,
    }
}

fn complete(questions: &[Question], answers: &[PickedAnswer]) -> bool {
    let mut seen = HashSet::new();
    !questions.is_empty()
        && questions.len() == answers.len()
        && questions.iter().zip(answers).all(|(q, a)| {
            let mut labels = HashSet::new();
            !q.text.trim().is_empty()
                && seen.insert(&q.text)
                && q.text == a.question
                && !a.labels.is_empty()
                && (q.multi_select || a.labels.len() == 1)
                && a.labels
                    .iter()
                    .all(|l| !l.trim().is_empty() && labels.insert(l))
                && a.labels
                    .iter()
                    .filter(|l| !q.options.iter().any(|o| o.label == **l))
                    .count()
                    <= 1
        })
}

pub(crate) fn valid_answer(request: &ChatAsk, candidate: &ChatCommand) -> bool {
    let ChatCommand::AnswerAsk { chat, ask, answer } = candidate else {
        return false;
    };
    if chat != &request.chat || *ask != request.ask {
        return false;
    }
    match (&request.kind, answer) {
        (
            AskKind::Plan { plan },
            AskAnswer::ApprovePlan {
                mode: PermissionMode::Manual,
            },
        ) => !plan.trim().is_empty(),
        (AskKind::Plan { .. } | AskKind::Questions(_), AskAnswer::Deny { message }) => {
            !message.trim().is_empty()
        }
        (AskKind::Questions(q), AskAnswer::Answers(a)) => complete(q, a),
        (AskKind::AcpPermission { .. }, _) => super::options::agent_options(request)
            .iter()
            .any(|option| option.command == *candidate),
        _ => permission_commands(request)
            .iter()
            .any(|(_, allowed)| allowed == candidate),
    }
}

fn button(request: &ChatAsk, name: &'static str, primary: bool) -> El {
    row()
        .key(format!("chat-ask-{}-{name}", request.ask.0))
        .focusable(true)
        .label(name)
        .role("button")
        .px(12.)
        .h(32.)
        .radius(6.)
        .center()
        .fill(if primary {
            ink(LIGHT)
        } else {
            crate::ui::theme::wash().alpha(0.04)
        })
        .hover_fill(if primary {
            ink(FG)
        } else {
            crate::ui::theme::wash().alpha(0.09)
        })
        .child(if primary {
            label(name, 14., DARK).font(TextStyle::new(14., 500.).lh(20.))
        } else {
            label(name, 14., SOFT)
        })
}

fn send(request: &ChatAsk, name: &'static str, answer: AskAnswer) -> El {
    let cmd = command(request, answer);
    button(request, name, true).on_press(move |s: &mut State| {
        s.home.answer(cmd.clone());
    })
}

fn skip(request: &ChatAsk) -> El {
    let cmd = command(
        request,
        AskAnswer::Deny {
            message: DECLINED_MESSAGE.to_owned(),
        },
    );
    button(request, SKIP, false).on_press(move |s: &mut State| {
        s.home.answer(cmd.clone());
    })
}

fn review(request: &ChatAsk, name: &'static str, active: bool) -> El {
    let id = target(request);
    button(request, name, active).on_press(move |s: &mut State| {
        s.home.asked_chat(&id.0).response.bind(&id).reviewing = active;
    })
}

impl Response {
    fn bind(&mut self, id: &Target) -> &mut Self {
        if self.target.as_ref() != Some(id) {
            *self = Self {
                target: Some(id.clone()),
                ..Self::default()
            };
        }
        self
    }

    fn current(&self, request: &ChatAsk) -> bool {
        self.target
            .as_ref()
            .is_some_and(|(chat, ask)| chat == &request.chat && *ask == request.ask)
    }

    fn field(&self, request: &ChatAsk, index: usize) -> Option<&Field> {
        self.fields.get(&index).filter(|_| self.current(request))
    }

    fn input(&self, request: &ChatAsk, index: usize, hint: &'static str) -> El {
        let id = target(request);
        let empty = TextEdit::new("");
        let text = self
            .field(request, index)
            .and_then(|f| f.own.as_ref())
            .unwrap_or(&empty);
        text_input(text, TextStyle::new(14., 400.).lh(20.))
            .key(format!("chat-response-{}-{index}", request.ask.0))
            .label(hint)
            .on_edit(move |s: &mut State| {
                let field = s
                    .home
                    .asked_chat(&id.0)
                    .response
                    .bind(&id)
                    .fields
                    .entry(index)
                    .or_default();
                field.own.get_or_insert_with(|| TextEdit::new(""))
            })
            .placeholder(hint, ink(DIM))
            .color(ink(FG))
            .h(38.)
            .px(10.)
            .pt(8.)
            .radius(6.)
            .border(1., crate::ui::theme::wash().alpha(0.14))
    }

    pub(super) fn plan(&self, request: &ChatAsk, plan: &str) -> El {
        let mut card = col().gap(10.).child(
            col()
                .max_h(200.)
                .scroll(ScrollSpec::default())
                .fill(ink(DARK))
                .border(1., crate::ui::theme::wash().alpha(0.08))
                .padding(10.)
                .radius(6.)
                .child(label(plan, 14., FG).wrap().selectable(true)),
        );
        let feedback = self
            .field(request, 0)
            .and_then(|f| f.own.as_ref())
            .map_or("", |t| t.text.trim());
        let mut actions = row().gap(8.);
        if self.current(request) && self.reviewing && !plan.trim().is_empty() {
            card = card.child(
                label(
                    "Start implementing this plan with manual permissions?",
                    14.,
                    SOFT,
                )
                .wrap(),
            );
            actions = actions.child(review(request, "Back", false)).child(send(
                request,
                "Approve manually",
                AskAnswer::ApprovePlan {
                    mode: PermissionMode::Manual,
                },
            ));
        } else {
            card = card.child(self.input(request, 0, "Suggest changes to the plan…"));
            if feedback.is_empty() && !plan.trim().is_empty() {
                actions = actions.child(review(request, "Approve plan…", true));
            }
            let message = if feedback.is_empty() {
                "The user declined this plan."
            } else {
                feedback
            };
            actions = actions.child(send(
                request,
                if feedback.is_empty() {
                    "Decline plan"
                } else {
                    "Request changes"
                },
                AskAnswer::Deny {
                    message: message.into(),
                },
            ));
        }
        card.child(actions)
    }
}

mod questions;
#[cfg(test)]
mod tests;

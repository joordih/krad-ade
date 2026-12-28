use super::{Effect, Host, Message, Post, SlotKey};
use crate::ui::plain_text::{plain_text, plain_title};
use futures::channel::oneshot;
use krad_domain::{
    PromptAsker, PromptForm, PromptItem, PromptReply, PromptSpec, WhenNobody, MAX_PROMPT_TIMEOUT,
};
use krad_extensions::api::limits::MAX_PENDING_PROMPTS;
use krad_extensions::api::protocol::{
    Answer, Confirm, ConfirmParams, InputBox, InputBoxParams, Pick, PickItem, PickMode, PickParams,
};
use krad_extensions::api::view::InputKind;
use krad_extensions::program::CallId;

const CONFIRMED: &str = "confirm";
const TOO_MANY: &str = "the extension is already waiting for too many answers";
const NO_SECRETS: &str =
    "a secret is asked for in the extension's settings or in a view, not in a question";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct QuestionId(u64);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Confirm,
    Pick,
    Input,
}

#[derive(Debug)]
struct Waiting {
    id: QuestionId,
    key: SlotKey,
    call: CallId,
    kind: Kind,
    leave: Option<oneshot::Sender<()>>,
}

#[derive(Debug, Default)]
pub(super) struct Questions {
    waiting: Vec<Waiting>,
    last: QuestionId,
}

impl Questions {
    pub(super) fn forget(&mut self, key: &SlotKey) {
        self.waiting.retain(|waiting| waiting.key != *key);
    }
}

pub(crate) struct Listener {
    pub(super) reply: Replying,
    pub(super) left: oneshot::Receiver<()>,
}

impl Listener {
    pub(crate) fn split(self) -> (Replying, oneshot::Receiver<()>) {
        (self.reply, self.left)
    }
}

pub(crate) struct Replying {
    id: QuestionId,
    post: Post,
}

impl Replying {
    pub(crate) fn tell(&self, reply: Option<PromptReply>) {
        let message = Message::Answered { id: self.id, reply };
        if !self.post.send(message) {
            tracing::debug!("nobody waits for the extension's answer");
        }
    }
}

pub(super) enum Question {
    Confirm(ConfirmParams),
    Pick(PickParams),
    Input(InputBoxParams),
}

fn offered(items: Vec<PickItem>) -> Vec<PromptItem> {
    let items = items.into_iter().map(|item| PromptItem {
        id: item.value,
        title: Some(plain_title(&item.label)),
        detail: item.detail.as_deref().map(plain_text),
    });
    items.collect()
}

impl Question {
    const fn kind(&self) -> Kind {
        match self {
            Self::Confirm(_) => Kind::Confirm,
            Self::Pick(_) => Kind::Pick,
            Self::Input(_) => Kind::Input,
        }
    }

    fn parts(self) -> Result<(String, Option<String>, PromptForm), &'static str> {
        Ok(match self {
            Self::Confirm(params) => {
                let form = PromptForm::Choice {
                    items: vec![PromptItem::new(CONFIRMED, &plain_title(&params.confirm))],
                    allow_other: false,
                };
                (params.title, params.detail, form)
            }
            Self::Pick(params) => {
                let items = offered(params.items);
                let form = match params.mode {
                    PickMode::One => PromptForm::Choice {
                        items,
                        allow_other: false,
                    },
                    PickMode::Many => PromptForm::Multi { items },
                };
                (params.title, params.placeholder, form)
            }
            Self::Input(params) if params.kind == InputKind::Secret => return Err(NO_SECRETS),
            Self::Input(params) => {
                let form = PromptForm::Text {
                    placeholder: params.placeholder.as_deref().map(plain_title),
                    value: (!params.value.is_empty()).then_some(params.value),
                    secret: false,
                };
                (params.title, None, form)
            }
        })
    }

    fn spec(self, extension: &str) -> Result<PromptSpec, String> {
        let (title, detail, form) = self.parts()?;
        let spec = PromptSpec {
            title: plain_title(&title),
            detail: detail.as_deref().map(plain_text),
            form,
            timeout_secs: MAX_PROMPT_TIMEOUT.as_secs(),
            when_nobody: WhenNobody::Wait,
            asker: PromptAsker::Extension {
                extension: plain_title(extension),
            },
        };
        spec.check().map_err(|refusal| refusal.to_string())?;
        Ok(spec)
    }
}

impl Host {
    pub(super) fn ask(&mut self, key: &SlotKey, call: CallId, question: Question) {
        let waiting = self.questions.waiting.iter();
        if waiting.filter(|waiting| waiting.key == *key).count() >= MAX_PENDING_PROMPTS {
            return self.refuse(key, call, TOO_MANY);
        }
        let kind = question.kind();
        let spec = match question.spec(&self.title_of(&key.extension)) {
            Ok(spec) => spec,
            Err(reason) => return self.refuse(key, call, &reason),
        };
        let id = QuestionId(self.questions.last.0 + 1);
        self.questions.last = id;
        self.questions.waiting.push(Waiting {
            id,
            key: key.clone(),
            call,
            kind,
            leave: None,
        });
        self.effects.push(Effect::Ask {
            question: id,
            spec: Box::new(spec),
        });
    }

    pub(crate) fn listener(&mut self, id: QuestionId) -> Option<Listener> {
        let mut waiting = self.questions.waiting.iter_mut();
        let waiting = waiting.find(|waiting| waiting.id == id)?;
        let (leave, left) = oneshot::channel();
        waiting.leave = Some(leave);
        let reply = Replying {
            id,
            post: self.post.clone(),
        };
        Some(Listener { reply, left })
    }

    pub(super) fn answered(&mut self, id: QuestionId, reply: Option<PromptReply>) {
        let mut waiting = self.questions.waiting.iter();
        let Some(index) = waiting.position(|waiting| waiting.id == id) else {
            return;
        };
        let Waiting {
            key, call, kind, ..
        } = self.questions.waiting.remove(index);
        match kind {
            Kind::Confirm => {
                let answer = match reply {
                    Some(PromptReply::Chosen { .. }) => Answer::Confirmed,
                    _ => Answer::Cancelled,
                };
                self.answer::<Confirm>(&key, call, &answer);
            }
            Kind::Pick => {
                let picked = match reply {
                    Some(PromptReply::Chosen { id }) => Some(vec![id]),
                    Some(PromptReply::Picked { ids }) => Some(ids),
                    _ => None,
                };
                self.answer::<Pick>(&key, call, &picked);
            }
            Kind::Input => {
                let typed = match reply {
                    Some(PromptReply::Text { text }) => Some(text.into_text()),
                    _ => None,
                };
                self.answer::<InputBox>(&key, call, &typed);
            }
        }
    }
}

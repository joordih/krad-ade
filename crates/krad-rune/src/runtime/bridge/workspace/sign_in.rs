use super::super::{Bridge, Request, Update};
use krad_client::{InProcess, RuntimeClient};
use krad_protocol::{Command, EventKind, Feed, HostCommand, HostPrompt, PromptAnswer, PromptId};
use rune::SecretString;

pub(in crate::runtime::bridge) enum Change {
    Reset(Vec<HostPrompt>),
    Asked(HostPrompt),
    Settled(PromptId),
}

pub(in crate::runtime::bridge) fn observe(feed: &Feed, emit: &impl Fn(Update)) {
    let change = match feed {
        Feed::Snapshot(snapshot) => Change::Reset(
            snapshot
                .hosts
                .prompts
                .iter()
                .filter(|p| p.asker.is_the_app())
                .cloned()
                .collect(),
        ),
        Feed::Event(event) => match &event.kind {
            EventKind::HostPrompted(prompt) if prompt.asker.is_the_app() => {
                Change::Asked(prompt.clone())
            }
            EventKind::HostPromptSettled { prompt } => Change::Settled(*prompt),
            _ => return,
        },
    };
    emit(Update::SignIn(change));
}

impl Bridge {
    pub(in crate::runtime::bridge) fn changed_prompt(&mut self, change: Change) {
        match change {
            Change::Reset(prompts) => self.prompts = prompts,
            Change::Asked(prompt) => {
                if !self.prompts.iter().any(|p| p.prompt == prompt.prompt) {
                    self.prompts.push(prompt);
                }
            }
            Change::Settled(id) => self.prompts.retain(|p| p.prompt != id),
        }
    }

    pub(crate) fn prompt(&self) -> Option<&HostPrompt> {
        self.prompts
            .first()
            .filter(|_| self.connected() && !self.read_only())
    }

    pub(crate) fn reply_to_prompt(&self, id: PromptId, answer: Option<SecretString>) -> bool {
        if self.prompt().is_none_or(|p| p.prompt != id) {
            return false;
        }
        self.link
            .as_ref()
            .is_some_and(|link| link.send.send(Request::SignIn(id, answer)).is_ok())
    }
}

pub(in crate::runtime::bridge) fn submit(
    client: &InProcess,
    prompt: PromptId,
    answer: Option<SecretString>,
) {
    let answer = answer.map(|value| value.expose_secret(|s| PromptAnswer::new(s.to_owned())));
    client.post(Command::Host(HostCommand::AnswerPrompt { prompt, answer }));
}

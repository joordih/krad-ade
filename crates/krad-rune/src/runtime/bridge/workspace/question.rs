use super::super::{Bridge, Request, Update};
use krad_client::{InProcess, RuntimeClient};
use krad_domain::PromptReply;
use krad_protocol::{Command, EventKind, Feed, PendingPrompt, PromptCommand, PromptId};

pub(in crate::runtime::bridge) enum Change {
    Reset(Vec<PendingPrompt>),
    Asked(Box<PendingPrompt>),
    Ended(PromptId),
}

pub(in crate::runtime::bridge) fn observe(feed: &Feed, emit: &impl Fn(Update)) {
    let change = match feed {
        Feed::Snapshot(snapshot) => Change::Reset(
            snapshot
                .hosts
                .asked
                .iter()
                .filter(|asked| !asked.spec.form.is_secret())
                .cloned()
                .collect(),
        ),
        Feed::Event(event) => match &event.kind {
            EventKind::PromptRaised(asked) if !asked.spec.form.is_secret() => {
                Change::Asked(asked.clone())
            }
            EventKind::PromptEnded(ended) => Change::Ended(ended.prompt),
            _ => return,
        },
    };
    emit(Update::Question(change));
}

impl Bridge {
    pub(in crate::runtime::bridge) fn changed_question(&mut self, change: Change) {
        match change {
            Change::Reset(questions) => self.questions = questions,
            Change::Asked(asked) => {
                if !self.questions.iter().any(|q| q.prompt == asked.prompt) {
                    self.questions.push(*asked);
                }
            }
            Change::Ended(id) => self.questions.retain(|q| q.prompt != id),
        }
    }

    pub(crate) fn question(&self) -> Option<&PendingPrompt> {
        self.questions
            .first()
            .filter(|_| self.connected() && !self.read_only())
    }

    pub(crate) fn answer_question(&self, prompt: PromptId, reply: Option<PromptReply>) -> bool {
        if self.question().is_none_or(|q| q.prompt != prompt) {
            return false;
        }
        let command = match reply {
            Some(reply) => PromptCommand::Answer { prompt, reply },
            None => PromptCommand::Cancel { prompt },
        };
        self.link
            .as_ref()
            .is_some_and(|link| link.send.send(Request::Question(command)).is_ok())
    }
}

#[cfg(debug_assertions)]
impl Bridge {
    pub(crate) fn snapshot_question(&mut self, question: PendingPrompt) {
        self.connected = true;
        self.changed_question(Change::Asked(Box::new(question)));
    }
}

pub(in crate::runtime::bridge) fn submit(client: &InProcess, command: PromptCommand) {
    client.post(Command::Prompt(command));
}

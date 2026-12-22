use futures::channel::oneshot;
use krad_agents::Response;
use krad_domain::{PromptEnding, PromptOutcome, PromptReply, PromptSpec};
use krad_protocol::{
    Answer, ErrorCode, EventKind, PendingPrompt, PromptEnded, PromptId, PromptSettled, Reply,
};
use std::collections::BTreeMap;
use std::time::Instant;

use crate::runtime::{refused, AnswerSink};

const NO_SUCH_PROMPT: &str = "no prompt of that id is waiting";
const ALREADY_ENDED: &str = "the prompt was already answered or has ended";
const NOT_ACCEPTED: &str = "that answer does not fit the prompt";
const SECRET_ELSEWHERE: &str = "a secret prompt is answered with answer_secret, and only it";

#[derive(Debug)]
pub(crate) enum Destination {
    Bus(oneshot::Sender<Response>),
    Request(AnswerSink),
    Runtime,
}

#[derive(Debug)]
struct Held {
    spec: PromptSpec,
    deadline: Instant,
    destination: Destination,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Channel {
    Plain,
    Secret,
}

#[derive(Debug, Default)]
pub(crate) struct Prompted {
    held: BTreeMap<PromptId, Held>,
    last: PromptId,
}

fn deliver(id: PromptId, destination: Destination, outcome: PromptOutcome) {
    match destination {
        Destination::Bus(reply) => {
            if reply.send(Response::Prompted(outcome)).is_err() {
                tracing::trace!(prompt = id.0, "a prompt's asker left before its answer");
            }
        }
        Destination::Request(sink) => sink.deliver(Answer::Prompted {
            settled: PromptSettled {
                prompt: id,
                outcome,
            },
        }),
        Destination::Runtime => {}
    }
}

impl Prompted {
    pub(crate) fn raise(
        &mut self,
        spec: PromptSpec,
        destination: Destination,
        clients: usize,
        now: Instant,
        outbox: &mut Vec<EventKind>,
    ) -> PromptId {
        self.last = self.last.next();
        let prompt = self.last;
        if let Err(refusal) = spec.check() {
            tracing::debug!(prompt = prompt.0, %refusal, "a prompt was refused");
            deliver(prompt, destination, ended(PromptEnding::Failed));
            return prompt;
        }
        if clients == 0 && spec.when_nobody == krad_domain::WhenNobody::Fail {
            deliver(prompt, destination, ended(PromptEnding::NoClient));
            return prompt;
        }
        let deadline = now + spec.timeout();
        outbox.push(EventKind::PromptRaised(Box::new(PendingPrompt {
            prompt,
            spec: spec.clone(),
        })));
        self.held.insert(
            prompt,
            Held {
                spec,
                deadline,
                destination,
            },
        );
        prompt
    }

    pub(crate) fn answer(
        &mut self,
        prompt: PromptId,
        reply: PromptReply,
        channel: Channel,
        outbox: &mut Vec<EventKind>,
    ) -> Reply {
        let Some(held) = self.held.get(&prompt) else {
            return self.refusal(prompt);
        };
        let secret = held.spec.form.is_secret();
        if secret != (channel == Channel::Secret) {
            return refused(ErrorCode::Forbidden, SECRET_ELSEWHERE);
        }
        if !held.spec.accepts(&reply) {
            return refused(ErrorCode::Invalid, NOT_ACCEPTED);
        }
        self.end(prompt, PromptOutcome::Answered { reply }, outbox);
        Reply::Accepted
    }

    pub(crate) fn cancel(&mut self, prompt: PromptId, outbox: &mut Vec<EventKind>) -> Reply {
        if !self.held.contains_key(&prompt) {
            return self.refusal(prompt);
        }
        self.end(prompt, ended(PromptEnding::Cancelled), outbox);
        Reply::Accepted
    }

    pub(crate) fn tick(&mut self, now: Instant, outbox: &mut Vec<EventKind>) {
        let due: Vec<PromptId> = self
            .held
            .iter()
            .filter(|(_, held)| held.deadline <= now)
            .map(|(id, _)| *id)
            .collect();
        for prompt in due {
            self.end(prompt, ended(PromptEnding::Timeout), outbox);
        }
        let left: Vec<PromptId> = self
            .held
            .iter()
            .filter(|(_, held)| match &held.destination {
                Destination::Bus(reply) => reply.is_canceled(),
                Destination::Request(sink) => sink.is_canceled(),
                Destination::Runtime => false,
            })
            .map(|(id, _)| *id)
            .collect();
        for prompt in left {
            self.end(prompt, ended(PromptEnding::Cancelled), outbox);
        }
    }

    pub(crate) fn is_held(&self, prompt: PromptId) -> bool {
        self.held.contains_key(&prompt)
    }

    pub(crate) fn snapshot(&self) -> Vec<PendingPrompt> {
        self.held
            .iter()
            .map(|(prompt, held)| PendingPrompt {
                prompt: *prompt,
                spec: held.spec.clone(),
            })
            .collect()
    }

    fn end(&mut self, prompt: PromptId, outcome: PromptOutcome, outbox: &mut Vec<EventKind>) {
        let Some(held) = self.held.remove(&prompt) else {
            return;
        };
        let ending = match &outcome {
            PromptOutcome::Answered { .. } => PromptEnding::Answered,
            PromptOutcome::Ended { ending } => *ending,
        };
        outbox.push(EventKind::PromptEnded(PromptEnded { prompt, ending }));
        deliver(prompt, held.destination, outcome);
    }

    fn refusal(&self, prompt: PromptId) -> Reply {
        if prompt > PromptId::default() && prompt <= self.last {
            refused(ErrorCode::AlreadyAnswered, ALREADY_ENDED)
        } else {
            refused(ErrorCode::NotFound, NO_SUCH_PROMPT)
        }
    }
}

const fn ended(ending: PromptEnding) -> PromptOutcome {
    PromptOutcome::Ended { ending }
}

#[cfg(test)]
mod tests;

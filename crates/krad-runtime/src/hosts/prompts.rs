use krad_domain::PromptAsker;
use krad_host::mux::{PromptSender, Secret, SignInPrompt};
use krad_protocol::{ErrorCode, EventKind, HostPrompt, PromptAnswer, PromptId, Reply};
use std::collections::BTreeMap;
use std::sync::mpsc::{channel, Receiver};
use std::time::{Duration, Instant};

use crate::runtime::refused;

const UNKNOWN_PROMPT: &str = "no sign-in prompt of that id is waiting";
const SIGN_IN_WAIT: Duration = Duration::from_mins(5);
const RUNNER_SIGN_IN_WAIT: Duration = Duration::from_mins(10);

fn wait_of(asker: &PromptAsker) -> Duration {
    match asker {
        PromptAsker::Runner { .. } => RUNNER_SIGN_IN_WAIT,
        _ => SIGN_IN_WAIT,
    }
}

#[derive(Debug)]
pub(crate) struct Prompts {
    arriving: Receiver<SignInPrompt>,
    waiting: BTreeMap<PromptId, SignInPrompt>,
    deadlines: BTreeMap<PromptId, Instant>,
    declined: Vec<PromptAsker>,
    last: PromptId,
}

impl Prompts {
    pub(crate) fn open() -> (Self, PromptSender) {
        let (sender, arriving) = channel();
        let prompts = Self {
            arriving,
            waiting: BTreeMap::new(),
            deadlines: BTreeMap::new(),
            declined: Vec::new(),
            last: PromptId::default(),
        };
        (prompts, sender)
    }

    pub(crate) fn collect(&mut self, outbox: &mut Vec<EventKind>) {
        while let Ok(prompt) = self.arriving.try_recv() {
            if self.declined.contains(&prompt.asker) {
                prompt.answer(None);
                continue;
            }
            self.last = self.last.next();
            outbox.push(EventKind::HostPrompted(shown(self.last, &prompt)));
            self.deadlines
                .insert(self.last, Instant::now() + wait_of(&prompt.asker));
            self.waiting.insert(self.last, prompt);
        }
    }

    pub(crate) fn asker(&self, prompt: PromptId) -> Option<&PromptAsker> {
        self.waiting.get(&prompt).map(|waiting| &waiting.asker)
    }

    pub(crate) fn answer(
        &mut self,
        prompt: PromptId,
        answer: Option<PromptAnswer>,
        outbox: &mut Vec<EventKind>,
    ) -> Reply {
        let Some(waiting) = self.waiting.remove(&prompt) else {
            return refused(ErrorCode::NotFound, UNKNOWN_PROMPT);
        };
        self.deadlines.remove(&prompt);
        waiting.answer(answer.map(|answer| Secret::new(answer.into_text())));
        outbox.push(EventKind::HostPromptSettled { prompt });
        Reply::Accepted
    }

    pub(crate) fn decline(&mut self, asker: &PromptAsker, outbox: &mut Vec<EventKind>) {
        if !self.declined.contains(asker) {
            self.declined.push(asker.clone());
        }
        let settled: Vec<PromptId> = self
            .waiting
            .iter()
            .filter(|(_, waiting)| waiting.asker == *asker)
            .map(|(id, _)| *id)
            .collect();
        for prompt in settled {
            self.answer(prompt, None, outbox);
        }
    }

    pub(crate) fn expire(&mut self, now: Instant, outbox: &mut Vec<EventKind>) {
        let stale: Vec<PromptId> = self
            .deadlines
            .iter()
            .filter(|(_, deadline)| **deadline <= now)
            .map(|(prompt, _)| *prompt)
            .collect();
        for prompt in stale {
            self.answer(prompt, None, outbox);
        }
    }

    pub(crate) fn admit(&mut self, asker: &PromptAsker) {
        self.declined.retain(|declined| declined != asker);
    }

    pub(crate) fn snapshot(&self) -> Vec<HostPrompt> {
        self.waiting
            .iter()
            .map(|(id, prompt)| shown(*id, prompt))
            .collect()
    }
}

fn shown(prompt: PromptId, waiting: &SignInPrompt) -> HostPrompt {
    HostPrompt {
        prompt,
        asker: waiting.asker.clone(),
        kind: waiting.kind,
        text: waiting.text.clone(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use krad_domain::CloudRunnerId;
    use std::sync::mpsc;

    fn runner() -> PromptAsker {
        PromptAsker::Runner {
            runner: CloudRunnerId(2),
        }
    }

    fn ask(sender: &PromptSender, asker: PromptAsker) -> mpsc::Receiver<Option<Secret>> {
        let (answer, answered) = mpsc::channel();
        drop(sender.send(SignInPrompt::new(
            asker,
            "me@gpu's password: ".to_owned(),
            answer,
        )));
        answered
    }

    #[test]
    fn a_declined_asker_is_answered_at_once_until_it_is_admitted_again(
    ) -> Result<(), Box<dyn std::error::Error>> {
        let (mut prompts, sender) = Prompts::open();
        let mut outbox = Vec::new();
        let first = ask(&sender, runner());
        let git = ask(&sender, PromptAsker::Git);
        prompts.collect(&mut outbox);
        assert_eq!(prompts.snapshot().len(), 2);
        prompts.decline(&runner(), &mut outbox);
        assert_eq!(first.try_recv()?, None);
        assert!(git.try_recv().is_err());
        let left: Vec<PromptAsker> = prompts
            .snapshot()
            .into_iter()
            .map(|prompt| prompt.asker)
            .collect();
        assert_eq!(left, [PromptAsker::Git]);
        let again = ask(&sender, runner());
        prompts.collect(&mut outbox);
        assert_eq!(again.try_recv()?, None);
        prompts.admit(&runner());
        let admitted = ask(&sender, runner());
        prompts.collect(&mut outbox);
        assert!(admitted.try_recv().is_err());
        assert_eq!(prompts.snapshot().len(), 2);
        Ok(())
    }

    #[test]
    fn a_prompt_whose_asker_stopped_waiting_leaves_the_queue() {
        let (mut prompts, sender) = Prompts::open();
        let mut outbox = Vec::new();
        let _git = ask(&sender, PromptAsker::Git);
        let _runner = ask(&sender, runner());
        prompts.collect(&mut outbox);
        let now = Instant::now();
        prompts.expire(now + SIGN_IN_WAIT, &mut outbox);
        let left: Vec<PromptAsker> = prompts
            .snapshot()
            .into_iter()
            .map(|prompt| prompt.asker)
            .collect();
        assert_eq!(left, [runner()]);
        assert!(outbox
            .iter()
            .any(|event| matches!(event, EventKind::HostPromptSettled { .. })));
        prompts.expire(now + RUNNER_SIGN_IN_WAIT, &mut outbox);
        assert_eq!(prompts.snapshot(), Vec::new());
    }
}

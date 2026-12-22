use super::{Bridge, Request};
use crate::features::chat as chat_view;
use krad_domain::{AskAnswer, AttentionTarget};
use krad_protocol::{AttentionCommand, AttentionNotice, ChatAsk, ChatCommand, Command};
use std::time::Duration;

#[derive(Default)]
pub(crate) struct Inbox {
    pub(crate) changed: bool,
    pub(crate) signals: Vec<crate::runtime::attention_feed::Signal>,
    pub(crate) settings: krad_domain::AttentionSettings,
    pub(crate) badge: u32,
    pub(crate) items: Vec<AttentionNotice>,
    pub(crate) asks: Vec<ChatAsk>,
    pub(crate) history: Vec<AttentionNotice>,
}

impl Inbox {
    pub(crate) fn from_watch(
        items: Vec<AttentionNotice>,
        watch: &crate::runtime::attention_feed::Watch,
    ) -> Self {
        Self {
            changed: true,
            signals: watch.signals(),
            settings: watch.settings(),
            badge: watch.badge_count(),
            items,
            asks: watch.asks(),
            history: watch.history(),
        }
    }
}

fn as_answer(command: ChatCommand) -> Option<ChatCommand> {
    match command {
        ChatCommand::AnswerAsk { .. } => Some(command),
        ChatCommand::AnswerQuestion { chat, ask, answers } => Some(ChatCommand::AnswerAsk {
            chat,
            ask,
            answer: AskAnswer::Answers(answers),
        }),
        ChatCommand::ApprovePlan { chat, ask, mode } => Some(ChatCommand::AnswerAsk {
            chat,
            ask,
            answer: AskAnswer::ApprovePlan { mode },
        }),
        _ => None,
    }
}

pub(super) fn seen(client: &krad_client::InProcess, target: AttentionTarget) {
    let handle = client.handle();
    let command = Command::Attention(AttentionCommand::Seen { target });
    let _ = handle
        .send(handle.next_request(), command)
        .wait_timeout(Duration::from_secs(3));
}

impl Bridge {
    pub(super) fn replace_inbox(&mut self, mut inbox: Inbox) {
        for old in self.inbox.signals.iter().filter(|s| s.fresh) {
            if let Some(new) = inbox.signals.iter_mut().find(|s| s.notice == old.notice) {
                new.fresh = true;
            }
        }
        self.answering.retain(|key, id| {
            self.active.as_ref() == Some(key)
                || inbox
                    .asks
                    .iter()
                    .any(|ask| ask.chat == *key && ask.ask == *id)
        });
        self.inbox = inbox;
    }
    pub(crate) fn mark_seen(&self, notice: &AttentionNotice) {
        if !notice.kind.waits_for_an_answer() && self.inbox.items.contains(notice) {
            if let Some(link) = &self.link {
                let _ = link.send.send(Request::Seen(notice.target.clone()));
            }
        }
    }
    pub(crate) fn answer_notice(&mut self, command: ChatCommand) -> bool {
        let Some(command) = as_answer(command) else {
            return false;
        };
        let ChatCommand::AnswerAsk { chat, ask, .. } = &command else {
            return false;
        };
        let Some(request) = self
            .inbox
            .asks
            .iter()
            .find(|request| request.chat == *chat && request.ask == *ask)
        else {
            return false;
        };
        if !chat_view::valid_answer(request, &command) {
            return false;
        }
        self.queue_answer(request.clone(), command)
    }
    pub(super) fn queue_answer(&mut self, ask: ChatAsk, command: ChatCommand) -> bool {
        if self.answering.get(&ask.chat) == Some(&ask.ask)
            || !chat_view::valid_answer(&ask, &command)
        {
            return false;
        }
        let queued = self.link.as_ref().is_some_and(|link| {
            link.send
                .send(Request::Answer(
                    ask.chat.clone(),
                    ask.ask,
                    Box::new(command),
                ))
                .is_ok()
        });
        if queued {
            self.answering.insert(ask.chat, ask.ask);
        }
        queued
    }
}

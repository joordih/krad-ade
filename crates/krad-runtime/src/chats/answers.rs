use krad_chat::{RewindRequest, SlashCommand};
use krad_domain::{AskAnswer, ChatEntry, Effort, ModelId, PermissionMode, Prompt, RewindScope};
use krad_protocol::{AgentRef, ChatAskId, ErrorCode, EventKind, Reply};

use super::chat::{Batch, PendingAnswer, Rewinding};
use super::{ChatEffect, ChatWork, Chats, UNKNOWN_CHAT};
use crate::runtime::refused;

const ALREADY_ANSWERED: &str = "this ask was already answered";
const UNKNOWN_ASK: &str = "no ask with this id";
const NO_REWIND_POINT: &str = "this message cannot be rewound";
const NOT_RUNNING: &str = "the chat is not running";
const BUSY: &str = "the chat is still answering";
const NOT_NOW: &str = "the chat cannot take a message in the middle of this turn";
const NOT_QUEUED: &str = "no queued message at this place";

fn queue_effort(commands: &mut Vec<SlashCommand>, effort: Option<Effort>) {
    commands.retain(|command| !matches!(command, SlashCommand::Effort(_)));
    commands.extend(effort.map(SlashCommand::Effort));
}

impl Chats {
    pub(super) fn queue_prompt(&mut self, id: &AgentRef, prompt: Prompt) -> Reply {
        let Some(chat) = self.open.get_mut(id) else {
            return refused(ErrorCode::NotFound, UNKNOWN_CHAT);
        };
        chat.outbox.push_back(prompt);
        chat.allow_import_retry();
        Reply::Accepted
    }

    pub(super) fn unqueue(&mut self, id: &AgentRef, index: usize) -> Reply {
        let Some(chat) = self.open.get_mut(id) else {
            return refused(ErrorCode::NotFound, UNKNOWN_CHAT);
        };
        match chat.outbox.remove(index) {
            Some(_) => Reply::Accepted,
            None => refused(ErrorCode::NotFound, NOT_QUEUED),
        }
    }

    pub(super) fn send_now(
        &mut self,
        id: &AgentRef,
        index: usize,
        outbox: &mut Vec<EventKind>,
    ) -> Reply {
        let Some(chat) = self.open.get_mut(id) else {
            return refused(ErrorCode::NotFound, UNKNOWN_CHAT);
        };
        if !chat.sends_now() {
            return refused(ErrorCode::Unsupported, NOT_NOW);
        }
        let Some(prompt) = chat.outbox.remove(index) else {
            return refused(ErrorCode::NotFound, NOT_QUEUED);
        };
        chat.fold_sent(&prompt, outbox);
        let batch = Batch {
            commands: Vec::new(),
            message: Some(prompt),
        };
        super::hand_over(chat, batch);
        Reply::Accepted
    }

    pub(super) fn interrupt(
        &mut self,
        id: &AgentRef,
        outbox: &mut Vec<EventKind>,
    ) -> (Reply, bool) {
        let Some(chat) = self.open.get_mut(id) else {
            return (refused(ErrorCode::NotFound, UNKNOWN_CHAT), false);
        };
        if chat.drop_waiting_rewind() {
            chat.tell_state(outbox);
            return (Reply::Accepted, false);
        }
        let acp = chat.harness.acp_agent().is_some();
        let Some(live) = chat.live() else {
            return (refused(ErrorCode::NotFound, NOT_RUNNING), false);
        };
        live.interrupt();
        chat.ask_stop();
        let changed = acp && chat.cancel_asks(outbox, false);
        (Reply::Accepted, changed)
    }

    pub(super) fn set_model(&mut self, id: &AgentRef, model: ModelId) -> Reply {
        let Some(chat) = self.open.get_mut(id) else {
            return refused(ErrorCode::NotFound, UNKNOWN_CHAT);
        };
        if let Some(live) = chat.live() {
            live.set_model(&model);
        }
        chat.choices.model = Some(model);
        Reply::Accepted
    }

    pub(super) fn set_effort(&mut self, id: &AgentRef, effort: Option<Effort>) -> Reply {
        let Some(chat) = self.open.get_mut(id) else {
            return refused(ErrorCode::NotFound, UNKNOWN_CHAT);
        };
        chat.choices.effort = effort;
        if let Some(acp) = chat.acp.as_mut() {
            acp.follow_effort(effort);
        }
        if chat.harness.answers_slash_commands() {
            let effort = effort.filter(|_| chat.live.is_some());
            queue_effort(&mut chat.commands, effort);
        } else if let Some(live) = chat.live() {
            live.set_effort(effort);
        }
        Reply::Accepted
    }

    pub(super) fn set_thinking(&mut self, id: &AgentRef, thinking: bool) -> Reply {
        let Some(chat) = self.open.get_mut(id) else {
            return refused(ErrorCode::NotFound, UNKNOWN_CHAT);
        };
        chat.commands.push(SlashCommand::Thinking(thinking));
        Reply::Accepted
    }

    pub(super) fn set_permission_mode(&mut self, id: &AgentRef, mode: PermissionMode) -> Reply {
        let Some(chat) = self.open.get_mut(id) else {
            return refused(ErrorCode::NotFound, UNKNOWN_CHAT);
        };
        if let Some(live) = chat.live() {
            live.set_permission_mode(mode);
        }
        if let Some(acp) = chat.acp.as_mut() {
            acp.follow_permission(mode);
        }
        chat.choices.permission_mode = Some(mode);
        Reply::Accepted
    }

    pub(super) fn rewind(
        &mut self,
        id: &AgentRef,
        (index, prompt): (usize, Prompt),
        scope: RewindScope,
        outbox: &mut Vec<EventKind>,
    ) -> Reply {
        let Some(chat) = self.open.get_mut(id) else {
            return refused(ErrorCode::NotFound, UNKNOWN_CHAT);
        };
        let Some(message) = chat.messages.get(index) else {
            return refused(ErrorCode::NotFound, NO_REWIND_POINT);
        };
        let Some(point) = message.rewind.clone() else {
            return refused(ErrorCode::NotFound, NO_REWIND_POINT);
        };
        if !chat.is_free() {
            return refused(ErrorCode::Unsupported, BUSY);
        }
        let home = chat
            .harness
            .rewinds_from_home()
            .then(|| chat.home.clone())
            .flatten();
        chat.problem = None;
        chat.begin_work();
        chat.rewinding = Some(Rewinding {
            index,
            prompt,
            order: Some(RewindRequest { point, scope, home }),
        });
        chat.tell_state(outbox);
        Reply::Accepted
    }

    pub(super) fn answer(
        &mut self,
        id: &AgentRef,
        ask: ChatAskId,
        answer: &AskAnswer,
        work: &mut ChatWork<'_>,
    ) -> Reply {
        let issued = ask.0 < self.next_ask;
        let Some(chat) = self.open.get_mut(id) else {
            return refused(ErrorCode::NotFound, UNKNOWN_CHAT);
        };
        let Some(held) = chat.asks.remove(&ask) else {
            return if issued {
                refused(ErrorCode::AlreadyAnswered, ALREADY_ANSWERED)
            } else {
                refused(ErrorCode::NotFound, UNKNOWN_ASK)
            };
        };
        let acp = chat.harness.acp_agent().is_some();
        let sent = if let Some(live) = chat.live() {
            live.answer(&held, answer);
            true
        } else {
            false
        };
        if !acp {
            let outcome = held.kind.outcome(answer.verdict(&held.kind));
            chat.fold(&ChatEntry::Asked(outcome), work.outbox);
        } else if sent {
            chat.pending_answers.insert(
                ask,
                PendingAnswer {
                    generation: chat.generation,
                    ask: held.clone(),
                },
            );
        } else {
            chat.fold(
                &ChatEntry::Asked(held.kind.outcome(krad_domain::AskVerdict::Cancelled)),
                work.outbox,
            );
        }
        chat.dismissed_asks.remove(&ask);
        work.outbox.push(EventKind::ChatAskSettled {
            chat: id.clone(),
            ask,
        });
        work.effects
            .push(ChatEffect::ReconcileAsks { chat: id.clone() });
        Reply::Accepted
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_last_chosen_effort_waits_for_the_turn_to_end() {
        let mut commands = vec![SlashCommand::Thinking(true)];
        queue_effort(&mut commands, Some(Effort::Max));
        queue_effort(&mut commands, Some(Effort::Low));
        assert_eq!(
            commands,
            [
                SlashCommand::Thinking(true),
                SlashCommand::Effort(Effort::Low)
            ]
        );
        queue_effort(&mut commands, None);
        assert_eq!(commands, [SlashCommand::Thinking(true)]);
    }
}

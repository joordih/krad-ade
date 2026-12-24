use krad_domain::{AgentState, AttentionKind, EnvironmentData, TerminalId};
use krad_protocol::{
    hosted_summaries, AgentRef, ChatAsk, ChatFacts, ChatPage, ChatState, ChatSummary, HostedSummary,
};
use std::collections::HashMap;

use super::chat::Chat;
use super::{Chats, CHAT_PAGE};
use crate::cloud::runners::OwnActivity;

const MAX_SNAPSHOT_CHAT_BYTES: usize = 4 * 1024 * 1024;
const TRIM_DIVISOR: usize = 2;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct ChatTurn {
    pub(crate) working: bool,
    pub(crate) waiting: Option<AttentionKind>,
    pub(crate) failed: bool,
}

impl ChatTurn {
    pub(crate) const fn agent_state(self) -> AgentState {
        match (self.working, self.waiting) {
            (true, _) => AgentState::Working,
            (false, Some(_)) => AgentState::WaitingForInput,
            (false, None) => AgentState::Idle,
        }
    }
}

impl Chats {
    pub(crate) fn turn(&self, id: &AgentRef) -> Option<ChatTurn> {
        let chat = self.open.get(id)?;
        let signing_in = chat
            .acp
            .as_ref()
            .is_some_and(|acp| acp.shown.sign_in.is_some());
        let waiting = chat
            .asks
            .values()
            .next()
            .map(|ask| ask.kind.attention())
            .or(signing_in.then_some(AttentionKind::Ask));
        Some(ChatTurn {
            working: chat.working || chat.is_importing(),
            waiting,
            failed: chat
                .messages
                .last()
                .is_some_and(|last| last.error.is_some()),
        })
    }

    pub(crate) fn snapshot(&self) -> Vec<ChatSummary> {
        let mut summaries: Vec<ChatSummary> = self
            .open
            .values()
            .map(|chat| ChatSummary {
                state: chat.state(),
                tail: page(chat, chat.messages.len(), CHAT_PAGE),
                asks: asks_of(chat),
            })
            .collect();
        summaries.sort_by(|left, right| {
            let key = |summary: &ChatSummary| {
                (
                    summary.tail.chat.environment.as_str().to_owned(),
                    summary.tail.chat.terminal.0,
                )
            };
            key(left).cmp(&key(right))
        });
        trim_to_budget(summaries, MAX_SNAPSHOT_CHAT_BYTES)
    }

    pub(crate) fn hosted(
        &self,
        data: &EnvironmentData,
        activity: &OwnActivity,
    ) -> Vec<HostedSummary> {
        let states: HashMap<TerminalId, (ChatState, usize, &AgentRef)> = self
            .open
            .values()
            .filter(|chat| chat.id.environment == data.name)
            .map(|chat| (chat.id.terminal, (chat.state(), chat.asks.len(), &chat.id)))
            .collect();
        hosted_summaries(data, |terminal| {
            let (state, asks, chat) = states.get(&terminal)?;
            let heard = activity.of(chat);
            Some(ChatFacts {
                state,
                asks: *asks,
                last_activity: heard.map(|(_, at)| at),
                seq: heard.map(|(seq, _)| seq),
            })
        })
    }

    pub(crate) fn page(&self, id: &AgentRef, before: usize, count: usize) -> Option<ChatPage> {
        self.open.get(id).map(|chat| page(chat, before, count))
    }
}

fn page(chat: &Chat, before: usize, count: usize) -> ChatPage {
    let end = before.min(chat.messages.len());
    let from = end.saturating_sub(count);
    ChatPage {
        chat: chat.id.clone(),
        len: chat.messages.len(),
        from,
        messages: chat.messages[from..end].to_vec(),
    }
}

pub(super) fn asks_of(chat: &Chat) -> Vec<ChatAsk> {
    chat.asks
        .iter()
        .map(|(ask, held)| ChatAsk {
            chat: chat.id.clone(),
            ask: *ask,
            kind: held.kind.clone(),
            can_allow_always: held.can_allow_always(),
        })
        .collect()
}

fn summary_bytes(summary: &ChatSummary) -> usize {
    serde_json::to_vec(summary).map_or(0, |bytes| bytes.len())
}

fn trim_to_budget(mut summaries: Vec<ChatSummary>, budget: usize) -> Vec<ChatSummary> {
    let mut sizes: Vec<usize> = summaries.iter().map(summary_bytes).collect();
    let mut total: usize = sizes.iter().sum();
    while total > budget {
        let Some((index, _)) = summaries
            .iter()
            .enumerate()
            .filter(|(_, summary)| !summary.tail.messages.is_empty())
            .max_by_key(|(index, _)| sizes[*index])
        else {
            break;
        };
        let tail = &mut summaries[index].tail;
        let drop_count = tail.messages.len().div_ceil(TRIM_DIVISOR).max(1);
        tail.messages.drain(..drop_count);
        tail.from += drop_count;
        summaries[index].state.earlier = true;
        let next_size = summary_bytes(&summaries[index]);
        total = total.saturating_sub(sizes[index]) + next_size;
        sizes[index] = next_size;
    }
    summaries
}

#[cfg(test)]
mod tests {
    use super::*;
    use krad_domain::{AgentPreset, ChatMessage, EnvironmentName, Speaker};
    use krad_protocol::ChatPage;

    fn sample_summary(id: u64, count: usize, text_len: usize) -> ChatSummary {
        let text = "x".repeat(text_len);
        ChatSummary {
            state: ChatState::new(AgentPreset::ClaudeCode),
            tail: ChatPage {
                chat: AgentRef {
                    environment: EnvironmentName::new("main".to_owned()),
                    terminal: TerminalId(id),
                },
                len: count,
                from: 0,
                messages: vec![ChatMessage::new(Speaker::Assistant, text); count],
            },
            asks: Vec::new(),
        }
    }

    #[test]
    fn snapshot_chat_budget_trims_oldest_messages_and_sets_from() {
        let summaries = vec![sample_summary(1, 20, 4096), sample_summary(2, 20, 4096)];
        let budget = 32 * 1024;
        let trimmed = trim_to_budget(summaries, budget);
        let bytes: usize = trimmed.iter().map(summary_bytes).sum();
        assert!(bytes <= budget);
        assert!(trimmed.iter().all(|summary| summary.tail.from > 0));
        assert!(trimmed.iter().all(|summary| summary.state.earlier));
        assert!(trimmed
            .iter()
            .all(|summary| summary.tail.from + summary.tail.messages.len() == summary.tail.len));
    }
}

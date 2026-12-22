use krad_domain::ChatMessage;
use krad_protocol::{AgentRef, ChatAsk, ChatMirror, ChatState, MirrorChange};
use std::{collections::HashSet, sync::Arc};

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct SharedChat {
    pub(crate) state: ChatState,
    pub(crate) asks: Vec<ChatAsk>,
    pub(crate) tail: SharedPage,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct SharedPage {
    pub(crate) chat: AgentRef,
    pub(crate) from: usize,
    pub(crate) len: usize,
    pub(crate) messages: Messages,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Messages {
    history: Arc<[Arc<ChatMessage>]>,
    latest: Option<Arc<ChatMessage>>,
}

impl Messages {
    pub(crate) fn len(&self) -> usize {
        self.history.len() + usize::from(self.latest.is_some())
    }

    pub(crate) fn last(&self) -> Option<&ChatMessage> {
        self.latest.as_deref()
    }

    pub(crate) fn get(&self, index: usize) -> Option<&Arc<ChatMessage>> {
        if index == self.history.len() {
            self.latest.as_ref()
        } else {
            self.history.get(index)
        }
    }
}

impl std::ops::Index<usize> for Messages {
    type Output = ChatMessage;
    fn index(&self, index: usize) -> &Self::Output {
        match &self.latest {
            Some(message) if index == self.history.len() => message,
            _ => &self.history[index],
        }
    }
}

#[derive(Default)]
pub(super) struct Cache {
    from: usize,
    messages: Messages,
    changed: HashSet<usize>,
}

impl Cache {
    pub(super) fn note(&mut self, change: MirrorChange) {
        match change {
            MirrorChange::Message(index) => {
                if let Some(local) = index.checked_sub(self.from) {
                    self.changed.insert(local);
                }
            }
            MirrorChange::Prepended(count) => self.from += count,
            MirrorChange::Cut(_) | MirrorChange::State | MirrorChange::Asks => (),
        }
    }

    pub(super) fn snapshot(&mut self, chat: &AgentRef, mirror: &ChatMirror) -> SharedChat {
        let history_len = mirror.messages.len().saturating_sub(1);
        let message = |index: usize| {
            (mirror.from + index)
                .checked_sub(self.from)
                .filter(|old| !self.changed.contains(old))
                .and_then(|old| self.messages.get(old))
                .map_or_else(|| Arc::new(mirror.messages[index].clone()), Arc::clone)
        };
        let history = if self.from == mirror.from
            && self.messages.history.len() == history_len
            && self.changed.iter().all(|index| *index >= history_len)
        {
            Arc::clone(&self.messages.history)
        } else {
            (0..history_len).map(message).collect()
        };
        let latest = mirror.messages.last().map(|_| message(history_len));
        self.messages = Messages { history, latest };
        self.from = mirror.from;
        self.changed.clear();
        SharedChat {
            state: mirror.state.clone(),
            asks: mirror.asks.clone(),
            tail: SharedPage {
                chat: chat.clone(),
                from: mirror.from,
                len: mirror.len(),
                messages: self.messages.clone(),
            },
        }
    }
}

#[cfg(any(test, debug_assertions))]
impl FromIterator<ChatMessage> for Messages {
    fn from_iter<T: IntoIterator<Item = ChatMessage>>(iter: T) -> Self {
        let mut messages: Vec<_> = iter.into_iter().map(Arc::new).collect();
        Self {
            latest: messages.pop(),
            history: messages.into(),
        }
    }
}

#[cfg(test)]
impl From<krad_protocol::ChatSummary> for SharedChat {
    fn from(value: krad_protocol::ChatSummary) -> Self {
        let chat = value.tail.chat.clone();
        Cache::default().snapshot(&chat, &value.into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use krad_domain::{AgentPreset, EnvironmentName, Speaker, TerminalId};
    use krad_protocol::{ChatPage, EventKind};

    fn shared(a: &Messages, i: usize, b: &Messages, j: usize) -> bool {
        a.get(i)
            .zip(b.get(j))
            .is_some_and(|(left, right)| Arc::ptr_eq(left, right))
    }

    fn key() -> AgentRef {
        AgentRef {
            environment: EnvironmentName::new("workspace".into()),
            terminal: TerminalId(1),
        }
    }

    fn line(n: usize) -> ChatMessage {
        ChatMessage::new(Speaker::Assistant, format!("Line {n}"))
    }

    fn mirror(count: usize) -> ChatMirror {
        let mut mirror = ChatMirror::new(ChatState::new(AgentPreset::Codex));
        mirror.messages = (0..count).map(line).collect();
        mirror
    }

    #[test]
    fn streaming_shares_the_entire_history_and_leaves_existing_frames_unchanged() {
        const COUNT: usize = 7_077;
        let mut chat = mirror(COUNT);
        let mut cache = Cache::default();
        let initial = cache.snapshot(&key(), &chat).tail.messages;
        for _ in 0..32 {
            chat.messages[COUNT - 1].text.push('!');
            cache.note(MirrorChange::Message(COUNT - 1));
            let next = cache.snapshot(&key(), &chat).tail.messages;
            assert!(Arc::ptr_eq(&initial.history, &next.history));
            assert_eq!(next.last(), chat.messages.last());
            assert_eq!(initial.last(), Some(&line(COUNT - 1)));
            cache.note(MirrorChange::State);
            let unchanged = cache.snapshot(&key(), &chat).tail.messages;
            assert!(shared(&next, COUNT - 1, &unchanged, COUNT - 1));
        }
    }

    #[test]
    fn changed_and_shifted_rows_keep_their_correct_text_and_identity() -> Result<(), &'static str> {
        let mut chat = mirror(3);
        let mut cache = Cache::default();
        let initial = cache.snapshot(&key(), &chat).tail.messages;
        for event in [
            EventKind::ChatMessageChanged {
                chat: key(),
                index: 1,
                message: Box::new(line(10)),
            },
            EventKind::ChatMessagesPrepended {
                chat: key(),
                count: 1,
            },
            EventKind::ChatMessageAdded {
                chat: key(),
                index: 4,
                message: Box::new(line(11)),
            },
        ] {
            cache.note(chat.apply(&event).ok_or("event ignored")?);
        }
        chat.prepend(ChatPage {
            chat: key(),
            len: 5,
            from: 0,
            messages: vec![line(9)],
        });
        let next = cache.snapshot(&key(), &chat).tail.messages;
        for (index, n) in [9, 0, 10, 2, 11].into_iter().enumerate() {
            assert_eq!(next[index], line(n));
        }
        assert!(shared(&initial, 0, &next, 1));
        assert!(shared(&initial, 2, &next, 3));
        assert_eq!(initial[1], line(1));
        chat.messages.drain(..2);
        chat.from += 2;
        cache.note(
            chat.apply(&EventKind::ChatMessagesCut {
                chat: key(),
                len: 4,
            })
            .ok_or("cut ignored")?,
        );
        let cut = cache.snapshot(&key(), &chat).tail;
        assert_eq!((cut.from, cut.len, cut.messages.len()), (2, 4, 2));
        assert!(shared(&next, 2, &cut.messages, 0));
        assert!(shared(&next, 3, &cut.messages, 1));
        Ok(())
    }
}

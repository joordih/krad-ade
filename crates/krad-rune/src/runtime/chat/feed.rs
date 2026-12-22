mod shared;
use crate::features::chat::PAGE_SIZE;
use futures::{FutureExt, StreamExt as _};
use krad_client::{Feeds, InProcess, RuntimeClient};
use krad_protocol::{
    AgentRef, Answer, ChatCommand, ChatMirror, ChatSummary, Command, EventKind, Feed, MirrorChange,
};
use shared::Cache;
#[cfg(test)]
pub(crate) use shared::Messages;
pub(crate) use shared::SharedChat;
#[cfg(any(test, debug_assertions))]
pub(crate) use shared::SharedPage;

const BATCH: usize = 512;
const STOPPED: &str = "The runtime stopped while watching this chat.";
const CLOSED: &str = "This chat has closed.";
const INVALID_PAGE: &str = "The runtime returned an unexpected chat history page.";

pub(crate) struct Watch {
    key: AgentRef,
    window: usize,
    feed: Feeds,
    mirror: Option<ChatMirror>,
    cache: Cache,
    page: Option<krad_client::Answer<Answer>>,
    seek: Option<(usize, krad_client::Answer<Answer>)>,
}

pub(crate) fn watch(client: &InProcess, key: AgentRef) -> Watch {
    Watch {
        key,
        window: PAGE_SIZE,
        feed: client.subscribe(None),
        mirror: None,
        cache: Cache::default(),
        page: None,
        seek: None,
    }
}

impl Watch {
    pub(crate) fn seek(&mut self, client: &InProcess, before: usize) {
        let request = ChatCommand::Page {
            chat: self.key.clone(),
            before,
            count: PAGE_SIZE,
        };
        self.seek = Some((before, client.ask(Command::Chat(request))));
    }

    pub(crate) fn sought(&mut self) -> Option<(usize, Result<krad_protocol::ChatPage, String>)> {
        let (before, answer) = self.seek.as_mut()?;
        let result = answer.now_or_never()?;
        let end = *before;
        self.seek = None;
        let page = match result {
            Ok(Answer::ChatPage(page)) if page.chat == self.key => Ok(page),
            Ok(Answer::Failed { message, .. }) => Err(message),
            Ok(_) => Err(INVALID_PAGE.into()),
            Err(error) => Err(error.to_string()),
        };
        Some((end, page))
    }

    pub(crate) fn show(&mut self, count: usize) {
        self.window = self.window.max(count);
    }

    pub(crate) fn more(&mut self) {
        if let Some(mirror) = &self.mirror {
            self.show(mirror.messages.len().saturating_add(PAGE_SIZE));
        }
    }

    fn replace(&mut self, chats: Vec<ChatSummary>) -> Result<bool, String> {
        let was_open = self.mirror.is_some();
        self.page = None;
        self.cache = Cache::default();
        self.mirror = chats
            .into_iter()
            .find(|summary| summary.tail.chat == self.key)
            .map(ChatMirror::from);
        if was_open && self.mirror.is_none() {
            return Err(CLOSED.into());
        }
        Ok(self.mirror.is_some())
    }

    fn event(&mut self, event: &EventKind) -> Result<bool, String> {
        if event.chat() != Some(&self.key) {
            return Ok(false);
        }
        match event {
            EventKind::ChatClosed { .. } => {
                self.page = None;
                self.cache = Cache::default();
                self.mirror = None;
                return Err(CLOSED.into());
            }
            EventKind::ChatOpened { state, .. } if self.mirror.is_none() => {
                self.mirror = Some(ChatMirror::new(*state.clone()));
                return Ok(true);
            }
            _ => {}
        }
        let change = self.mirror.as_mut().and_then(|mirror| mirror.apply(event));
        if matches!(
            change,
            Some(MirrorChange::Cut(_) | MirrorChange::Prepended(_))
        ) {
            self.page = None;
        }
        if let Some(change) = change {
            self.cache.note(change);
        }
        Ok(change.is_some())
    }

    fn receive(&mut self) -> Result<bool, String> {
        let mut changed = false;
        for _ in 0..BATCH {
            match self.feed.next().now_or_never() {
                None => break,
                Some(None) => return Err(STOPPED.into()),
                Some(Some(Feed::Snapshot(snapshot))) => changed = self.replace(snapshot.chats)?,
                Some(Some(Feed::Event(event))) => changed |= self.event(&event.kind)?,
            }
        }
        Ok(changed)
    }

    fn history(
        &mut self,
        ask: impl FnOnce(Command) -> krad_client::Answer<Answer>,
    ) -> Result<bool, String> {
        let Some(mirror) = self.mirror.as_mut() else {
            return Ok(false);
        };
        let mut changed = false;
        if let Some(result) = self.page.as_mut().and_then(FutureExt::now_or_never) {
            self.page = None;
            let page = match result.map_err(|error| error.to_string())? {
                Answer::ChatPage(page) if page.chat == self.key => page,
                Answer::Failed { message, .. } => return Err(message),
                _ => return Err(INVALID_PAGE.into()),
            };
            if page.from + page.messages.len() != mirror.from || page.messages.is_empty() {
                return Err(INVALID_PAGE.into());
            }
            mirror.prepend(page);
            changed = true;
        }
        if self.page.is_none() && mirror.messages.len() > self.window {
            let excess = mirror.messages.len() - self.window;
            mirror.messages.drain(..excess);
            mirror.from += excess;
        }
        let missing = self.window.saturating_sub(mirror.messages.len());
        if missing > 0 && mirror.from > 0 && self.page.is_none() {
            self.page = Some(ask(Command::Chat(ChatCommand::Page {
                chat: self.key.clone(),
                before: mirror.from,
                count: missing.min(PAGE_SIZE).min(mirror.from),
            })));
        }
        Ok(changed)
    }

    fn summary(&mut self) -> Option<SharedChat> {
        Some(self.cache.snapshot(&self.key, self.mirror.as_ref()?))
    }

    pub(crate) fn poll(&mut self, client: &InProcess) -> Result<Option<SharedChat>, String> {
        let changed = self.receive()?;
        let prepended = self.history(|command| client.ask(command))?;
        if changed || prepended {
            Ok(self.summary())
        } else {
            Ok(None)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use krad_domain::{AgentPreset, ChatMessage, EnvironmentName, Speaker, TerminalId};
    use krad_protocol::{ChatPage, ChatState, Event, Seq};

    fn key(id: u64) -> AgentRef {
        AgentRef {
            environment: EnvironmentName::new("workspace".into()),
            terminal: TerminalId(id),
        }
    }

    fn watching() -> Watch {
        Watch {
            key: key(1),
            window: PAGE_SIZE,
            feed: futures::stream::pending().boxed(),
            mirror: None,
            cache: Cache::default(),
            page: None,
            seek: None,
        }
    }

    fn summary(id: u64) -> ChatSummary {
        ChatSummary {
            state: ChatState::new(AgentPreset::Codex),
            tail: ChatPage {
                chat: key(id),
                len: 1,
                from: 0,
                messages: vec![ChatMessage::new(Speaker::Assistant, "Hello".into())],
            },
            asks: Vec::new(),
        }
    }

    #[test]
    fn only_the_selected_chat_updates_and_pending_reads_return_immediately() -> Result<(), String> {
        let mut watch = watching();
        assert!(!watch.receive()?);
        assert!(watch.replace(vec![summary(2), summary(1)])?);
        watch.feed = futures::stream::iter([2, 1].into_iter().map(|id| {
            Feed::Event(Event {
                seq: Seq(3 - id),
                kind: EventKind::ChatMessageAppended {
                    chat: key(id),
                    index: 0,
                    text: " there".into(),
                },
            })
        }))
        .chain(futures::stream::pending())
        .boxed();
        assert!(watch.receive()?);
        assert!(!watch.receive()?);
        let shown = watch.summary().ok_or(MISSING_TEST)?;
        assert_eq!(shown.tail.messages[0].text, "Hello there");
        assert!(watch.replace(vec![summary(1)])?);
        assert_eq!(watch.summary(), Some(summary(1).into()));
        assert!(watch
            .event(&EventKind::ChatClosed { chat: key(1) })
            .is_err());
        assert_eq!(watch.summary(), None);
        Ok(())
    }

    #[test]
    fn replacement_refreshes_both_earlier_and_latest_text_at_the_same_indices() -> Result<(), String>
    {
        let mut watch = watching();
        let mut original = summary(1);
        original
            .tail
            .messages
            .insert(0, ChatMessage::new(Speaker::User, "First".into()));
        original.tail.len = 2;
        watch.replace(vec![original.clone()])?;
        let initial = watch.summary().ok_or(MISSING_TEST)?;
        watch.event(&EventKind::ChatMessageAppended {
            chat: key(1),
            index: 1,
            text: " there".into(),
        })?;
        let streamed = watch.summary().ok_or(MISSING_TEST)?;
        assert_eq!(streamed.tail.messages[1].text, "Hello there");
        assert_eq!(initial.tail.messages[1].text, "Hello");
        original.tail.messages[0].text = "Second".into();
        watch.replace(vec![original])?;
        let refreshed = watch.summary().ok_or(MISSING_TEST)?;
        assert_eq!(refreshed.tail.messages[0].text, "Second");
        assert_eq!(refreshed.tail.messages[1].text, "Hello");
        assert_eq!(streamed.tail.messages[0].text, "First");
        Ok(())
    }

    const MISSING_TEST: &str = "Expected chat summary";

    #[test]
    fn opening_after_subscription_can_prepend_history() -> Result<(), String> {
        let mut watch = watching();
        assert!(!watch.replace(Vec::new())?);
        assert!(watch.event(&EventKind::ChatOpened {
            chat: key(1),
            state: Box::new(ChatState::new(AgentPreset::Codex))
        })?);
        assert!(watch.event(&EventKind::ChatMessagesPrepended {
            chat: key(1),
            count: 1
        })?);
        assert!(!watch.history(|command| {
            assert_eq!(
                command,
                Command::Chat(ChatCommand::Page {
                    chat: key(1),
                    before: 1,
                    count: 1
                })
            );
            futures::future::ready(Ok(Answer::ChatPage(summary(1).tail))).boxed()
        })?);
        assert!(watch.history(|_| futures::future::pending().boxed())?);
        assert!(watch.page.is_none());
        assert_eq!(watch.summary(), Some(summary(1).into()));
        Ok(())
    }

    #[test]
    fn fresh_snapshot_cancels_pending_history_and_other_chats_cannot_merge() -> Result<(), String> {
        let mut watch = watching();
        let mut partial = summary(1);
        partial.tail.from = 1;
        partial.tail.len = 2;
        watch.replace(vec![partial.clone()])?;
        assert!(!watch.history(|_| futures::future::pending().boxed())?);
        assert!(watch.page.is_some());
        watch.replace(vec![partial.clone()])?;
        assert!(watch.page.is_none());
        watch.page = Some(futures::future::ready(Ok(Answer::ChatPage(summary(2).tail))).boxed());
        assert_eq!(
            watch.history(|_| futures::future::pending().boxed()),
            Err(INVALID_PAGE.into())
        );
        assert_eq!(watch.summary(), Some(partial.into()));
        Ok(())
    }
}

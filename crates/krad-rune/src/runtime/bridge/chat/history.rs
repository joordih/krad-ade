use super::super::{Bridge, Request};
use super::neighbors::Observers;
use crate::features::chat::Earlier;
use crate::runtime::chat::feed::{SharedChat, Watch};
use krad_protocol::{AgentRef, ChatCommand};

const UNAVAILABLE: &str = "Runtime unavailable";

pub(in crate::runtime::bridge) struct Reading {
    chat: AgentRef,
    len: usize,
    from: usize,
    problem: Option<String>,
}

impl Reading {
    fn settled_by(&self, summary: &SharedChat) -> bool {
        summary.tail.chat == self.chat
            && (summary.state.problem != self.problem
                || if self.from > 0 {
                    summary.tail.from < self.from || summary.tail.len < self.len
                } else if summary.tail.from > 0 {
                    summary.tail.messages.len() > self.len
                } else {
                    summary.tail.len != self.len || !summary.state.earlier
                })
    }
}

impl Bridge {
    pub(in crate::runtime::bridge) fn earlier(&self, chat: &SharedChat) -> Earlier {
        let reading = self
            .reading
            .iter()
            .any(|reading| reading.chat == chat.tail.chat);
        if reading
            || (chat.tail.from > 0 && chat.tail.messages.len() < crate::features::chat::PAGE_SIZE)
        {
            Earlier::Loading
        } else if chat.tail.from > 0 || chat.state.earlier {
            Earlier::Available
        } else {
            Earlier::None
        }
    }

    pub(crate) fn context_history(&self, chat: &SharedChat) -> Earlier {
        if self.connected && !self.read_only() && self.active.as_ref() == Some(&chat.tail.chat) {
            self.earlier(chat)
        } else {
            Earlier::None
        }
    }

    pub(crate) fn request_earlier(&mut self, key: &AgentRef) {
        if !self.connected || self.read_only() {
            return;
        }
        let Some(summary) = self.live_chat(key) else {
            return;
        };
        if self.earlier(summary) != Earlier::Available {
            return;
        }
        let reading = Reading {
            chat: key.clone(),
            len: summary.tail.len,
            from: summary.tail.from,
            problem: summary.state.problem.clone(),
        };
        let request = if summary.tail.from > 0 {
            Request::Window(
                key.clone(),
                summary
                    .tail
                    .messages
                    .len()
                    .saturating_add(crate::features::chat::PAGE_SIZE),
            )
        } else {
            Request::Configure(
                key.clone(),
                Box::new(ChatCommand::ShowEarlier { chat: key.clone() }),
            )
        };
        let sent = self
            .link
            .as_ref()
            .is_some_and(|link| link.send.send(request).is_ok());
        if sent {
            self.reading.push(reading);
        } else {
            self.errors.insert(key.clone(), UNAVAILABLE.into());
        }
    }

    pub(in crate::runtime::bridge) fn earlier_shown(&mut self, summary: &SharedChat) {
        self.reading.retain(|reading| !reading.settled_by(summary));
    }

    pub(in crate::runtime::bridge) fn earlier_failed(&mut self, key: &AgentRef) {
        self.reading.retain(|reading| reading.chat != *key);
    }
}

impl Bridge {
    pub(in crate::runtime::bridge) fn restore_reading(
        &self,
        model: &mut crate::features::chat::Model,
        summary: &SharedChat,
    ) {
        let Some(link) = &self.link else {
            return;
        };
        let chat = &summary.tail.chat;
        if let Some(count) = model.restore_window(summary.tail.len) {
            let _ = link.send.send(Request::Window(chat.clone(), count));
        }
        if let Some(before) = model.take_seek() {
            let _ = link.send.send(Request::Seek(chat.clone(), before));
        }
    }
}

fn stream_of<'a>(
    watch: &'a mut Option<(AgentRef, Watch)>,
    neighbors: &'a mut Observers,
    key: &AgentRef,
) -> Option<&'a mut Watch> {
    match watch {
        Some((active, stream)) if active == key => Some(stream),
        _ => neighbors.watch(key),
    }
}

pub(in crate::runtime::bridge) fn read(
    client: &krad_client::InProcess,
    watch: &mut Option<(AgentRef, Watch)>,
    neighbors: &mut Observers,
    request: Request,
) {
    match request {
        Request::Seek(key, before) => {
            if let Some(stream) = stream_of(watch, neighbors, &key) {
                stream.seek(client, before);
            }
        }
        Request::Window(key, count) => {
            if let Some(stream) = stream_of(watch, neighbors, &key) {
                stream.show(count);
            }
        }
        _ => {}
    }
}

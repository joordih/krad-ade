use krad_domain::{ToolCall, ToolKind as ShownKind, ToolOutput};

use super::{row_id, Rows};
use crate::acp::chat::output::shown_text_output;
use crate::acp::chat::translate::text::blocks_text;
use crate::acp::content::ContentBlock;
use crate::acp::ids::{MessageId, SessionId};
use crate::acp::update::{Patch, SessionMessage, SessionMessageChunk};
use crate::control::LiveEvent;

const MESSAGE_TO: &str = "Message to";
const MESSAGE_FROM: &str = "Message from";
const ANOTHER_SESSION: &str = "another session";

#[derive(Debug)]
pub(super) struct MessageState {
    sender: Option<SessionId>,
    recipient: Option<SessionId>,
    content: Vec<ContentBlock>,
    name: Option<String>,
}

impl MessageState {
    fn new() -> Self {
        Self {
            sender: None,
            recipient: None,
            content: Vec::new(),
            name: None,
        }
    }
}

fn apply<T: Clone>(slot: &mut Option<T>, patch: &Patch<T>) {
    match patch {
        Patch::Unchanged => {}
        Patch::Cleared => *slot = None,
        Patch::Set(value) => *slot = Some(value.clone()),
    }
}

impl Rows {
    pub(in crate::acp::chat) fn session_message(
        &mut self,
        message: SessionMessage,
    ) -> Vec<LiveEvent> {
        let participants_changed = !message.sender_session_id.is_unchanged()
            || !message.recipient_session_id.is_unchanged();
        let state = self
            .messages
            .entry(message.message_id.clone())
            .or_insert_with(MessageState::new);
        apply(&mut state.sender, &message.sender_session_id);
        apply(&mut state.recipient, &message.recipient_session_id);
        match message.content {
            Patch::Unchanged => {}
            Patch::Cleared => state.content.clear(),
            Patch::Set(blocks) => {
                if blocks.is_empty() {
                    state.content.clear();
                } else {
                    state.content = blocks;
                }
            }
        }
        let sender = state.sender.clone();
        let recipient = state.recipient.clone();
        let stored_name = state.name.clone();
        let text = blocks_text(&state.content);
        let name = if stored_name.is_none() || participants_changed {
            self.message_name(sender.as_ref(), recipient.as_ref())
        } else {
            stored_name.unwrap_or_default()
        };
        if let Some(state) = self.messages.get_mut(&message.message_id) {
            state.name = Some(name.clone());
        }
        self.show_message(&message.message_id, name, text)
    }

    pub(in crate::acp::chat) fn session_message_chunk(
        &mut self,
        chunk: SessionMessageChunk,
    ) -> Vec<LiveEvent> {
        let state = self
            .messages
            .entry(chunk.message_id.clone())
            .or_insert_with(MessageState::new);
        state.content.push(chunk.content);
        let sender = state.sender.clone();
        let recipient = state.recipient.clone();
        let stored_name = state.name.clone();
        let text = blocks_text(&state.content);
        let name =
            stored_name.unwrap_or_else(|| self.message_name(sender.as_ref(), recipient.as_ref()));
        if let Some(state) = self.messages.get_mut(&chunk.message_id) {
            state.name = Some(name.clone());
        }
        self.show_message(&chunk.message_id, name, text)
    }

    fn show_message(
        &mut self,
        message_id: &MessageId,
        name: String,
        text: String,
    ) -> Vec<LiveEvent> {
        let transcript = self
            .root
            .as_ref()
            .map_or_else(String::new, |root| root.0.clone());
        let row = row_id("message", &format!("{transcript}-{}", message_id.0));
        let call = ToolCall {
            id: Some(row.clone()),
            name,
            kind: ShownKind::Other,
            summary: String::new(),
            edits: Vec::new(),
        };
        let output = if text.is_empty() {
            ToolOutput::default()
        } else {
            shown_text_output(text)
        };
        let mut events = self.ensure(row.clone(), call);
        events.extend(self.set_output(&row, output));
        events
    }

    fn message_name(&self, sender: Option<&SessionId>, recipient: Option<&SessionId>) -> String {
        let root = self.root.as_ref();
        let outgoing = sender.is_some() && sender == root;
        if outgoing {
            return match recipient.and_then(|id| self.known_title(id)) {
                Some(title) => format!("{MESSAGE_TO} {title}"),
                None => format!("{MESSAGE_TO} {ANOTHER_SESSION}"),
            };
        }
        match sender.and_then(|id| self.known_title(id)) {
            Some(title) => format!("{MESSAGE_FROM} {title}"),
            None => format!("{MESSAGE_FROM} {ANOTHER_SESSION}"),
        }
    }
}

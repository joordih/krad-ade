use agent_client_protocol_schema::v1::{MessageId, SessionId, SessionMessage, SessionMessageChunk};
use agent_client_protocol_schema::MaybeUndefined;
use krad_domain::{ToolCall, ToolKind as ShownKind, ToolOutput};

use super::Rows;
use crate::harness::acp::chat::output::BoundedText;
use crate::harness::acp::chat::translate::text::message_text;
use crate::live::control::LiveEvent;

const MESSAGE_TO: &str = "Message to";
const MESSAGE_FROM: &str = "Message from";
const ANOTHER_SESSION: &str = "another session";

#[derive(Debug)]
pub(super) struct MessageState {
    sender: Option<SessionId>,
    recipient: Option<SessionId>,
    text: BoundedText,
    name: Option<String>,
}

impl MessageState {
    fn new() -> Self {
        Self {
            sender: None,
            recipient: None,
            text: BoundedText::default(),
            name: None,
        }
    }
}

fn apply<T: Clone>(slot: &mut Option<T>, patch: &MaybeUndefined<T>) {
    match patch {
        MaybeUndefined::Undefined => {}
        MaybeUndefined::Null => *slot = None,
        MaybeUndefined::Value(value) => *slot = Some(value.clone()),
    }
}

impl Rows {
    pub(in crate::harness::acp::chat) fn session_message(
        &mut self,
        message: SessionMessage,
    ) -> Vec<LiveEvent> {
        let participants_changed = !message.sender_session_id.is_undefined()
            || !message.recipient_session_id.is_undefined();
        let explicit = !message.content.is_undefined();
        let state = self
            .messages
            .entry(message.message_id.clone())
            .or_insert_with(MessageState::new);
        apply(&mut state.sender, &message.sender_session_id);
        apply(&mut state.recipient, &message.recipient_session_id);
        match message.content {
            MaybeUndefined::Undefined => {}
            MaybeUndefined::Null => state.text.clear(),
            MaybeUndefined::Value(blocks) => {
                state.text.clear();
                for block in &blocks {
                    if let Some(piece) = message_text(block) {
                        state.text.push(&piece);
                    }
                }
            }
        }
        let sender = state.sender.clone();
        let recipient = state.recipient.clone();
        let stored_name = state.name.clone();
        let output = state.text.output();
        let name = if stored_name.is_none() || participants_changed {
            self.message_name(sender.as_ref(), recipient.as_ref())
        } else {
            stored_name.unwrap_or_default()
        };
        if let Some(state) = self.messages.get_mut(&message.message_id) {
            state.name = Some(name.clone());
        }
        self.show_message(&message.message_id, name, output, explicit)
    }

    pub(in crate::harness::acp::chat) fn session_message_chunk(
        &mut self,
        chunk: &SessionMessageChunk,
    ) -> Vec<LiveEvent> {
        let state = self
            .messages
            .entry(chunk.message_id.clone())
            .or_insert_with(MessageState::new);
        let explicit = if let Some(piece) = message_text(&chunk.content) {
            state.text.push(&piece);
            true
        } else {
            false
        };
        let sender = state.sender.clone();
        let recipient = state.recipient.clone();
        let stored_name = state.name.clone();
        let output = state.text.output();
        let name =
            stored_name.unwrap_or_else(|| self.message_name(sender.as_ref(), recipient.as_ref()));
        if let Some(state) = self.messages.get_mut(&chunk.message_id) {
            state.name = Some(name.clone());
        }
        self.show_message(&chunk.message_id, name, output, explicit)
    }

    fn show_message(
        &mut self,
        message_id: &MessageId,
        name: String,
        output: ToolOutput,
        explicit: bool,
    ) -> Vec<LiveEvent> {
        let row = self.scoped_row_id("message", message_id.0.as_ref());
        let call = ToolCall {
            id: Some(row.clone()),
            name,
            kind: ShownKind::Other,
            summary: String::new(),
            edits: Vec::new(),
        };
        let mut events = self.ensure(row.clone(), call);
        events.extend(self.set_output(&row, output, explicit));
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

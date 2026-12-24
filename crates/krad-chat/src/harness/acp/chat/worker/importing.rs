use agent_client_protocol_schema::v1::ContentChunk;

use super::Worker;
use crate::live::control::LiveEvent;

impl<S: FnMut(LiveEvent)> Worker<S> {
    pub(super) fn import_user_chunk(&mut self, chunk: &ContentChunk) {
        let Some(text) = crate::harness::acp::chat::translate::text::message_text(&chunk.content)
        else {
            return;
        };
        if text.is_empty() {
            return;
        }
        match &mut self.pending_user {
            Some((id, buffer)) if *id == chunk.message_id => buffer.push_str(&text),
            _ => {
                self.flush_user();
                self.pending_user = Some((chunk.message_id.clone(), text));
            }
        }
    }

    pub(super) fn flush_user(&mut self) {
        let Some((_, text)) = self.pending_user.take() else {
            return;
        };
        if !text.trim().is_empty() {
            (self.sink)(LiveEvent::UserMessage(text));
        }
    }
}

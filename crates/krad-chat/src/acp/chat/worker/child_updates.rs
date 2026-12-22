use tracing::debug;

use super::Worker;
use crate::acp::chat::translate::text::{blocks_text, message_text};
use crate::acp::ids::SessionId;
use crate::acp::update::{
    ContentChunk, Patch, SessionMessage, SessionMessageChunk, SessionUpdate, SubagentUpdate,
    ToolCall, ToolCallUpdate,
};
use crate::control::LiveEvent;

impl<S: FnMut(LiveEvent)> Worker<S> {
    fn emit_all(&mut self, events: Vec<LiveEvent>) {
        for event in events {
            (self.sink)(event);
        }
    }

    pub(super) fn clear_children(&mut self) {
        self.children.clear();
        self.translator.sessions_cleared();
    }

    pub(super) fn drop_historical_children(&mut self) {
        self.children.drop_historical();
        let rows = self.children.all_rows();
        for (id, name, summary) in rows {
            let events = self.translator.subagent_row(&id, &name, &summary);
            self.emit_all(events);
        }
    }

    pub(super) fn connection_ended(&mut self) {
        let ids = self.children.active_ids();
        for id in ids {
            let mut events = self.flush_child_output(&id);
            self.children.mark_unknown(&id);
            if let Some((name, summary)) = self.children.row_text(&id) {
                events.extend(self.translator.subagent_row(&id, &name, &summary));
            }
            self.emit_all(events);
        }
    }

    pub(super) fn announced_child(
        &mut self,
        parent: &SessionId,
        update: SubagentUpdate,
        historical: bool,
    ) {
        let Some(root) = self.session.clone() else {
            debug!("ignored a subagent announcement before the session opened");
            return;
        };
        let Some(announced) = self.children.announce(&root, parent, update, historical) else {
            return;
        };
        self.translator
            .session_titled(&announced.child, announced.title.clone());
        if historical {
            return;
        }
        let mut events = Vec::new();
        if announced.state_changed {
            events.extend(self.flush_child_output(&announced.child));
        }
        if announced.cancelled {
            let withdrawn = self.asks.cancel_child(&announced.child);
            events.extend(
                withdrawn
                    .into_iter()
                    .map(|ask| LiveEvent::Withdrawn(Box::new(ask))),
            );
        }
        events.extend(self.translator.subagent_row(
            &announced.child,
            &announced.name,
            &announced.summary,
        ));
        self.emit_all(events);
    }

    fn flush_child_output(&mut self, child: &SessionId) -> Vec<LiveEvent> {
        let output = {
            let Some(entry) = self.children.child_mut(child) else {
                return Vec::new();
            };
            if !entry.pending_output {
                return Vec::new();
            }
            entry.pending_output = false;
            entry.log.output()
        };
        self.translator.child_output(child, output)
    }

    pub(super) fn child_updated(&mut self, child: &SessionId, update: SessionUpdate) {
        if self.replaying && !self.importing {
            if let SessionUpdate::SubagentUpdate(update) = update {
                self.announced_child(child, update, true);
            }
            return;
        }
        let historical = self.replaying;
        match update {
            SessionUpdate::AgentMessageChunk(chunk) => self.child_message_text(child, &chunk),
            SessionUpdate::ToolCall(call) => self.child_tool_call(child, call),
            SessionUpdate::ToolCallUpdate(update) => self.child_tool_update(child, &update),
            SessionUpdate::SessionMessage(message) => self.child_session_message(child, message),
            SessionUpdate::SessionMessageChunk(chunk) => {
                self.child_session_chunk(child, chunk);
            }
            SessionUpdate::SubagentUpdate(update) => {
                self.announced_child(child, update, historical);
            }
            SessionUpdate::AgentThoughtChunk(_)
            | SessionUpdate::UserMessageChunk(_)
            | SessionUpdate::Plan(_)
            | SessionUpdate::PlanUpdate(_)
            | SessionUpdate::PlanRemoved(_)
            | SessionUpdate::Notice(_)
            | SessionUpdate::CompactionUpdate(_)
            | SessionUpdate::CompactionSummaryChunk(_)
            | SessionUpdate::AvailableCommandsUpdate(_)
            | SessionUpdate::CurrentModeUpdate(_)
            | SessionUpdate::ConfigOptionUpdate(_)
            | SessionUpdate::UsageUpdate(_)
            | SessionUpdate::SessionInfoUpdate(_)
            | SessionUpdate::Unknown => {}
        }
    }

    fn child_message_text(&mut self, child_id: &SessionId, chunk: &ContentChunk) {
        let Some(text) = message_text(&chunk.content) else {
            return;
        };
        let boundary = self.children.child(child_id).is_some_and(|child| {
            chunk.message_id.is_some()
                && child.current_message.as_deref() != chunk.message_id.as_deref()
        });
        if boundary {
            let events = self.flush_child_output(child_id);
            self.emit_all(events);
            let Some(child) = self.children.child_mut(child_id) else {
                return;
            };
            child.current_message.clone_from(&chunk.message_id);
            child.push_line(&text);
            child.pending_output = true;
            return;
        }
        let Some(child) = self.children.child_mut(child_id) else {
            return;
        };
        if chunk.message_id.is_some() && child.current_message.is_none() {
            child.current_message.clone_from(&chunk.message_id);
        }
        child.push_text(&text);
    }

    fn child_tool_call(&mut self, child_id: &SessionId, call: ToolCall) {
        {
            let Some(child) = self.children.child_mut(child_id) else {
                return;
            };
            child.current_message = None;
            child.tools.insert(call.tool_call_id, call.title.clone());
            child.push_line(&call.title);
            child.pending_output = true;
        }
        let events = self.flush_child_output(child_id);
        self.emit_all(events);
    }

    fn child_tool_update(&mut self, child_id: &SessionId, update: &ToolCallUpdate) {
        let Some(title) = update.title.as_deref() else {
            return;
        };
        let changed = self.children.child(child_id).is_some_and(|child| {
            child.tools.get(&update.tool_call_id).map(String::as_str) != Some(title)
        });
        if !changed {
            return;
        }
        {
            let Some(child) = self.children.child_mut(child_id) else {
                return;
            };
            child
                .tools
                .insert(update.tool_call_id.clone(), title.to_owned());
            child.push_line(title);
            child.pending_output = true;
        }
        let events = self.flush_child_output(child_id);
        self.emit_all(events);
    }

    fn child_session_message(&mut self, child_id: &SessionId, message: SessionMessage) {
        let SessionMessage {
            message_id,
            content,
            ..
        } = message;
        let Patch::Set(blocks) = content else {
            return;
        };
        let text = blocks_text(&blocks);
        if text.is_empty() {
            return;
        }
        let key = message_id.0;
        let boundary = self
            .children
            .child(child_id)
            .is_some_and(|child| child.current_message.as_deref() != Some(key.as_str()));
        if boundary {
            let events = self.flush_child_output(child_id);
            self.emit_all(events);
        }
        let Some(child) = self.children.child_mut(child_id) else {
            return;
        };
        if boundary || child.current_message.is_none() {
            child.current_message = Some(key);
            child.push_line(&text);
        } else {
            child.push_text(&text);
        }
        child.pending_output = true;
        let events = self.flush_child_output(child_id);
        self.emit_all(events);
    }

    fn child_session_chunk(&mut self, child_id: &SessionId, chunk: SessionMessageChunk) {
        let Some(text) = message_text(&chunk.content) else {
            return;
        };
        let key = chunk.message_id.0;
        let boundary = self
            .children
            .child(child_id)
            .is_some_and(|child| child.current_message.as_deref() != Some(key.as_str()));
        if boundary {
            let events = self.flush_child_output(child_id);
            self.emit_all(events);
        }
        let Some(child) = self.children.child_mut(child_id) else {
            return;
        };
        if boundary || child.current_message.is_none() {
            child.current_message = Some(key);
            child.push_line(&text);
        } else {
            child.push_text(&text);
        }
    }
}

use agent_client_protocol_schema::v1::{TerminalId, ToolCallContent, ToolCallId, ToolCallStatus};
use krad_domain::{ChatEvent, FileEdit, ToolCall, ToolKind as ShownKind, ToolUseId};

use super::rows::row_id;
use super::{agent_tool_use_id, Translator};
use crate::live::control::LiveEvent;

const WRITE_TITLE: &str = "Write";

const fn is_open(status: ToolCallStatus) -> bool {
    matches!(status, ToolCallStatus::Pending | ToolCallStatus::InProgress)
}

impl Translator {
    pub(in crate::harness::acp::chat) fn written(&mut self, edit: FileEdit) -> Vec<LiveEvent> {
        let mut events = self.thought_ended();
        let mut open = self.tools.iter().filter(|(_, state)| is_open(state.status));
        let only = match (open.next(), open.next()) {
            (Some((id, _)), None) => Some(id.clone()),
            _ => None,
        };
        let Some(id) = only else {
            events.push(Self::standalone_write(edit));
            return events;
        };
        let Some(state) = self.tools.get_mut(&id) else {
            return events;
        };
        match state.edits.iter_mut().find(|shown| shown.path == edit.path) {
            Some(shown) => shown.clone_from(&edit),
            None => state.edits.push(edit.clone()),
        }
        if !state.shown {
            events.extend(self.shown(&id));
            return events;
        }
        events.push(LiveEvent::Chat(ChatEvent::Edited {
            tool: agent_tool_use_id(&id),
            edit,
        }));
        events
    }

    pub(in crate::harness::acp::chat) fn take_terminals(&mut self) -> Vec<(ToolUseId, TerminalId)> {
        std::mem::take(&mut self.watching)
    }

    pub(super) fn watch_terminals(&mut self, id: &ToolCallId, content: &[ToolCallContent]) {
        let Some(state) = self.tools.get_mut(id) else {
            return;
        };
        for content in content {
            let ToolCallContent::Terminal(terminal) = content else {
                continue;
            };
            let terminal_id = &terminal.terminal_id;
            if state.terminals.contains(terminal_id) {
                continue;
            }
            state.terminals.push(terminal_id.clone());
            self.watching
                .push((agent_tool_use_id(id), terminal_id.clone()));
        }
    }

    fn standalone_write(edit: FileEdit) -> LiveEvent {
        let id = row_id("write", &krad_domain::new_uuid());
        LiveEvent::Chat(ChatEvent::Tool(ToolCall {
            id: Some(id),
            name: WRITE_TITLE.to_owned(),
            kind: ShownKind::Edit,
            summary: edit.path.clone(),
            edits: vec![edit],
        }))
    }
}

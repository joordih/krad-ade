mod child;
mod compaction;
mod message;
mod plan;

use krad_domain::{ChatEvent, ToolCall, ToolOutput, ToolUseId};
use std::collections::HashMap;

use crate::acp::chat::output::shown_text_output;
use crate::acp::ids::{CompactionId, MessageId, SessionId};
use crate::acp::update::Notice;
use crate::control::LiveEvent;
use message::MessageState;
use plan::PlanSlot;

const ROW_PREFIX: &str = "krad-acp-";

pub(super) fn row_id(kind: &str, key: &str) -> ToolUseId {
    ToolUseId::from(format!("{ROW_PREFIX}{kind}-{key}").as_str())
}

#[derive(Debug)]
struct RowState {
    call: ToolCall,
    emitted_output: Option<ToolOutput>,
}

#[derive(Debug, Default)]
pub(super) struct Rows {
    states: HashMap<ToolUseId, RowState>,
    compactions: HashMap<CompactionId, compaction::CompactionState>,
    plans: Vec<PlanSlot>,
    messages: HashMap<MessageId, MessageState>,
    root: Option<SessionId>,
    titles: HashMap<SessionId, Option<String>>,
}

impl Rows {
    pub(super) fn new() -> Self {
        Self::default()
    }

    pub(super) fn session_opened(&mut self, root: SessionId) {
        self.root = Some(root);
    }

    pub(super) fn sessions_cleared(&mut self) {
        self.titles.clear();
    }

    pub(super) fn session_titled(&mut self, id: &SessionId, title: Option<String>) {
        self.titles.insert(id.clone(), title);
    }

    pub(super) fn session_label(&self, id: &SessionId) -> String {
        self.titles
            .get(id)
            .and_then(|title| title.as_deref())
            .map(str::trim)
            .filter(|title| !title.is_empty())
            .map_or_else(|| id.0.clone(), str::to_owned)
    }

    fn known_title(&self, id: &SessionId) -> Option<String> {
        if self.root.as_ref() == Some(id) || !self.titles.contains_key(id) {
            return None;
        }
        Some(self.session_label(id))
    }

    fn ensure(&mut self, id: ToolUseId, call: ToolCall) -> Vec<LiveEvent> {
        if let Some(state) = self.states.get_mut(&id) {
            if state.call == call {
                return Vec::new();
            }
            state.call = call.clone();
            vec![LiveEvent::Chat(ChatEvent::ToolUpdated(call))]
        } else {
            self.states.insert(
                id,
                RowState {
                    call: call.clone(),
                    emitted_output: None,
                },
            );
            vec![LiveEvent::Chat(ChatEvent::Tool(call))]
        }
    }

    fn set_output(&mut self, id: &ToolUseId, output: ToolOutput) -> Option<LiveEvent> {
        let state = self.states.get_mut(id)?;
        if state.emitted_output.as_ref() == Some(&output) {
            return None;
        }
        let first_empty =
            state.emitted_output.is_none() && output.text.is_empty() && !output.truncated;
        state.emitted_output = Some(output.clone());
        if first_empty {
            return None;
        }
        Some(LiveEvent::Chat(ChatEvent::ToolOutput {
            tool: id.clone(),
            output,
        }))
    }

    pub(super) fn notice(&mut self, notice: Notice) -> Vec<LiveEvent> {
        let id = row_id("notice", &krad_domain::new_uuid());
        let summary = notice.severity.word().to_owned();
        let call = ToolCall {
            id: Some(id.clone()),
            name: notice.title,
            kind: krad_domain::ToolKind::Other,
            summary,
            edits: Vec::new(),
        };
        let mut events = self.ensure(id.clone(), call);
        let output = notice.description.map_or_default(shown_text_output);
        events.extend(self.set_output(&id, output));
        events
    }
}

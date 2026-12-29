mod child;
mod compaction;
mod message;
mod plan;

use agent_client_protocol_schema::v1::{
    CompactionId, MessageId, Notice, NoticeSeverity, SessionId,
};
use krad_domain::{ChatEvent, ToolCall, ToolOutput, ToolUseId};
use std::collections::HashMap;

use crate::harness::acp::chat::output::shown_text_output;
use crate::live::control::LiveEvent;
use message::MessageState;
use plan::PlanSlot;

pub(super) fn row_id(kind: &str, key: &str) -> ToolUseId {
    ToolUseId::from(format!("{}{kind}-{key}", super::RESERVED_ROW_PREFIX).as_str())
}

const fn severity_word(severity: &NoticeSeverity) -> &'static str {
    match severity {
        NoticeSeverity::Warning => "Warning",
        NoticeSeverity::Error => "Error",
        _ => "",
    }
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
    reopened: bool,
}

impl Rows {
    pub(super) fn new() -> Self {
        Self::default()
    }

    pub(super) fn session_opened(&mut self, root: SessionId, reopened: bool) -> bool {
        let changed = self.root.as_ref() != Some(&root);
        if changed {
            self.states.clear();
            self.compactions.clear();
            self.plans.clear();
            self.messages.clear();
            self.titles.clear();
        }
        self.root = Some(root);
        self.reopened = reopened;
        changed
    }

    pub(super) fn scoped_row_id(&self, kind: &str, key: &str) -> ToolUseId {
        let scope = self.root.as_ref().map_or("", |root| root.0.as_ref());
        row_id(kind, &format!("{}:{scope}-{key}", scope.len()))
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
            .map_or_else(|| id.0.to_string(), str::to_owned)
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
            if self.reopened {
                vec![LiveEvent::Chat(ChatEvent::ToolUpdated(call))]
            } else {
                vec![LiveEvent::Chat(ChatEvent::Tool(call))]
            }
        }
    }

    fn set_output(
        &mut self,
        id: &ToolUseId,
        output: ToolOutput,
        explicit: bool,
    ) -> Option<LiveEvent> {
        let reopened = self.reopened;
        let state = self.states.get_mut(id)?;
        if state.emitted_output.as_ref() == Some(&output) {
            return None;
        }
        let empty = output.text.is_empty() && !output.truncated;
        if empty && state.emitted_output.is_none() && !(explicit && reopened) {
            return None;
        }
        state.emitted_output = Some(output.clone());
        Some(LiveEvent::Chat(ChatEvent::ToolOutput {
            tool: id.clone(),
            output,
        }))
    }

    pub(super) fn notice(notice: Notice) -> Vec<LiveEvent> {
        let id = row_id("notice", &krad_domain::new_uuid());
        let summary = severity_word(&notice.severity).to_owned();
        let call = ToolCall {
            id: Some(id.clone()),
            name: notice.title,
            kind: krad_domain::ToolKind::Other,
            summary,
            edits: Vec::new(),
        };
        let mut events = vec![LiveEvent::Chat(ChatEvent::Tool(call))];
        if let Some(description) = notice.description {
            let output = shown_text_output(description);
            if !output.text.is_empty() || output.truncated {
                events.push(LiveEvent::Chat(ChatEvent::ToolOutput { tool: id, output }));
            }
        }
        events
    }
}

use agent_client_protocol_schema::v1::{
    CompactionId, CompactionStatus, CompactionSummaryChunk, CompactionUpdate,
};
use agent_client_protocol_schema::MaybeUndefined;
use krad_domain::{ToolCall, ToolKind as ShownKind, ToolOutput};

use super::Rows;
use crate::harness::acp::chat::output::{shown_text_output, BoundedText};
use crate::harness::acp::chat::translate::text::message_text;
use crate::live::control::LiveEvent;

const COMPACTING: &str = "Compacting context";
const COMPACTED: &str = "Context compacted";
const COMPACTION_FAILED: &str = "Context compaction failed";
const COMPACTION_CANCELLED: &str = "Context compaction cancelled";
const COMPACTION: &str = "Context compaction";

#[derive(Debug)]
pub(super) struct CompactionState {
    status: CompactionStatus,
    summary: BoundedText,
    error: BoundedText,
}

impl CompactionState {
    fn new() -> Self {
        Self {
            status: CompactionStatus::InProgress,
            summary: BoundedText::default(),
            error: BoundedText::default(),
        }
    }

    fn title(&self) -> &'static str {
        match &self.status {
            CompactionStatus::InProgress => COMPACTING,
            CompactionStatus::Completed => COMPACTED,
            CompactionStatus::Failed => COMPACTION_FAILED,
            CompactionStatus::Cancelled => COMPACTION_CANCELLED,
            _ => COMPACTION,
        }
    }

    fn output(&self) -> ToolOutput {
        let summary = self.summary.as_str();
        let error = self.error.as_str();
        let mut text = String::with_capacity(summary.len() + error.len() + 1);
        text.push_str(summary);
        if !error.is_empty() {
            if !summary.is_empty() {
                text.push('\n');
            }
            text.push_str(error);
        }
        if text.is_empty() {
            return ToolOutput::default();
        }
        let mut output = shown_text_output(text);
        output.truncated |= self.summary.is_truncated() || self.error.is_truncated();
        output
    }
}

impl Rows {
    pub(in crate::harness::acp::chat) fn compaction_update(
        &mut self,
        update: CompactionUpdate,
    ) -> Vec<LiveEvent> {
        let state = self
            .compactions
            .entry(update.compaction_id.clone())
            .or_insert_with(CompactionState::new);
        state.status = update.status;
        let explicit = !update.summary.is_undefined() || !update.error.is_undefined();
        match update.summary {
            MaybeUndefined::Undefined => {}
            MaybeUndefined::Null => state.summary.clear(),
            MaybeUndefined::Value(blocks) => {
                state.summary.clear();
                for block in &blocks {
                    if let Some(piece) = message_text(block) {
                        state.summary.push(&piece);
                    }
                }
            }
        }
        match update.error {
            MaybeUndefined::Undefined => {}
            MaybeUndefined::Null => state.error.clear(),
            MaybeUndefined::Value(error) => {
                state.error.clear();
                state.error.push(&error);
            }
        }
        self.show_compaction(&update.compaction_id, explicit)
    }

    pub(in crate::harness::acp::chat) fn compaction_chunk(
        &mut self,
        chunk: &CompactionSummaryChunk,
    ) -> Vec<LiveEvent> {
        let state = self
            .compactions
            .entry(chunk.compaction_id.clone())
            .or_insert_with(CompactionState::new);
        let explicit = if let Some(piece) = message_text(&chunk.content) {
            state.summary.push(&piece);
            true
        } else {
            false
        };
        self.show_compaction(&chunk.compaction_id, explicit)
    }

    fn show_compaction(&mut self, id: &CompactionId, explicit: bool) -> Vec<LiveEvent> {
        let Some(state) = self.compactions.get(id) else {
            return Vec::new();
        };
        let name = state.title().to_owned();
        let output = state.output();
        let row = self.scoped_row_id("compaction", &id.0);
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
}

use krad_domain::{ToolCall, ToolKind as ShownKind, ToolOutput};

use super::{row_id, Rows};
use crate::acp::chat::output::shown_text_output;
use crate::acp::chat::translate::text::blocks_text;
use crate::acp::content::ContentBlock;
use crate::acp::ids::CompactionId;
use crate::acp::update::{CompactionStatus, CompactionSummaryChunk, CompactionUpdate, Patch};
use crate::control::LiveEvent;

const COMPACTING: &str = "Compacting context";
const COMPACTED: &str = "Context compacted";
const COMPACTION_FAILED: &str = "Context compaction failed";
const COMPACTION_CANCELLED: &str = "Context compaction cancelled";
const COMPACTION: &str = "Context compaction";

#[derive(Debug)]
pub(super) struct CompactionState {
    status: CompactionStatus,
    summary: Vec<ContentBlock>,
    error: Option<String>,
}

impl CompactionState {
    fn new() -> Self {
        Self {
            status: CompactionStatus::InProgress,
            summary: Vec::new(),
            error: None,
        }
    }

    fn title(&self) -> &'static str {
        match &self.status {
            CompactionStatus::InProgress => COMPACTING,
            CompactionStatus::Completed => COMPACTED,
            CompactionStatus::Failed => COMPACTION_FAILED,
            CompactionStatus::Cancelled => COMPACTION_CANCELLED,
            CompactionStatus::Other(_) => COMPACTION,
        }
    }

    fn output(&self) -> ToolOutput {
        let mut text = blocks_text(&self.summary);
        if let Some(error) = self.error.as_deref().filter(|error| !error.is_empty()) {
            if !text.is_empty() {
                text.push('\n');
            }
            text.push_str(error);
        }
        if text.is_empty() {
            ToolOutput::default()
        } else {
            shown_text_output(text)
        }
    }
}

impl Rows {
    pub(in crate::acp::chat) fn compaction_update(
        &mut self,
        update: CompactionUpdate,
    ) -> Vec<LiveEvent> {
        let state = self
            .compactions
            .entry(update.compaction_id.clone())
            .or_insert_with(CompactionState::new);
        state.status = update.status;
        match update.summary {
            Patch::Unchanged => {}
            Patch::Cleared => state.summary.clear(),
            Patch::Set(blocks) => {
                if blocks.is_empty() {
                    state.summary.clear();
                } else {
                    state.summary = blocks;
                }
            }
        }
        match update.error {
            Patch::Unchanged => {}
            Patch::Cleared => state.error = None,
            Patch::Set(error) => state.error = Some(error),
        }
        self.show_compaction(&update.compaction_id)
    }

    pub(in crate::acp::chat) fn compaction_chunk(
        &mut self,
        chunk: CompactionSummaryChunk,
    ) -> Vec<LiveEvent> {
        let state = self
            .compactions
            .entry(chunk.compaction_id.clone())
            .or_insert_with(CompactionState::new);
        state.summary.push(chunk.content);
        self.show_compaction(&chunk.compaction_id)
    }

    fn show_compaction(&mut self, id: &CompactionId) -> Vec<LiveEvent> {
        let Some(state) = self.compactions.get(id) else {
            return Vec::new();
        };
        let name = state.title().to_owned();
        let output = state.output();
        let row = row_id("compaction", &id.0);
        let call = ToolCall {
            id: Some(row.clone()),
            name,
            kind: ShownKind::Other,
            summary: String::new(),
            edits: Vec::new(),
        };
        let mut events = self.ensure(row.clone(), call);
        events.extend(self.set_output(&row, output));
        events
    }
}

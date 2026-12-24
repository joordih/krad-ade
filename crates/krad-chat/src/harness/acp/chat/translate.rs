mod client_side;
mod rows;
pub(crate) mod text;

use agent_client_protocol_schema::v1::{
    AvailableCommand, ContentBlock, Cost, Diff, Plan, PlanEntryStatus, SessionId, SessionUpdate,
    TerminalId, ToolCall as AgentToolCall, ToolCallContent, ToolCallId, ToolCallStatus,
    ToolCallUpdate, ToolKind, UsageUpdate,
};
use krad_domain::{
    line_diff, AgentTool, ChatEvent, Checklist, ChecklistItem, ChecklistStatus, FileEdit,
    ReportedUsage, ToolCall, ToolKind as ShownKind, ToolOutput, ToolUseId, UsageReport, UsdCost,
};
use serde_json::Value;
use std::collections::HashMap;
use std::mem;

use self::rows::Rows;
use self::text::{content_text, message_text};
use super::output::shown_text_output;
use crate::content::agent_call::{agent_tool_kind, agent_tool_summary, agent_tool_titled};
use crate::harness::acp::paths::AgentPaths;
use crate::harness::claude::parse::tool_summary;
use crate::live::control::{Catalog, CommandOffer, LiveEvent};

pub(super) const RESERVED_ROW_PREFIX: &str = "krad-acp-";
const ESCAPED_AGENT_PREFIX: &str = "krad-acp-agent-";
const DOLLARS: &str = "USD";
const LINK_ROW_NAME: &str = "Link";
const LINK_ROW_SUMMARY: &str = "Finished";

pub(super) fn agent_tool_use_id(id: &ToolCallId) -> ToolUseId {
    let raw = id.0.as_ref();
    if raw.starts_with(RESERVED_ROW_PREFIX) {
        ToolUseId::from(format!("{ESCAPED_AGENT_PREFIX}{raw}").as_str())
    } else {
        ToolUseId::from(raw)
    }
}

fn usage_spent(usage: &UsageUpdate) -> Option<LiveEvent> {
    let cost = usage.cost.as_ref().and_then(dollars)?;
    Some(LiveEvent::Spent(UsageReport::RunningTotal(ReportedUsage {
        cost: Some(cost),
        ..ReportedUsage::default()
    })))
}

fn dollars(cost: &Cost) -> Option<UsdCost> {
    (cost.currency == DOLLARS)
        .then(|| UsdCost::try_from(cost.amount).ok())
        .flatten()
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct ToolState {
    title: String,
    kind: ToolKind,
    status: ToolCallStatus,
    summary: String,
    edits: Vec<FileEdit>,
    shown: bool,
    terminals: Vec<TerminalId>,
    output: Option<ToolOutput>,
    emitted_output: Option<ToolOutput>,
}

impl ToolState {
    fn worth_showing(&self) -> bool {
        self.status != ToolCallStatus::Pending || !self.summary.is_empty() || !self.edits.is_empty()
    }
}

#[derive(Debug)]
pub(super) struct Translator {
    paths: AgentPaths,
    thought: String,
    tools: HashMap<ToolCallId, ToolState>,
    rows: Rows,
    catalog: Catalog,
    watching: Vec<(ToolUseId, TerminalId)>,
    reports_cost: bool,
}

const fn shown_kind(kind: ToolKind) -> ShownKind {
    match kind {
        ToolKind::Read => ShownKind::Read,
        ToolKind::Edit | ToolKind::Delete | ToolKind::Move => ShownKind::Edit,
        ToolKind::Search => ShownKind::Search,
        ToolKind::Execute => ShownKind::Shell,
        ToolKind::Fetch => ShownKind::Fetch,
        _ => ShownKind::Other,
    }
}

const fn checklist_status(status: &PlanEntryStatus) -> ChecklistStatus {
    match status {
        PlanEntryStatus::InProgress => ChecklistStatus::InProgress,
        PlanEntryStatus::Completed => ChecklistStatus::Done,
        _ => ChecklistStatus::Pending,
    }
}

fn checklist(plan: Plan) -> Checklist {
    plan.entries
        .into_iter()
        .map(|entry| ChecklistItem {
            text: entry.content,
            status: checklist_status(&entry.status),
        })
        .collect()
}

fn diff_edit(diff: &Diff, paths: &AgentPaths) -> FileEdit {
    FileEdit {
        path: paths.shown(&diff.path),
        lines: line_diff(diff.old_text.as_deref().unwrap_or_default(), &diff.new_text),
    }
}

fn diff_edits(content: &[ToolCallContent], paths: &AgentPaths) -> Vec<FileEdit> {
    content
        .iter()
        .filter_map(|content| match content {
            ToolCallContent::Diff(diff) => Some(diff_edit(diff, paths)),
            _ => None,
        })
        .collect()
}

fn changed_edits(before: &ToolCall, after: &ToolCall) -> Option<Vec<FileEdit>> {
    let same_row =
        before.name == after.name && before.kind == after.kind && before.summary == after.summary;
    let keeps_paths = before
        .edits
        .iter()
        .all(|kept| after.edits.iter().any(|edit| edit.path == kept.path));
    (same_row && keeps_paths).then(|| {
        after
            .edits
            .iter()
            .filter(|edit| !before.edits.contains(edit))
            .cloned()
            .collect()
    })
}

fn command_offer(command: AvailableCommand) -> CommandOffer {
    CommandOffer {
        name: command.name,
        description: command.description,
    }
}

impl Translator {
    pub(super) fn new(paths: AgentPaths) -> Self {
        Self {
            paths,
            thought: String::new(),
            tools: HashMap::new(),
            rows: Rows::new(),
            catalog: Catalog::default(),
            watching: Vec::new(),
            reports_cost: false,
        }
    }

    pub(super) const fn catalog(&self) -> &Catalog {
        &self.catalog
    }

    pub(super) const fn reports_cost(&self) -> bool {
        self.reports_cost
    }

    pub(super) fn session_opened(&mut self, id: SessionId, reopened: bool) -> bool {
        let changed = self.rows.session_opened(id, reopened);
        if changed {
            self.tools.clear();
            self.watching.clear();
            self.thought.clear();
        }
        changed
    }

    pub(super) fn sessions_cleared(&mut self) {
        self.rows.sessions_cleared();
    }

    pub(super) fn session_titled(&mut self, id: &SessionId, title: Option<String>) {
        self.rows.session_titled(id, title);
    }

    pub(super) fn subagent_row(
        &mut self,
        child: &SessionId,
        name: &str,
        summary: &str,
    ) -> Vec<LiveEvent> {
        self.rows.subagent_row(child, name, summary)
    }

    pub(super) fn child_output(&mut self, child: &SessionId, output: ToolOutput) -> Vec<LiveEvent> {
        self.rows.child_output(child, output)
    }

    pub(super) fn asked_child_tool(&self, update: &ToolCallUpdate, label: &str) -> ToolCall {
        let mut state = ToolState::default();
        apply_update(&mut state, update, &self.paths);
        let mut call = tool_call(&update.tool_call_id, &state);
        call.name = if call.name.trim().is_empty() {
            label.to_owned()
        } else {
            format!("{label}: {}", call.name)
        };
        call
    }

    pub(super) fn translate(&mut self, update: SessionUpdate) -> Vec<LiveEvent> {
        if let SessionUpdate::AgentThoughtChunk(chunk) = &update {
            if let ContentBlock::Text(text) = &chunk.content {
                self.thought.push_str(&text.text);
            }
            return Vec::new();
        }
        let mut events = self.thought_ended();
        match update {
            SessionUpdate::AgentMessageChunk(chunk) => {
                if let Some(text) = message_text(&chunk.content) {
                    events.push(LiveEvent::Chat(ChatEvent::TextDelta(text)));
                }
            }
            SessionUpdate::ToolCall(call) => events.extend(self.called(call)),
            SessionUpdate::ToolCallUpdate(update) => events.extend(self.updated(&update)),
            SessionUpdate::Plan(plan) => {
                events.push(LiveEvent::Chat(ChatEvent::Checklist(checklist(plan))));
            }
            SessionUpdate::PlanUpdate(update) => {
                events.extend(self.rows.plan_update(update, &self.paths));
            }
            SessionUpdate::PlanRemoved(removed) => {
                events.extend(self.rows.plan_removed(&removed, &self.paths));
            }
            SessionUpdate::Notice(notice) => {
                events.extend(Rows::notice(notice));
            }
            SessionUpdate::CompactionUpdate(update) => {
                events.extend(self.rows.compaction_update(update));
            }
            SessionUpdate::CompactionSummaryChunk(chunk) => {
                events.extend(self.rows.compaction_chunk(&chunk));
            }
            SessionUpdate::SessionMessage(message) => {
                events.extend(self.rows.session_message(message));
            }
            SessionUpdate::SessionMessageChunk(chunk) => {
                events.extend(self.rows.session_message_chunk(&chunk));
            }
            SessionUpdate::AvailableCommandsUpdate(update) => {
                self.catalog.commands = update
                    .available_commands
                    .into_iter()
                    .map(command_offer)
                    .collect();
                events.push(LiveEvent::Ready(self.catalog.clone()));
            }
            SessionUpdate::UsageUpdate(usage) => {
                events.extend([
                    LiveEvent::Chat(ChatEvent::ContextTokens(usage.used)),
                    LiveEvent::Chat(ChatEvent::ContextWindow(usage.size)),
                ]);
                let spent = usage_spent(&usage);
                self.reports_cost |= spent.is_some();
                events.extend(spent);
            }
            _ => {}
        }
        events
    }

    pub(super) fn turn_ended(&mut self) -> Vec<LiveEvent> {
        let mut events = self.thought_ended();
        let unshown: Vec<ToolCallId> = self
            .tools
            .iter()
            .filter(|(_, state)| !state.shown)
            .map(|(id, _)| id.clone())
            .collect();
        events.extend(unshown.iter().flat_map(|id| self.shown(id)));
        self.tools.clear();
        events
    }

    pub(super) fn link_completed() -> LiveEvent {
        let id = rows::row_id("link", &krad_domain::new_uuid());
        LiveEvent::Chat(ChatEvent::Tool(ToolCall {
            id: Some(id),
            name: LINK_ROW_NAME.to_owned(),
            kind: ShownKind::Other,
            summary: LINK_ROW_SUMMARY.to_owned(),
            edits: Vec::new(),
        }))
    }

    pub(super) fn asked_tool(&mut self, update: &ToolCallUpdate) -> ToolCall {
        let state = self.merged(update);
        tool_call(&update.tool_call_id, state)
    }

    fn thought_ended(&mut self) -> Vec<LiveEvent> {
        let thought = mem::take(&mut self.thought);
        let thought = thought.trim();
        if thought.is_empty() {
            return Vec::new();
        }
        vec![LiveEvent::Chat(ChatEvent::Thinking(thought.to_owned()))]
    }

    fn called(&mut self, call: AgentToolCall) -> Vec<LiveEvent> {
        let summary = call.locations.first().map_or_else(
            || input_summary(&call.title, call.raw_input.as_ref()),
            |location| self.paths.shown(&location.path),
        );
        let id = call.tool_call_id;
        let content_output =
            content_text(&call.content, &|session| self.rows.session_label(session))
                .map(shown_text_output);
        let state = ToolState {
            title: call.title,
            kind: call.kind,
            status: call.status,
            summary,
            edits: diff_edits(&call.content, &self.paths),
            shown: false,
            terminals: Vec::new(),
            output: None,
            emitted_output: None,
        };
        self.tools.insert(id.clone(), state);
        self.watch_terminals(&id, &call.content);
        if let Some(state) = self.tools.get_mut(&id) {
            if state.terminals.is_empty() {
                state.output = content_output;
            }
        }
        let worth_showing = self.tools.get(&id).is_some_and(ToolState::worth_showing);
        if !worth_showing {
            return Vec::new();
        }
        self.shown(&id)
    }

    fn updated(&mut self, update: &ToolCallUpdate) -> Vec<LiveEvent> {
        let id = &update.tool_call_id;
        let before = self.tools.get(id).map(|state| tool_call(id, state));
        let (shown, worth_showing, after) = {
            let state = self.merged(update);
            (state.shown, state.worth_showing(), tool_call(id, state))
        };
        let Some(before) = before.filter(|_| shown) else {
            if !worth_showing {
                return Vec::new();
            }
            return self.shown(id);
        };
        let mut events = Vec::new();
        if before != after {
            let tool = agent_tool_use_id(id);
            match changed_edits(&before, &after) {
                Some(edits) => events.extend(edits.into_iter().map(|edit| {
                    LiveEvent::Chat(ChatEvent::Edited {
                        tool: tool.clone(),
                        edit,
                    })
                })),
                None => events.push(LiveEvent::Chat(ChatEvent::ToolUpdated(after))),
            }
        }
        events.extend(self.output_event(id));
        events
    }

    fn merged(&mut self, update: &ToolCallUpdate) -> &ToolState {
        let paths = &self.paths;
        let content_output = update.fields.content.as_ref().map(|content| {
            content_text(content, &|session| self.rows.session_label(session))
                .map(shown_text_output)
        });
        {
            let state = self.tools.entry(update.tool_call_id.clone()).or_default();
            apply_update(state, update, paths);
        }
        if let Some(content) = &update.fields.content {
            self.watch_terminals(&update.tool_call_id, content);
            let output = content_output.flatten();
            if let Some(state) = self.tools.get_mut(&update.tool_call_id) {
                state.output = if state.terminals.is_empty() {
                    output
                } else {
                    None
                };
            }
        }
        self.tools.entry(update.tool_call_id.clone()).or_default()
    }

    fn shown(&mut self, id: &ToolCallId) -> Vec<LiveEvent> {
        let Some(state) = self.tools.get_mut(id) else {
            return Vec::new();
        };
        state.shown = true;
        let call = tool_call(id, state);
        let mut events = vec![LiveEvent::Chat(ChatEvent::Tool(call))];
        events.extend(self.output_event(id));
        events
    }

    fn output_event(&mut self, id: &ToolCallId) -> Option<LiveEvent> {
        let state = self.tools.get_mut(id)?;
        if !state.shown || !state.terminals.is_empty() {
            return None;
        }
        if state.output.is_none() && state.emitted_output.is_none() {
            return None;
        }
        let output = state.output.clone().unwrap_or_default();
        if state.emitted_output.as_ref() == Some(&output) {
            return None;
        }
        state.emitted_output = Some(output.clone());
        Some(LiveEvent::Chat(ChatEvent::ToolOutput {
            tool: agent_tool_use_id(id),
            output,
        }))
    }
}

fn apply_update(state: &mut ToolState, update: &ToolCallUpdate, paths: &AgentPaths) {
    if let Some(title) = &update.fields.title {
        state.title.clone_from(title);
    }
    if let Some(kind) = update.fields.kind {
        state.kind = kind;
    }
    if let Some(status) = update.fields.status {
        state.status = status;
    }
    if let Some(location) = update
        .fields
        .locations
        .as_ref()
        .and_then(|locations| locations.first())
    {
        state.summary = paths.shown(&location.path);
    } else if state.summary.is_empty() {
        state.summary = input_summary(&state.title, update.fields.raw_input.as_ref());
    }
    if let Some(content) = &update.fields.content {
        let edits = diff_edits(content, paths);
        if !edits.is_empty() {
            state.edits = edits;
        }
    }
}

fn shown_summary(state: &ToolState) -> String {
    let named_by_title = shown_kind(state.kind) == ShownKind::Other;
    if state.summary.is_empty() && !named_by_title {
        return state.title.clone();
    }
    state.summary.clone()
}

fn input_summary(title: &str, input: Option<&Value>) -> String {
    agent_tool_titled(title).map_or_else(
        || tool_summary(input),
        |tool| agent_tool_summary(tool, input),
    )
}

fn tool_call(id: &ToolCallId, state: &ToolState) -> ToolCall {
    let kind = shown_kind(state.kind);
    let agent_tool = agent_tool_titled(&state.title).filter(|_| kind == ShownKind::Other);
    ToolCall {
        id: Some(agent_tool_use_id(id)),
        name: agent_tool.map_or_else(|| state.title.clone(), AgentTool::mcp_name),
        kind: agent_tool.map_or(kind, agent_tool_kind),
        summary: shown_summary(state),
        edits: state.edits.clone(),
    }
}

#[cfg(test)]
mod tests;

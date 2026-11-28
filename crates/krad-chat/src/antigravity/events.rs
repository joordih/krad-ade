use krad_domain::{
    ChatEvent, Checklist, ChecklistItem, ChecklistStatus, ResumeId, ToolCall, ToolKind, ToolOutput,
    ToolUseId,
};
use serde::Deserialize;
use serde_json::{Map, Value};
use std::collections::HashSet;

use crate::control::LiveEvent;

const TOOL_ID_PREFIX: &str = "agy-step-";
const UNKNOWN_FAILURE: &str = "agy could not finish the turn";
const ERROR_MESSAGE_KEY: &str = "message";
const EXIT_CODE_LEAD: &str = "Command exited with code ";
const SUMMARY_KEYS: [&str; 12] = [
    "Path",
    "AbsolutePath",
    "TargetFile",
    "File",
    "DirectoryPath",
    "SearchPath",
    "CommandLine",
    "Query",
    "Pattern",
    "Url",
    "Role",
    "Prompt",
];
const CHECKLIST_TOOL: &str = "update_steps";
const CHECKLIST_KEY: &str = "steps";
const TOOL_KINDS: [(&str, ToolKind); 18] = [
    ("read_file", ToolKind::Read),
    ("view_file", ToolKind::Read),
    ("list_dir", ToolKind::Read),
    ("write_file", ToolKind::Edit),
    ("write_to_file", ToolKind::Edit),
    ("replace_file_content", ToolKind::Edit),
    ("multi_replace_file_content", ToolKind::Edit),
    ("sed_file", ToolKind::Edit),
    ("notebook_edit", ToolKind::Edit),
    ("run_command", ToolKind::Shell),
    ("send_command_input", ToolKind::Shell),
    ("grep_search", ToolKind::Search),
    ("find_by_name", ToolKind::Search),
    ("search_web", ToolKind::Fetch),
    ("read_url_content", ToolKind::Fetch),
    ("invoke_subagent", ToolKind::Subagent),
    ("ask_question", ToolKind::Question),
    (CHECKLIST_TOOL, ToolKind::Checklist),
];

#[derive(Debug, Deserialize)]
#[serde(tag = "event", rename_all = "snake_case")]
pub(super) enum Line {
    Init {
        conversation_id: String,
        init: Init,
    },
    StepUpdate {
        step_update: Step,
    },
    Result {
        result: Outcome,
    },
    #[serde(other)]
    Other,
}

#[derive(Debug, Deserialize)]
pub(super) struct Init {
    model: Option<String>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
enum StepState {
    Active,
    Done,
    #[default]
    #[serde(other)]
    Other,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
enum StepType {
    AgentResponse,
    Tool,
    Subagent,
    #[default]
    #[serde(other)]
    Other,
}

#[derive(Debug, Default, Deserialize)]
pub(super) struct Step {
    #[serde(rename = "step_index")]
    index: u64,
    #[serde(default)]
    state: StepState,
    #[serde(default, rename = "step_type")]
    kind: StepType,
    tool_name: Option<String>,
    text_delta: Option<String>,
    usage: Option<Usage>,
    tool_info: Option<ToolInfo>,
    subagent_info: Option<SubagentInfo>,
}

#[derive(Debug, Default, Deserialize)]
struct SubagentInfo {
    #[serde(default)]
    subagents: Vec<SubagentStarted>,
}

#[derive(Debug, Deserialize)]
struct SubagentStarted {
    role: Option<String>,
    initial_prompt: Option<String>,
}

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(rename_all = "snake_case")]
enum StepStatus {
    Pending,
    InProgress,
    Done,
}

impl From<StepStatus> for ChecklistStatus {
    fn from(status: StepStatus) -> Self {
        match status {
            StepStatus::Pending => Self::Pending,
            StepStatus::InProgress => Self::InProgress,
            StepStatus::Done => Self::Done,
        }
    }
}

#[derive(Debug, Deserialize)]
struct PlannedStep {
    title: String,
    status: StepStatus,
}

pub(super) fn checklist_of(name: &str, parameters: &Map<String, Value>) -> Option<Checklist> {
    if name != CHECKLIST_TOOL {
        return None;
    }
    let steps = parameters.get(CHECKLIST_KEY)?;
    let planned: Vec<PlannedStep> = serde_json::from_value(steps.clone()).ok()?;
    Some(Checklist {
        items: planned
            .into_iter()
            .map(|step| ChecklistItem {
                text: step.title,
                status: step.status.into(),
            })
            .collect(),
    })
}

#[derive(Clone, Copy, Debug, Default, Deserialize)]
struct Usage {
    #[serde(default)]
    input_tokens: u64,
    #[serde(default)]
    cache_read_tokens: u64,
}

impl Usage {
    const fn context(self) -> u64 {
        self.input_tokens + self.cache_read_tokens
    }
}

#[derive(Debug, Default, Deserialize)]
struct ToolInfo {
    name: Option<String>,
    #[serde(default)]
    parameters: Map<String, Value>,
    output: Option<String>,
    error: Option<ToolError>,
}

#[derive(Debug, Deserialize)]
struct ToolError {
    message: Option<String>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
enum Status {
    Success,
    Canceled,
    Interrupted,
    Waiting,
    Running,
    #[default]
    #[serde(other)]
    Failed,
}

#[derive(Debug, Deserialize)]
pub(super) struct Outcome {
    #[serde(default)]
    status: Status,
    error: Option<Value>,
}

impl Outcome {
    fn failure(&self) -> String {
        match &self.error {
            Some(Value::String(message)) if !message.trim().is_empty() => message.clone(),
            Some(Value::Object(error)) => error
                .get(ERROR_MESSAGE_KEY)
                .and_then(Value::as_str)
                .unwrap_or(UNKNOWN_FAILURE)
                .to_owned(),
            _ => UNKNOWN_FAILURE.to_owned(),
        }
    }
}

pub(super) fn tool_kind(name: &str) -> ToolKind {
    TOOL_KINDS
        .iter()
        .find(|(tool, _)| *tool == name)
        .map_or(ToolKind::Other, |(_, kind)| *kind)
}

pub(super) fn tool_summary(parameters: &Map<String, Value>) -> String {
    SUMMARY_KEYS
        .iter()
        .find_map(|key| parameters.get(*key).and_then(Value::as_str))
        .unwrap_or_default()
        .to_owned()
}

pub(super) fn exit_code(output: &str) -> Option<u32> {
    let (_, after) = output.split_once(EXIT_CODE_LEAD)?;
    let digits: String = after.chars().take_while(char::is_ascii_digit).collect();
    digits.parse().ok()
}

pub(super) fn tool_id(step: u64) -> ToolUseId {
    ToolUseId::from(format!("{TOOL_ID_PREFIX}{step}").as_str())
}

#[derive(Debug, Default)]
pub(super) struct Translator {
    conversation: Option<String>,
    shown_tools: HashSet<u64>,
}

impl Translator {
    pub(super) fn new(conversation: Option<String>) -> Self {
        Self {
            conversation,
            shown_tools: HashSet::new(),
        }
    }

    pub(super) fn conversation(&self) -> Option<&str> {
        self.conversation.as_deref()
    }

    pub(super) fn translate(&mut self, line: Line) -> Vec<LiveEvent> {
        match line {
            Line::Init {
                conversation_id,
                init,
            } => self.opened(conversation_id, init),
            Line::StepUpdate { step_update } => self.stepped(step_update),
            Line::Result { result } => match result.status {
                Status::Success | Status::Canceled | Status::Interrupted => {
                    vec![LiveEvent::Chat(ChatEvent::Done)]
                }
                Status::Waiting | Status::Running => Vec::new(),
                Status::Failed => vec![LiveEvent::Chat(ChatEvent::Error(result.failure()))],
            },
            Line::Other => Vec::new(),
        }
    }

    fn opened(&mut self, conversation: String, init: Init) -> Vec<LiveEvent> {
        let mut events = Vec::new();
        if self.conversation.as_deref() != Some(conversation.as_str()) {
            if let Ok(resume) = ResumeId::try_from(conversation.clone()) {
                events.push(ChatEvent::Session(resume));
            }
            self.conversation = Some(conversation);
        }
        events.extend(init.model.map(ChatEvent::Model));
        events.into_iter().map(LiveEvent::Chat).collect()
    }

    fn stepped(&mut self, step: Step) -> Vec<LiveEvent> {
        let mut events = Vec::new();
        match step.kind {
            StepType::AgentResponse => {
                events.extend(
                    step.text_delta
                        .filter(|text| !text.is_empty())
                        .map(ChatEvent::TextDelta),
                );
            }
            StepType::Tool => events.extend(self.tool(&step)),
            StepType::Subagent => events.extend(self.subagent(&step)),
            StepType::Other => {}
        }
        if step.state == StepState::Done {
            events.extend(
                step.usage
                    .map(|usage| ChatEvent::ContextTokens(usage.context())),
            );
        }
        events.into_iter().map(LiveEvent::Chat).collect()
    }

    fn subagent(&mut self, step: &Step) -> Option<ChatEvent> {
        if !self.shown_tools.insert(step.index) {
            return None;
        }
        let started = step
            .subagent_info
            .as_ref()
            .and_then(|info| info.subagents.first());
        let summary = started
            .and_then(|started| {
                started
                    .role
                    .clone()
                    .or_else(|| started.initial_prompt.clone())
            })
            .unwrap_or_default();
        Some(ChatEvent::Tool(ToolCall {
            id: Some(tool_id(step.index)),
            name: step.tool_name.clone().unwrap_or_default(),
            kind: ToolKind::Subagent,
            summary,
            edits: Vec::new(),
        }))
    }

    fn tool(&mut self, step: &Step) -> Vec<ChatEvent> {
        let info = step.tool_info.as_ref();
        let name = info
            .and_then(|info| info.name.clone())
            .or_else(|| step.tool_name.clone())
            .unwrap_or_default();
        let id = tool_id(step.index);
        let call = ToolCall {
            id: Some(id.clone()),
            kind: tool_kind(&name),
            summary: info.map_or_default(|info| tool_summary(&info.parameters)),
            name,
            edits: Vec::new(),
        };
        let checklist = info.and_then(|info| checklist_of(&call.name, &info.parameters));
        let mut events = Vec::new();
        if self.shown_tools.insert(step.index) {
            events.push(ChatEvent::Tool(call));
            events.extend(checklist.map(ChatEvent::Checklist));
        }
        if step.state != StepState::Done {
            return events;
        }
        let failure = info.and_then(|info| info.error.as_ref()).map(|error| {
            error
                .message
                .clone()
                .unwrap_or_else(|| UNKNOWN_FAILURE.to_owned())
        });
        let text = failure.or_else(|| info.and_then(|info| info.output.clone()));
        events.extend(
            text.filter(|text| !text.is_empty())
                .map(|text| ChatEvent::ToolOutput {
                    tool: id,
                    output: ToolOutput {
                        exit_code: exit_code(&text),
                        text,
                        truncated: false,
                        signal: None,
                    },
                }),
        );
        events
    }
}

#[cfg(test)]
mod tests;

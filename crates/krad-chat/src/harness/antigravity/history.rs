use krad_domain::{
    AgentPreset, AgentState, ChatEntry, ChatEvent, ResumeId, ToolCall, ToolOutput, ToolUseId,
};
use krad_host::HostLink;
use serde::Deserialize;
use serde_json::{Map, Value};
use std::collections::VecDeque;
use std::io;
use std::path::{Path, PathBuf};

use super::steps::{checklist_of, exit_code, tool_id, tool_kind, tool_summary};
use crate::content::instructions::without_instructions;

const GEMINI_DIR: &str = ".gemini";
const CLI_DIR: &str = "antigravity-cli";
const BRAIN_DIR: &str = "brain";
const GENERATED_DIR: &str = ".system_generated";
const LOGS_DIR: &str = "logs";
const TRANSCRIPT_FILE: &str = "transcript.jsonl";
const USER_REQUEST_OPEN: &str = "<USER_REQUEST>";
const USER_REQUEST_CLOSE: &str = "</USER_REQUEST>";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
enum StepKind {
    UserInput,
    PlannerResponse,
    Generic,
    #[default]
    #[serde(other)]
    Other,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
enum StepStatus {
    Error,
    #[default]
    #[serde(other)]
    Other,
}

#[derive(Debug, Deserialize)]
struct Call {
    name: String,
    #[serde(default)]
    args: Map<String, Value>,
}

#[derive(Debug, Deserialize)]
struct Step {
    #[serde(rename = "step_index")]
    index: u64,
    #[serde(default, rename = "type")]
    kind: StepKind,
    #[serde(default)]
    status: StepStatus,
    content: Option<String>,
    error: Option<String>,
    model: Option<String>,
    #[serde(default)]
    input_tokens: u64,
    #[serde(default)]
    cache_read_tokens: u64,
    #[serde(default)]
    tool_calls: Vec<Call>,
}

#[must_use]
pub fn antigravity_transcript_file(home: &Path, conversation: &ResumeId) -> PathBuf {
    home.join(GEMINI_DIR)
        .join(CLI_DIR)
        .join(BRAIN_DIR)
        .join(conversation.as_str())
        .join(GENERATED_DIR)
        .join(LOGS_DIR)
        .join(TRANSCRIPT_FILE)
}

fn user_text(content: &str) -> &str {
    let asked = content
        .split_once(USER_REQUEST_OPEN)
        .and_then(|(_, rest)| rest.split_once(USER_REQUEST_CLOSE))
        .map_or(content, |(asked, _)| asked);
    without_instructions(asked).trim()
}

fn decoded_args(args: Map<String, Value>) -> Map<String, Value> {
    args.into_iter()
        .map(|(key, value)| {
            let decoded = value
                .as_str()
                .and_then(|text| serde_json::from_str::<Value>(text).ok())
                .unwrap_or(value);
            (key, decoded)
        })
        .collect()
}

#[derive(Default)]
struct Reader {
    entries: Vec<ChatEntry>,
    waiting: VecDeque<ToolUseId>,
    model: Option<String>,
}

impl Reader {
    fn event(&mut self, event: ChatEvent) {
        self.entries.push(ChatEntry::Event(event));
    }

    fn read(&mut self, step: Step) {
        match step.kind {
            StepKind::UserInput => {
                self.waiting.clear();
                let text = user_text(step.content.as_deref().unwrap_or_default());
                self.entries.push(ChatEntry::User {
                    text: text.to_owned(),
                    preset: AgentPreset::Antigravity,
                    model: None,
                    images: Vec::new(),
                });
            }
            StepKind::PlannerResponse => self.answered(step),
            StepKind::Generic => self.tool_ran(step),
            StepKind::Other => {}
        }
    }

    fn answered(&mut self, step: Step) {
        if let Some(model) = step
            .model
            .filter(|model| self.model.as_ref() != Some(model))
        {
            self.model = Some(model.clone());
            self.event(ChatEvent::Model(model));
        }
        if let Some(text) = step.content.filter(|text| !text.trim().is_empty()) {
            self.event(ChatEvent::Text(text));
        }
        for (offset, call) in (1..).zip(step.tool_calls) {
            let id = tool_id(step.index + offset);
            let args = decoded_args(call.args);
            let checklist = checklist_of(&call.name, &args);
            self.waiting.push_back(id.clone());
            self.event(ChatEvent::Tool(ToolCall {
                id: Some(id),
                kind: tool_kind(&call.name),
                summary: tool_summary(&args),
                name: call.name,
                edits: Vec::new(),
            }));
            if let Some(checklist) = checklist {
                self.event(ChatEvent::Checklist(checklist));
            }
        }
        let context = step.input_tokens + step.cache_read_tokens;
        if context > 0 {
            self.event(ChatEvent::ContextTokens(context));
        }
    }

    fn tool_ran(&mut self, step: Step) {
        let Some(tool) = self.waiting.pop_front() else {
            return;
        };
        let text = match step.status {
            StepStatus::Error => step.error.or(step.content),
            StepStatus::Other => step.content,
        };
        let Some(text) = text.filter(|text| !text.is_empty()) else {
            return;
        };
        self.event(ChatEvent::ToolOutput {
            tool,
            output: ToolOutput {
                exit_code: exit_code(&text),
                text,
                truncated: false,
                signal: None,
            },
        });
    }
}

pub(super) fn transcript_entries(text: &str) -> Vec<ChatEntry> {
    let mut reader = Reader::default();
    for step in text
        .lines()
        .filter_map(|line| serde_json::from_str::<Step>(line).ok())
    {
        reader.read(step);
    }
    reader.entries
}

pub(super) fn turn_state(text: &str) -> Option<AgentState> {
    let last = text
        .lines()
        .rev()
        .filter_map(|line| serde_json::from_str::<Step>(line).ok())
        .find(|step| step.kind != StepKind::Other)?;
    Some(match last.kind {
        StepKind::PlannerResponse if last.tool_calls.is_empty() => AgentState::WaitingForInput,
        StepKind::UserInput | StepKind::PlannerResponse | StepKind::Generic => AgentState::Working,
        StepKind::Other => return None,
    })
}

/// # Errors
///
/// Returns the I/O error when agy's transcript of the conversation cannot be read.
pub fn antigravity_turn_state(
    host: &HostLink,
    home: &Path,
    conversation: &ResumeId,
) -> io::Result<Option<AgentState>> {
    let file = antigravity_transcript_file(home, conversation);
    let text = host.read_to_string(&file).map_err(io::Error::from)?;
    Ok(turn_state(&text))
}

/// # Errors
///
/// Returns the I/O error when agy's transcript of the conversation cannot be read.
#[tracing::instrument(skip_all)]
pub fn read_antigravity_transcript(
    host: &HostLink,
    home: &Path,
    conversation: &ResumeId,
) -> io::Result<Vec<ChatEntry>> {
    let file = antigravity_transcript_file(home, conversation);
    let text = host.read_to_string(&file).map_err(io::Error::from)?;
    Ok(transcript_entries(&text))
}

#[cfg(test)]
mod tests;

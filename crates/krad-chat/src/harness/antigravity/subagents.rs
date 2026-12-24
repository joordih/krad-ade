use krad_domain::{ChatEntry, ResumeId, ToolUseId};
use krad_host::HostLink;
use serde::Deserialize;
use serde_json::Value;
use std::io;
use std::path::{Path, PathBuf};

use super::history::{antigravity_transcript_file, transcript_entries};
use super::steps::tool_id;
use crate::harness::claude::history::TranscriptChunk;
use crate::harness::claude::subagents::SubagentMeta;

const SUBAGENT_TOOL: &str = "invoke_subagent";
const ROLE_ARG: &str = "Role";
const PROMPT_ARG: &str = "Prompt";
const CREATED_MARK: &str = "Created the following subagent:";
const SENDER_MARK: &str = "sender=";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
enum StepKind {
    PlannerResponse,
    Generic,
    SystemMessage,
    #[default]
    #[serde(other)]
    Other,
}

#[derive(Debug, Deserialize)]
struct Call {
    name: String,
    #[serde(default)]
    args: serde_json::Map<String, Value>,
}

#[derive(Debug, Deserialize)]
struct Step {
    #[serde(rename = "step_index")]
    index: u64,
    #[serde(default, rename = "type")]
    kind: StepKind,
    content: Option<String>,
    #[serde(default)]
    tool_calls: Vec<Call>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Created {
    conversation_id: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AntigravitySubagent {
    pub meta: SubagentMeta,
    pub conversation: ResumeId,
}

struct Asked {
    tool: ToolUseId,
    role: Option<String>,
    task: Option<String>,
}

fn decoded_arg(args: &serde_json::Map<String, Value>, key: &str) -> Option<String> {
    let raw = args.get(key)?.as_str()?;
    Some(serde_json::from_str::<String>(raw).unwrap_or_else(|_| raw.to_owned()))
}

fn created_conversation(content: &str) -> Option<ResumeId> {
    let (_, after) = content.split_once(CREATED_MARK)?;
    let created = serde_json::Deserializer::from_str(after.trim_start())
        .into_iter::<Created>()
        .next()?
        .ok()?;
    ResumeId::try_from(created.conversation_id).ok()
}

fn reported(steps: &[Step], conversation: &ResumeId) -> bool {
    let sender = format!("{SENDER_MARK}{conversation}");
    steps.iter().any(|step| {
        step.kind == StepKind::SystemMessage
            && step
                .content
                .as_deref()
                .is_some_and(|content| content.contains(&sender))
    })
}

pub(super) fn subagents_of(transcript: &str) -> Vec<AntigravitySubagent> {
    let steps: Vec<Step> = transcript
        .lines()
        .filter_map(|line| serde_json::from_str(line).ok())
        .collect();
    let mut asked: Vec<(u64, Asked)> = Vec::new();
    let mut found = Vec::new();
    for step in &steps {
        match step.kind {
            StepKind::PlannerResponse => {
                for (offset, call) in (1..).zip(&step.tool_calls) {
                    if call.name == SUBAGENT_TOOL {
                        let output_step = step.index + offset;
                        asked.push((
                            output_step,
                            Asked {
                                tool: tool_id(output_step),
                                role: decoded_arg(&call.args, ROLE_ARG),
                                task: decoded_arg(&call.args, PROMPT_ARG),
                            },
                        ));
                    }
                }
            }
            StepKind::Generic => {
                let Some(at) = asked.iter().position(|(output, _)| *output == step.index) else {
                    continue;
                };
                let (_, call) = asked.swap_remove(at);
                let Some(conversation) = step.content.as_deref().and_then(created_conversation)
                else {
                    continue;
                };
                found.push(AntigravitySubagent {
                    meta: SubagentMeta {
                        tool_use_id: call.tool,
                        agent_type: call.role,
                        description: call.task,
                        finished: reported(&steps, &conversation),
                    },
                    conversation,
                });
            }
            StepKind::SystemMessage | StepKind::Other => {}
        }
    }
    found
}

/// # Errors
///
/// Returns the I/O error when agy's transcript of the conversation cannot be read.
pub fn antigravity_subagents(
    host: &HostLink,
    home: &Path,
    parent: &ResumeId,
) -> io::Result<Vec<AntigravitySubagent>> {
    let file = antigravity_transcript_file(home, parent);
    let text = host.read_to_string(&file).map_err(io::Error::from)?;
    Ok(subagents_of(&text))
}

#[must_use]
pub fn antigravity_subagent_file(home: &Path, subagent: &AntigravitySubagent) -> PathBuf {
    antigravity_transcript_file(home, &subagent.conversation)
}

/// # Errors
///
/// Returns the I/O error when the subagent's transcript cannot be read.
pub fn read_antigravity_subagent(
    host: &HostLink,
    record: &Path,
    from: u64,
) -> io::Result<TranscriptChunk> {
    let text = host.read_to_string(record).map_err(io::Error::from)?;
    let entries: Vec<ChatEntry> = transcript_entries(&text);
    let seen = usize::try_from(from)
        .unwrap_or(usize::MAX)
        .min(entries.len());
    Ok(TranscriptChunk {
        next: u64::try_from(entries.len()).unwrap_or(u64::MAX),
        entries: entries.into_iter().skip(seen).collect(),
        marks: Vec::new(),
    })
}

#[cfg(test)]
mod tests;

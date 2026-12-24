use agent_client_protocol_schema::v1::{SessionUpdate, ToolCallStatus};
use krad_domain::{AcpModeId, AskAnswer, ChatEvent, PermissionMode, Prompt};
use serde::Deserialize;
use std::path::PathBuf;
use tracing::debug;

use super::{Author, Queued, Worker};
use crate::live::control::LiveEvent;

const PLAN_MODE: &str = "plan";
const ASKING_MODE: &str = "default";
const EDITING_MODE: &str = "accept-edits";
const AUTO_MODE: &str = "auto";
const APPROVED_PROMPT: &str = "The plan is approved. Proceed with it.";
const MAX_PLAN_BYTES: u64 = 256 * 1024;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) enum Planning {
    #[default]
    Idle,
    Proposed(PathBuf),
    Asked,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct ArtifactInput {
    path: PathBuf,
    artifact_metadata: ArtifactMetadata,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct ArtifactMetadata {
    request_feedback: bool,
}

fn proposed_plan(update: &SessionUpdate) -> Option<PathBuf> {
    let (status, input) = match update {
        SessionUpdate::ToolCall(call) => (Some(call.status), &call.raw_input),
        SessionUpdate::ToolCallUpdate(update) => (update.fields.status, &update.fields.raw_input),
        _ => return None,
    };
    if status != Some(ToolCallStatus::Completed) {
        return None;
    }
    let artifact = ArtifactInput::deserialize(input.as_ref()?).ok()?;
    artifact
        .artifact_metadata
        .request_feedback
        .then_some(artifact.path)
}

const fn mode_after(approval: PermissionMode) -> &'static str {
    match approval {
        PermissionMode::AcceptEdits => EDITING_MODE,
        PermissionMode::Auto | PermissionMode::DontAsk | PermissionMode::BypassPermissions => {
            AUTO_MODE
        }
        PermissionMode::Manual | PermissionMode::Plan => ASKING_MODE,
    }
}

impl<S: FnMut(LiveEvent)> Worker<S> {
    pub(super) fn watch_for_plan(&mut self, update: &SessionUpdate) {
        if self.replay.active() || !self.capabilities.agent_meta().is_antigravity() {
            return;
        }
        if let Some(path) = proposed_plan(update) {
            self.planning = Planning::Proposed(path);
        }
    }

    pub(super) fn ask_about_plan(&mut self) -> bool {
        let Planning::Proposed(path) = std::mem::take(&mut self.planning) else {
            return false;
        };
        let planning = self
            .choices
            .modes
            .as_ref()
            .is_some_and(|modes| modes.offer.current.0 == PLAN_MODE);
        if !planning {
            return false;
        }
        let Some(plan) = self.read_plan(&path) else {
            return false;
        };
        self.planning = Planning::Asked;
        let ask = self.asks.plan(plan);
        (self.sink)(LiveEvent::Ask(Box::new(ask)));
        true
    }

    fn read_plan(&self, path: &std::path::Path) -> Option<String> {
        let opened = self.launch.paths.opened(path);
        let bytes = self
            .launch
            .runner
            .link()
            .read(&opened, MAX_PLAN_BYTES)
            .inspect_err(|error| debug!(%error, "the proposed plan cannot be read"))
            .ok()?;
        let plan = String::from_utf8_lossy(&bytes).into_owned();
        (!plan.trim().is_empty()).then_some(plan)
    }

    pub(super) fn plan_answered(&mut self, answer: &AskAnswer) {
        if self.planning != Planning::Asked {
            debug!("an answer came for a plan that is no longer open");
            return;
        }
        self.planning = Planning::Idle;
        let reply = match answer {
            AskAnswer::ApprovePlan { mode } => {
                let mode = AcpModeId(mode_after(*mode).to_owned());
                let changes =
                    self.choose_mode(mode) || self.choose_mode(AcpModeId(ASKING_MODE.to_owned()));
                if changes {
                    self.settling.push(self.pending.last);
                }
                APPROVED_PROMPT
            }
            AskAnswer::Deny { message } => message.trim(),
            AskAnswer::Allow
            | AskAnswer::AllowAlways
            | AskAnswer::Answers(_)
            | AskAnswer::Chosen(_) => "",
        };
        if reply.is_empty() {
            self.emit(ChatEvent::Done);
        } else {
            self.queue.push_front(Queued {
                prompt: Prompt::from(reply),
                author: Author::App,
            });
        }
        self.next_prompt();
    }

    pub(super) fn drop_plan(&mut self) {
        if std::mem::take(&mut self.planning) == Planning::Asked {
            self.emit(ChatEvent::Done);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{json, Value};

    fn update(status: &str, input: &Value) -> SessionUpdate {
        serde_json::from_value(json!({
            "sessionUpdate": "tool_call_update", "toolCallId": "c1", "status": status, "rawInput": input
        }))
        .unwrap_or_else(|error| unreachable!("the update reads: {error}"))
    }

    #[test]
    fn only_a_finished_artifact_that_asks_for_feedback_is_a_plan() {
        let plan = json!({"Path": "/brain/plan.md", "Content": "# Plan", "ArtifactMetadata": {"RequestFeedback": true}});
        let revised = json!({"Path": "/brain/plan.md", "Edits": [], "ArtifactMetadata": {"RequestFeedback": true}});
        let report =
            json!({"Path": "/brain/report.md", "ArtifactMetadata": {"RequestFeedback": false}});
        let path = Some(PathBuf::from("/brain/plan.md"));
        assert_eq!(proposed_plan(&update("completed", &plan)), path);
        assert_eq!(proposed_plan(&update("completed", &revised)), path);
        assert_eq!(proposed_plan(&update("in_progress", &plan)), None);
        assert_eq!(proposed_plan(&update("completed", &report)), None);
        assert_eq!(
            proposed_plan(&update("completed", &json!({"Path": "/w/a.rs"}))),
            None
        );
    }
}

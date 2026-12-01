use krad_domain::{Checklist, ChecklistItem, ChecklistStatus, ToolKind, ToolUseId};
use serde::Deserialize;
use serde_json::{Map, Value};

const TOOL_ID_PREFIX: &str = "agy-step-";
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

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_step_reads_its_kind_summary_exit_code_and_checklist() {
        assert_eq!(tool_kind("run_command"), ToolKind::Shell);
        assert_eq!(tool_kind("brand_new_tool"), ToolKind::Other);
        let parameters = json!({"CommandLine": "cargo test", "Cwd": "/repo"});
        let parameters = parameters.as_object().cloned().unwrap_or_default();
        assert_eq!(tool_summary(&parameters), "cargo test");
        assert_eq!(
            exit_code("output\nCommand exited with code 101\n"),
            Some(101)
        );
        assert_eq!(exit_code("all good"), None);
        let steps = json!({"steps": [{"title": "Build", "status": "done"}]});
        let steps = steps.as_object().cloned().unwrap_or_default();
        assert_eq!(
            checklist_of(CHECKLIST_TOOL, &steps).map(|checklist| checklist.items.len()),
            Some(1)
        );
        assert_eq!(checklist_of("run_command", &steps), None);
    }
}

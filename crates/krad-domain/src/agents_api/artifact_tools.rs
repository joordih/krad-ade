use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::artifacts::ArtifactId;

pub const CREATE_ARTIFACT_TOOL: &str = "create_artifact";
pub const UPDATE_ARTIFACT_TOOL: &str = "update_artifact";
pub const READ_ARTIFACT_TOOL: &str = "read_artifact";

pub const ARTIFACT_TOOLS: [&str; 3] = [
    CREATE_ARTIFACT_TOOL,
    UPDATE_ARTIFACT_TOOL,
    READ_ARTIFACT_TOOL,
];
pub const ARTIFACT_WRITE_TOOLS: [&str; 2] = [CREATE_ARTIFACT_TOOL, UPDATE_ARTIFACT_TOOL];

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct ArtifactWriteResult {
    pub artifact_id: ArtifactId,
    pub version: u64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct ArtifactToolInfo {
    pub name: String,
    pub description: String,
    pub input_schema: Value,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "snake_case")]
pub enum ArtifactToolOutcome {
    #[default]
    Done,
    Failed,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct ArtifactToolAnswer {
    pub text: String,
    pub outcome: ArtifactToolOutcome,
}

#[must_use]
pub fn is_artifact_tool(name: &str) -> bool {
    ARTIFACT_TOOLS.contains(&name)
}

#[must_use]
pub fn writes_artifacts(name: &str) -> bool {
    ARTIFACT_WRITE_TOOLS.iter().any(|tool| name.ends_with(tool))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_three_artifact_tools_are_artifact_tools() {
        assert!(ARTIFACT_TOOLS.iter().all(|name| is_artifact_tool(name)));
        assert!(!is_artifact_tool("code_definition"));
        assert!(!is_artifact_tool("mcp__krad_code__create_artifact"));
    }

    #[test]
    fn writing_artifacts_takes_the_two_writes_whatever_the_harness_prefixes() {
        assert!(ARTIFACT_WRITE_TOOLS
            .iter()
            .all(|name| writes_artifacts(name)));
        assert!(writes_artifacts("mcp__krad_code__create_artifact"));
        assert!(!writes_artifacts("read_artifact"));
        assert!(!writes_artifacts("Bash"));
    }

    #[test]
    fn the_answer_of_a_write_names_its_artifact_and_version() -> serde_json::Result<()> {
        let answer: ArtifactWriteResult =
            serde_json::from_str(r#"{"artifact_id":"art_4","version":2,"hash":"abc"}"#)?;
        assert_eq!(answer.artifact_id.as_str(), "art_4");
        assert_eq!(answer.version, 2);
        Ok(())
    }
}

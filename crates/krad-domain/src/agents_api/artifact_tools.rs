use serde::{Deserialize, Serialize};
use serde_json::Value;

pub const ARTIFACT_TOOLS: [&str; 3] = ["create_artifact", "update_artifact", "read_artifact"];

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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_three_artifact_tools_are_artifact_tools() {
        assert!(ARTIFACT_TOOLS.iter().all(|name| is_artifact_tool(name)));
        assert!(!is_artifact_tool("code_definition"));
        assert!(!is_artifact_tool("mcp__krad_code__create_artifact"));
    }
}

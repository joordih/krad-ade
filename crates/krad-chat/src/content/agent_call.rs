use krad_domain::{worker_session_name, AgentTool, ToolKind, KRAD_TOOLS_SERVER};
use serde::Deserialize;
use serde_json::Value;

#[derive(Default, Deserialize)]
struct Arguments {
    #[serde(default)]
    id: Option<u64>,
    #[serde(default)]
    title: Option<String>,
    #[serde(default)]
    role: Option<String>,
    #[serde(default)]
    task: Option<String>,
}

pub(crate) const fn agent_tool_kind(tool: AgentTool) -> ToolKind {
    match tool {
        AgentTool::Spawn => ToolKind::Subagent,
        AgentTool::Wait
        | AgentTool::Read
        | AgentTool::Send
        | AgentTool::Close
        | AgentTool::List => ToolKind::Other,
    }
}

pub(crate) fn agent_tool_summary(tool: AgentTool, arguments: Option<&Value>) -> String {
    let given = arguments
        .and_then(|arguments| Arguments::deserialize(arguments).ok())
        .unwrap_or_default();
    match tool {
        AgentTool::Spawn => {
            let named = |text: &String| !text.trim().is_empty();
            given
                .title
                .filter(named)
                .or(given.role.filter(named))
                .or(given.task)
                .map_or_else(String::new, |text| worker_session_name(&text))
        }
        AgentTool::Wait | AgentTool::Read | AgentTool::Send | AgentTool::Close => {
            given.id.map_or_else(String::new, |id| id.to_string())
        }
        AgentTool::List => String::new(),
    }
}

pub(crate) fn agent_tool_titled(title: &str) -> Option<AgentTool> {
    if !title.contains(KRAD_TOOLS_SERVER) {
        return None;
    }
    AgentTool::ALL
        .into_iter()
        .find(|tool| title.contains(tool.name()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_spawn_reads_as_the_name_its_subagent_gets() {
        let titled = json!({"title": "List the crates", "task": "In the workspace…"});
        assert_eq!(
            agent_tool_summary(AgentTool::Spawn, Some(&titled)),
            "List the crates"
        );
        let untitled = json!({"title": " ", "task": "\nRun the tests\nand report"});
        assert_eq!(
            agent_tool_summary(AgentTool::Spawn, Some(&untitled)),
            "Run the tests"
        );
        let with_role = json!({"role": "Skeptic", "task": "Run the tests"});
        assert_eq!(
            agent_tool_summary(AgentTool::Spawn, Some(&with_role)),
            "Skeptic"
        );
        assert_eq!(agent_tool_summary(AgentTool::Spawn, None), "");
    }

    #[test]
    fn an_acp_title_names_the_tool_only_with_its_server() {
        for title in [
            "mcp__krad_code__agent_spawn",
            "agent_spawn (krad_code MCP Server)",
        ] {
            assert_eq!(agent_tool_titled(title), Some(AgentTool::Spawn), "{title}");
        }
        assert_eq!(agent_tool_titled("agent_spawn"), None);
        assert_eq!(agent_tool_titled("krad_code: code_rename"), None);
    }

    #[test]
    fn the_other_tools_read_as_the_subagent_they_name() {
        let arguments = json!({"id": 541, "message": "Go on"});
        assert_eq!(agent_tool_summary(AgentTool::Send, Some(&arguments)), "541");
        assert_eq!(agent_tool_summary(AgentTool::List, Some(&arguments)), "");
    }
}

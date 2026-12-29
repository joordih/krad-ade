pub const KRAD_TOOLS_SERVER: &str = "krad_code";
const MCP_PREFIX: &str = "mcp__";
const MCP_SEPARATOR: &str = "__";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum AgentTool {
    Spawn,
    Wait,
    Read,
    Send,
    Close,
    List,
}

impl AgentTool {
    pub const ALL: [Self; 6] = [
        Self::Spawn,
        Self::Wait,
        Self::Read,
        Self::Send,
        Self::Close,
        Self::List,
    ];

    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Spawn => "agent_spawn",
            Self::Wait => "agent_wait",
            Self::Read => "agent_read",
            Self::Send => "agent_send",
            Self::Close => "agent_close",
            Self::List => "agent_list",
        }
    }

    #[must_use]
    pub fn named(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|tool| tool.name() == name)
    }

    #[must_use]
    pub fn mcp_name(self) -> String {
        format!(
            "{MCP_PREFIX}{KRAD_TOOLS_SERVER}{MCP_SEPARATOR}{}",
            self.name()
        )
    }

    #[must_use]
    pub fn called(name: &str) -> Option<Self> {
        Self::named(krad_tool(name)?)
    }
}

pub(crate) fn krad_tool(name: &str) -> Option<&str> {
    name.strip_prefix(MCP_PREFIX)?
        .strip_prefix(KRAD_TOOLS_SERVER)?
        .strip_prefix(MCP_SEPARATOR)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_call_is_told_apart_by_its_server_and_tool() {
        for tool in AgentTool::ALL {
            assert_eq!(AgentTool::called(&tool.mcp_name()), Some(tool));
        }
        assert_eq!(AgentTool::called("mcp__other__agent_spawn"), None);
        assert_eq!(AgentTool::called("agent_spawn"), None);
        assert_eq!(AgentTool::called("mcp__krad_code__code_symbols"), None);
    }
}

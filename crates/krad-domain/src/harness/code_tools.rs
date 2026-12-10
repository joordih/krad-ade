use serde::Serialize;
use std::collections::BTreeMap;

pub const CODE_TOOLS_SERVER: &str = "krad_code";
pub const CODE_TOOLS_VERB: &str = "mcp";
pub const CLAUDE_MCP_CONFIG_FLAG: &str = "--mcp-config";
const CODEX_SERVERS_KEY: &str = "mcp_servers";
const CODEX_COMMAND_KEY: &str = "command";
const CODEX_ARGS_KEY: &str = "args";
const TOML_QUOTE: char = '\'';

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CodeToolsServer {
    program: String,
}

impl CodeToolsServer {
    #[must_use]
    pub fn new(program: impl Into<String>) -> Self {
        Self {
            program: program.into(),
        }
    }

    /// # Errors
    ///
    /// Returns the error when the config cannot be serialized as JSON.
    pub fn claude_config(&self) -> Result<String, serde_json::Error> {
        let server = ClaudeServer {
            command: &self.program,
            args: [CODE_TOOLS_VERB],
        };
        let servers = BTreeMap::from([(CODE_TOOLS_SERVER, server)]);
        serde_json::to_string(&ClaudeConfig { servers })
    }

    #[must_use]
    pub fn codex_overrides(&self) -> [String; 2] {
        let command = format!("{TOML_QUOTE}{}{TOML_QUOTE}", self.program);
        [
            format!("{CODEX_SERVERS_KEY}.{CODE_TOOLS_SERVER}.{CODEX_COMMAND_KEY}={command}"),
            format!(
                "{CODEX_SERVERS_KEY}.{CODE_TOOLS_SERVER}.{CODEX_ARGS_KEY}=[{TOML_QUOTE}{CODE_TOOLS_VERB}{TOML_QUOTE}]"
            ),
        ]
    }
}

#[derive(Serialize)]
struct ClaudeConfig<'a> {
    #[serde(rename = "mcpServers")]
    servers: BTreeMap<&'a str, ClaudeServer<'a>>,
}

#[derive(Serialize)]
struct ClaudeServer<'a> {
    command: &'a str,
    args: [&'static str; 1],
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn claude_reads_one_stdio_server_from_the_config() -> serde_json::Result<()> {
        let server = CodeToolsServer::new("krad-ade-agents");
        let config: serde_json::Value = serde_json::from_str(&server.claude_config()?)?;
        let entry = &config["mcpServers"][CODE_TOOLS_SERVER];
        assert_eq!(entry["command"], "krad-ade-agents");
        assert_eq!(entry["args"], serde_json::json!([CODE_TOOLS_VERB]));
        Ok(())
    }

    #[test]
    fn codex_reads_the_server_from_two_config_overrides() {
        let server = CodeToolsServer::new("krad-ade-agents");
        assert_eq!(
            server.codex_overrides(),
            [
                "mcp_servers.krad_code.command='krad-ade-agents'".to_owned(),
                "mcp_servers.krad_code.args=['mcp']".to_owned(),
            ]
        );
    }
}

use super::{quote_for_shell, ShellQuoting};
use super::{
    CLAUDE_NOTIFICATION, CLAUDE_PERMISSION_REQUEST, CLAUDE_POST_TOOL_USE,
    CLAUDE_POST_TOOL_USE_FAILURE, CLAUDE_PRE_TOOL_USE, CLAUDE_QUESTION_TOOL, CLAUDE_SESSION_START,
    CLAUDE_STOP, CLAUDE_STOP_FAILURE, CLAUDE_USER_PROMPT_SUBMIT,
};
use crate::agent::AgentPreset;
use crate::agent_tools::{AgentTool, KRAD_TOOLS_SERVER};
use std::time::Duration;

const CLAUDE_EVENTS: [&str; 6] = [
    CLAUDE_USER_PROMPT_SUBMIT,
    CLAUDE_PERMISSION_REQUEST,
    CLAUDE_NOTIFICATION,
    CLAUDE_STOP,
    CLAUDE_STOP_FAILURE,
    CLAUDE_SESSION_START,
];
const CLAUDE_TOOL_EVENTS: [&str; 3] = [
    CLAUDE_PRE_TOOL_USE,
    CLAUDE_POST_TOOL_USE,
    CLAUDE_POST_TOOL_USE_FAILURE,
];
const CLAUDE_MATCH_ALL: &str = "*";
const CLAUDE_HOOK_TIMEOUT: Duration = Duration::from_secs(10);
pub const ASK_WAIT: Duration = Duration::from_mins(30);
const CLAUDE_ASK_TIMEOUT: Duration = ASK_WAIT.saturating_add(Duration::from_secs(30));
const HOOK_VERB: &str = "hook";
const ASK_VERB: &str = "ask";
const STATUS_LINE_VERB: &str = "statusline";
const COMMAND_TYPE: &str = "command";
const USER_SETTINGS: &str = "$HOME/.claude/settings.json";
const CODEX_BUS_NETWORK: &str = "sandbox_workspace_write.network_access=true";

#[must_use]
pub fn claude_hook_settings(cli: &str) -> String {
    let program = AgentPreset::ClaudeCode.program().unwrap_or_default();
    let command = format!("{cli} {HOOK_VERB} {program}");
    let ask = format!("{cli} {ASK_VERB} {program}");
    let hook = |command: &str, timeout: Duration, matcher: Option<&str>| {
        let mut hook = serde_json::json!({
            "hooks": [{
                "type": COMMAND_TYPE,
                "command": command,
                "timeout": timeout.as_secs(),
            }]
        });
        if let Some(matcher) = matcher {
            hook["matcher"] = serde_json::Value::from(matcher);
        }
        hook
    };
    let mut hooks = serde_json::Map::new();
    for event in CLAUDE_EVENTS {
        let reports = hook(&command, CLAUDE_HOOK_TIMEOUT, None);
        hooks.insert(event.to_owned(), serde_json::Value::Array(vec![reports]));
    }
    for event in CLAUDE_TOOL_EVENTS {
        let reports = hook(&command, CLAUDE_HOOK_TIMEOUT, Some(CLAUDE_MATCH_ALL));
        hooks.insert(event.to_owned(), serde_json::Value::Array(vec![reports]));
    }
    let asks = [
        (CLAUDE_PRE_TOOL_USE, Some(CLAUDE_QUESTION_TOOL)),
        (CLAUDE_PERMISSION_REQUEST, None),
    ];
    for (event, matcher) in asks {
        if let Some(serde_json::Value::Array(entries)) = hooks.get_mut(event) {
            entries.push(hook(&ask, CLAUDE_ASK_TIMEOUT, matcher));
        }
    }
    serde_json::json!({
        "hooks": hooks,
        "statusLine": {
            "type": COMMAND_TYPE,
            "command": status_line_command(cli, program),
        },
    })
    .to_string()
}

fn status_line_command(cli: &str, program: &str) -> String {
    format!(
        r#"i=$(cat); u=$(printf '%s' "$i" | {cli} {STATUS_LINE_VERB} {program} "$(cat "{USER_SETTINGS}" 2>/dev/null)"); [ -z "$u" ] || printf '%s' "$i" | sh -c "$u""#
    )
}

#[must_use]
pub fn hook_launch_args(
    preset: AgentPreset,
    cli: &str,
    quoting: ShellQuoting,
    settings_file: Option<&str>,
) -> Option<String> {
    let program = preset.program()?;
    match preset {
        AgentPreset::ClaudeCode => {
            let settings = settings_file.map_or_else(|| claude_hook_settings(cli), str::to_owned);
            Some(format!(
                "--settings {}",
                quote_for_shell(&settings, quoting)
            ))
        }
        AgentPreset::Codex => {
            let notify = format!("notify=['{cli}','{HOOK_VERB}','{program}']");
            Some(format!(
                "-c {} -c {CODEX_BUS_NETWORK}",
                quote_for_shell(&notify, quoting)
            ))
        }
        _ => None,
    }
}

const KRAD_TOOLS_VERB: &str = "mcp";

#[must_use]
pub fn krad_tools_config(cli: &str) -> String {
    serde_json::json!({
        "mcpServers": {KRAD_TOOLS_SERVER: {"command": cli, "args": [KRAD_TOOLS_VERB]}},
    })
    .to_string()
}

#[must_use]
pub fn krad_tools_overrides<'a>(
    cli: &str,
    variables: impl IntoIterator<Item = &'a str>,
) -> Vec<String> {
    let passed: Vec<String> = variables
        .into_iter()
        .map(|name| format!("'{name}'"))
        .collect();
    let server = format!("mcp_servers.{KRAD_TOOLS_SERVER}");
    let approved = AgentTool::ALL
        .into_iter()
        .map(|tool| format!("{server}.tools.{}.approval_mode='approve'", tool.name()));
    [
        format!("{server}.command='{cli}'"),
        format!("{server}.args=['{KRAD_TOOLS_VERB}']"),
        format!("{server}.env_vars=[{}]", passed.join(",")),
    ]
    .into_iter()
    .chain(approved)
    .collect()
}

#[must_use]
pub fn code_tools_launch_args(
    preset: AgentPreset,
    cli: &str,
    variables: &[&str],
    quoting: ShellQuoting,
) -> Option<String> {
    match preset {
        AgentPreset::ClaudeCode => Some(format!(
            "--mcp-config {}",
            quote_for_shell(&krad_tools_config(cli), quoting)
        )),
        AgentPreset::Codex => Some(
            krad_tools_overrides(cli, variables.iter().copied())
                .iter()
                .map(|setting| format!("-c {}", quote_for_shell(setting, quoting)))
                .collect::<Vec<_>>()
                .join(" "),
        ),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn code_tools_register_the_agents_cli_as_an_mcp_server() {
        let claude = code_tools_launch_args(
            AgentPreset::ClaudeCode,
            "krad-ade-agents",
            &[],
            ShellQuoting::Posix,
        );
        assert!(claude
            .as_deref()
            .is_some_and(|args| args.starts_with("--mcp-config") && args.contains("krad_code")));
        let codex = code_tools_launch_args(
            AgentPreset::Codex,
            "krad-ade-agents",
            &["KRAD_ADE_TOKEN"],
            ShellQuoting::Posix,
        );
        assert!(codex.as_deref().is_some_and(|args| [
            "mcp_servers.krad_code.args=",
            "KRAD_ADE_TOKEN",
            "tools.agent_spawn.approval_mode=",
        ]
        .iter()
        .all(|part| args.contains(part))));
        assert_eq!(
            code_tools_launch_args(
                AgentPreset::Shell,
                "krad-ade-agents",
                &[],
                ShellQuoting::Posix
            ),
            None
        );
    }

    #[test]
    fn powershell_launch_lines_carry_no_double_quote() -> serde_json::Result<()> {
        let claude = hook_launch_args(
            AgentPreset::ClaudeCode,
            "krad-ade-agents",
            ShellQuoting::PowerShell,
            Some(r"C:\Users\Ana Perez\krad-ade\claude-hooks.json"),
        );
        assert_eq!(
            claude.as_deref(),
            Some(r"--settings 'C:\Users\Ana Perez\krad-ade\claude-hooks.json'")
        );
        let codex = hook_launch_args(
            AgentPreset::Codex,
            "krad-ade-agents",
            ShellQuoting::PowerShell,
            None,
        );
        assert!(codex.is_some_and(|args| !args.contains('"')));
        let settings: serde_json::Value =
            serde_json::from_str(&claude_hook_settings("krad-ade-agents"))?;
        assert_eq!(
            settings["hooks"]["Stop"][0]["hooks"][0]["command"],
            "krad-ade-agents hook claude"
        );
        Ok(())
    }

    #[test]
    fn claude_reports_every_event_and_holds_asks_past_the_apps_wait() -> serde_json::Result<()> {
        let settings: serde_json::Value =
            serde_json::from_str(&claude_hook_settings("krad-ade-agents"))?;
        let mut events: Vec<&str> = settings["hooks"]
            .as_object()
            .map_or_default(|hooks| hooks.keys().map(String::as_str).collect());
        events.sort_unstable();
        assert_eq!(
            events,
            [
                "Notification",
                "PermissionRequest",
                "PostToolUse",
                "PostToolUseFailure",
                "PreToolUse",
                "SessionStart",
                "Stop",
                "StopFailure",
                "UserPromptSubmit",
            ]
        );
        assert_eq!(settings["hooks"]["Stop"][0]["hooks"][0]["timeout"], 10);
        let ask = &settings["hooks"]["PermissionRequest"][1]["hooks"][0];
        assert_eq!(ask["command"], "krad-ade-agents ask claude");
        assert_eq!(ask["timeout"], 1830);
        assert_eq!(
            settings["hooks"]["PreToolUse"][1]["matcher"],
            "AskUserQuestion"
        );
        Ok(())
    }

    #[test]
    fn the_status_line_reports_to_the_app_and_keeps_the_users_own() -> serde_json::Result<()> {
        let settings: serde_json::Value =
            serde_json::from_str(&claude_hook_settings("krad-ade-agents.exe"))?;
        let command = settings["statusLine"]["command"]
            .as_str()
            .unwrap_or_default();
        assert_eq!(settings["statusLine"]["type"], "command");
        assert!(command.contains("krad-ade-agents.exe statusline claude"));
        assert!(command.contains(USER_SETTINGS));
        assert!(command.ends_with(r#"sh -c "$u""#));
        Ok(())
    }
}

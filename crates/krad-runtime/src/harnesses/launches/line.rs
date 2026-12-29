use krad_agents::{
    CLI_NAME, CLI_PROGRAM, ENV_ENDPOINT, ENV_ENDPOINT_FILE, ENV_TERMINAL, ENV_TOKEN, ENV_TOKEN_FILE,
};
use krad_chat::Runner;
use krad_domain::{
    code_tools_launch_args, hook_launch_args, launch_with_prompt, quote_for_shell, resume_line,
    AgentPreset, LaunchIntent, ModelDelivery, Settings, ShellQuoting,
};
use krad_protocol::RemoteBusInfo;
use krad_session::{clear_screen_prefix, SHELL_QUOTING};
use std::borrow::Cow;

use crate::bus::BusAccess;

const CLI_WSL_NAME: &str = "krad-ade-agents.exe";
const CLI_WSL_SHORT_NAME: &str = "krad.exe";

const BUS_VARIABLES: [&str; 6] = [
    ENV_ENDPOINT,
    ENV_ENDPOINT_FILE,
    ENV_TERMINAL,
    ENV_TOKEN,
    ENV_TOKEN_FILE,
    super::vars::WSLENV_VAR,
];

pub const BUS_HINT: &str = "You run inside Krad ADE next to other coding agents. Run 'krad-ade-agents help' to see them, message them and wait for them.";
pub const LEAD_HINT: &str = "You lead this Krad ADE session: when the user asks for agents, you start and direct them in its group, with the roles, models and order the user wants. Run 'krad-ade-agents help lead' first to learn how, and follow it.";

pub const CHAT_HINT: &str = "You run inside Krad ADE, which can start other coding agents as your subagents and shows them to the user. Start one only when the user asks for it: for a subagent, for another agent, harness or model to do something, or for work shared among agents or roles they describe. Otherwise do the work yourself, and never add an agent or a role, such as a planner or a reviewer, that they did not ask for. When they ask, start it with this shell command, never with your own subagent tool and never by running that agent's CLI: krad-ade-agents spawn --agent <claude|codex|opencode|gateway|acp-agent-id> [--model <model>] [--worktree <name>] \"<task>\". Pass exactly the harness and the model the user named, as they wrote them; Krad finds the model or answers with the ones it offers, so do not look for harnesses or models yourself. If they named none, use your own harness. There is no fixed team: the user decides the roles, the models, how many agents there are and in what order they work. Write into the task the role the user gave the subagent, if any, and everything it needs, since it does not see this conversation. The command prints the subagent's id and returns at once. Do not wait for it or poll it: go on with work of your own that does not depend on it, or tell the user in one line what you started and end your turn. Krad sends you its result in a new message when it finishes, and the user answers its permission requests themselves. Start several at once when their work is independent. When one task needs another's result, such as a review once the work is done, do not start it early: start it when that result arrives, and put the result and the paths it needs in its task. If Krad refuses a harness or a model or it fails to start, tell the user what it answered and let them choose; never put another in its place. krad-ade-agents read <id> --lines 80 shows how far one is, if the user asks. krad-ade-agents send <id> \"<message>\" steers one that is working or continues one that finished, and krad-ade-agents close <id> --force stops one the user wants stopped. When the user wants it on another machine or in another environment, add --environment \"<name>\" with the name they gave to spawn and to every later command about that subagent; a wrong name answers with the ones there are. When the user wants this whole session on a cloud runner, krad-ade-agents move [--runner <name>] [\"<what to go on with there>\"] asks them to confirm it. Run each command on its own, without pipes.";

pub const ARTIFACTS_HINT: &str = "You can also show the user an artifact: a small web page beside this chat, such as a dashboard, a diagram, a mockup or an interactive explanation. Use it when a page explains more than text, not for ordinary answers or for files of the project. Write its text files in a temporary folder outside the project, with index.html as the page that opens, and save it with krad-ade-agents artifact create \"<title>\" <folder>. The page has no internet access: put every script, style and image it needs in its files, or inline as SVG or data URLs, and never link to a CDN. The command prints the artifact's number; krad-ade-agents artifact update <number> <folder> saves a new version with only the files that change, and krad-ade-agents artifact read <number> shows its files.";

const LEADS: &str = "You lead this Krad ADE session: when the user asks for work to be shared among agents, you start them in its group as your subagents, direct them and check what they did.";

pub const TOOLS_HINT: &str = "You run inside Krad ADE, which can start other coding agents as your subagents and shows them to the user. Start one only when the user asks for it: for a subagent, for another agent, harness or model to do something, or for work shared among agents or roles they describe. Otherwise do the work yourself, and never add an agent or a role, such as a planner or a reviewer, that they did not ask for. When they ask, call the agent_spawn tool of the krad_code MCP server right away, as your first step and without writing anything before it. Never do it with your own subagent tool, a workflow, a shell command, the krad CLI or that agent's CLI. Krad's tools may load late: try agent_spawn by its name once before you say it is missing. There is no fixed team: the user decides the roles, the models, how many agents there are and in what order they work. Give it a short title in the user's language and a task with everything the subagent needs, since it does not see this conversation. Pass the role, the model and the harness as the user wrote them and leave out what they did not name: Krad finds the harness that offers the model, or answers with the ones there are, so do not look for them yourself. The tool returns the subagent's id at once. Do not wait for it or poll it: go on with work of your own that does not depend on it, or end your turn with at most one short line. Krad sends you its result in a new message when it finishes; then start the next step the user asked for, or, when none is left, answer them with the result without telling how you got it. The user answers its permission requests themselves. Start several at once when their work is independent, with one agent_spawn each. When one task needs another's result, such as a review once the work is done, do not start it early: start it when that result arrives, and put the result and the paths it needs in its task. If Krad refuses a harness or a model or it fails to start, tell the user what it answered and let them choose; never put another in its place. agent_list and agent_read show how far they are, if the user asks, agent_send steers one that is working or continues one that finished, and agent_close with stop stops one the user wants stopped. When the user wants it on another machine or in another environment, pass that name as environment to agent_spawn and to every later call about that subagent. When the user wants this whole session on a cloud runner, session_move asks them to confirm it.";

#[must_use]
pub const fn cli_name(in_wsl: bool) -> &'static str {
    if in_wsl {
        CLI_WSL_NAME
    } else {
        CLI_PROGRAM
    }
}

pub(crate) const fn trusted_cli_names(runner: &Runner) -> &'static [&'static str] {
    match runner {
        Runner::Native(_) => &[CLI_PROGRAM, CLI_NAME],
        Runner::Wsl { .. } => &[CLI_WSL_NAME, CLI_WSL_SHORT_NAME],
        Runner::Ssh { .. } | Runner::Cloud(_) => &[CLI_PROGRAM],
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum BusReach {
    Tools,
    Cli,
}

impl BusReach {
    pub(crate) const fn of(harness: AgentPreset, in_cloud: bool) -> Self {
        match harness {
            AgentPreset::ClaudeCode | AgentPreset::Codex | AgentPreset::Gateway => Self::Tools,
            AgentPreset::Acp(_) if !in_cloud => Self::Tools,
            AgentPreset::Acp(_)
            | AgentPreset::Opencode
            | AgentPreset::Antigravity
            | AgentPreset::CommandCode
            | AgentPreset::Shell => Self::Cli,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AgentRole {
    Member,
    Lead,
}

impl AgentRole {
    #[must_use]
    pub const fn hint(self) -> &'static str {
        match self {
            Self::Member => BUS_HINT,
            Self::Lead => LEAD_HINT,
        }
    }

    pub(crate) fn chat_hint(self, reach: BusReach) -> Cow<'static, str> {
        match (self, reach) {
            (Self::Member, BusReach::Tools) => Cow::Borrowed(TOOLS_HINT),
            (Self::Lead, BusReach::Tools) => Cow::Owned(format!("{LEADS} {TOOLS_HINT}")),
            (Self::Member, BusReach::Cli) => Cow::Owned(format!("{CHAT_HINT} {ARTIFACTS_HINT}")),
            (Self::Lead, BusReach::Cli) => Cow::Owned(format!("{LEAD_HINT} {ARTIFACTS_HINT}")),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum LaunchSite {
    Native,
    Wsl,
    Ssh,
}

impl LaunchSite {
    pub(crate) const fn quoting(self) -> ShellQuoting {
        match self {
            Self::Native => SHELL_QUOTING,
            Self::Wsl | Self::Ssh => ShellQuoting::Posix,
        }
    }

    pub(crate) const fn clear_prefix(self) -> &'static str {
        clear_screen_prefix(!matches!(self, Self::Native))
    }

    pub(crate) const fn is_wsl(self) -> bool {
        matches!(self, Self::Wsl)
    }
}

pub(crate) struct LineContext<'a> {
    pub(crate) settings: &'a Settings,
    pub(crate) site: LaunchSite,
    pub(crate) bus: Option<&'a BusAccess>,
    pub(crate) remote: Option<&'a RemoteBusInfo>,
    pub(crate) role: AgentRole,
    pub(crate) tools_offered: bool,
}

pub(crate) type AgentLine = (String, Option<String>);

impl LineContext<'_> {
    pub(crate) fn line(&self, intent: &LaunchIntent) -> Option<AgentLine> {
        let quoting = self.site.quoting();
        match intent {
            LaunchIntent::Preset { preset } => self.agent_line(*preset, "", None),
            LaunchIntent::Agent {
                preset,
                prompt,
                model,
            } => self.agent_line(
                *preset,
                prompt,
                model.as_ref().map(krad_domain::ModelId::as_str),
            ),
            LaunchIntent::Resume { preset, resume } => {
                self.agent_line(*preset, "", None)
                    .map(|(line, after_start)| match resume {
                        Some(id) => (resume_line(&line, *preset, id, quoting), after_start),
                        None => (line, after_start),
                    })
            }
            LaunchIntent::Task { task } => Some((task.command_line(quoting), None)),
            LaunchIntent::AcpSignIn { .. } => None,
        }
    }

    fn agent_line(
        &self,
        preset: AgentPreset,
        prompt: &str,
        model: Option<&str>,
    ) -> Option<AgentLine> {
        let mut line = self.settings.launch_line(preset)?;
        let quoting = self.site.quoting();
        if let (Some(model), Some(ModelDelivery::Flag(flag))) = (model, preset.model_delivery()) {
            line = format!("{line} {flag} {}", quote_for_shell(model, quoting));
        }
        let cli = cli_name(self.site.is_wsl());
        let remote = self.remote.filter(|_| self.site == LaunchSite::Ssh);
        let reaches = self.site != LaunchSite::Ssh || remote.is_some();
        if let Some(bus) = self.bus.filter(|_| reaches) {
            let hook_settings = match remote {
                Some(remote) => Some(remote.claude_settings.to_string_lossy().into_owned()),
                None => bus
                    .claude_settings
                    .as_ref()
                    .filter(|_| self.site == LaunchSite::Native)
                    .map(|path| path.to_string_lossy().into_owned()),
            };
            if let Some(args) = hook_launch_args(preset, cli, quoting, hook_settings.as_deref()) {
                line = format!("{line} {args}");
            }
            if self.tools_offered {
                if let Some(args) = code_tools_launch_args(preset, cli, &BUS_VARIABLES, quoting) {
                    line = format!("{line} {args}");
                }
            }
            if let Some(flag) = preset.system_prompt_flag() {
                let hint = self.role.hint().replace(CLI_PROGRAM, cli);
                line = format!("{line} {flag} {}", quote_for_shell(&hint, quoting));
            }
        }
        Some(launch_with_prompt(&line, preset, prompt, quoting))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use krad_host::HostLink;
    use std::path::PathBuf;

    #[test]
    fn both_names_of_the_cli_are_trusted_only_where_the_app_ships_both() {
        let native = Runner::Native(PathBuf::from("agy"));
        let wsl = Runner::Wsl {
            distro: "Debian".to_owned(),
            program: "agy".to_owned(),
        };
        let ssh = Runner::Ssh {
            link: HostLink::Local,
            program: "agy".to_owned(),
        };
        assert_eq!(trusted_cli_names(&native), ["krad-ade-agents", "krad"]);
        assert_eq!(trusted_cli_names(&wsl), ["krad-ade-agents.exe", "krad.exe"]);
        assert_eq!(trusted_cli_names(&ssh), ["krad-ade-agents"]);
    }
}

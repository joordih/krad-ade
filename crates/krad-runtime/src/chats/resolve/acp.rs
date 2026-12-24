use krad_chat::{AcpConfig, AcpWanted, BusVars, Runner};
use krad_domain::{AcpAgentId, AcpAgentStart, AcpModelId, AgentPreset, McpServerStart};
use krad_protocol::AgentRef;
use std::collections::HashMap;
use std::path::PathBuf;

use super::super::backend::{ChatLaunch, Choices, Unready};
use super::super::brief::{ChatBrief, ChatRole};
use super::super::cloud::CloudChat;
use super::super::{ChatPlace, ChatWork};
use super::{
    local_home, problem, LaunchFacts, Offered, Resolved, NO_CONFIG_FOLDER_TEXT, NO_PROGRAM_TEXT,
};
use crate::harnesses::adapters::{kept_package, AdapterLaunch};
use crate::harnesses::launches::{trusted_cli_names, BusReach};

const INSTALLING_TEXT: &str = "Installing";
const INSTALLING_TAIL: &str = "for its first chat…";
const NO_NODE_TEXT: &str =
    "needs Node.js to install itself. Install Node.js (with npm), then send the message again.";
const FAILED_TEXT: &str = "could not install itself:";

fn adapter_runner(
    launch: AdapterLaunch,
    name: &str,
    place: &ChatPlace,
) -> Result<(Runner, PathBuf), Unready> {
    match launch {
        AdapterLaunch::Launch(program) => {
            let cwd = place.root.clone().or_else(local_home).unwrap_or_default();
            Ok((Runner::Native(program), cwd))
        }
        AdapterLaunch::Waiting => Err(Unready::Waiting),
        AdapterLaunch::Installing => Err(Unready::Problem(format!(
            "{INSTALLING_TEXT} {name} {INSTALLING_TAIL}"
        ))),
        AdapterLaunch::NoNode => Err(Unready::Problem(format!("{name} {NO_NODE_TEXT}"))),
        AdapterLaunch::Failed(reason) => {
            Err(Unready::Problem(format!("{name} {FAILED_TEXT} {reason}")))
        }
        AdapterLaunch::NoConfigFolder => Err(Unready::Problem(NO_CONFIG_FOLDER_TEXT.to_owned())),
    }
}

type EnvRunner = (Runner, PathBuf, Option<String>, Vec<(String, String)>);

fn env_runner(
    (chat, agent, place): (&AgentRef, &krad_domain::AcpAgent, &ChatPlace),
    brief: &ChatBrief,
    work: &mut ChatWork<'_>,
) -> Result<EnvRunner, Unready> {
    let preset = AgentPreset::Acp(agent.id);
    let name = work.facts.settings.acp.harness_name(preset);
    let site = work.facts.site(chat, place)?;
    let (runner, cwd) = match kept_package(agent.id, &place.link, place.root.as_deref()) {
        Some(package) => {
            let launch = work.adapters.start(agent, package, work.jobs, work.outbox);
            adapter_runner(launch, &name, place)?
        }
        None => work
            .facts
            .program_runner(chat, (preset, agent.program.clone()), place)?,
    };
    let off_bus = runner.on_ssh() && site.remote.is_none();
    let (system_prompt, bus_vars) = match brief.role {
        ChatRole::Digest => (None, Vec::new()),
        ChatRole::Agent if off_bus => (work.facts.memory(chat), Vec::new()),
        ChatRole::Agent => (
            work.facts.system_prompt(
                (site.role, BusReach::Tools),
                runner.in_wsl(),
                work.facts.memory(chat).as_deref(),
            ),
            work.facts.bus_vars(chat, place, runner.in_wsl()),
        ),
    };
    Ok((runner, cwd, system_prompt, bus_vars))
}

pub(in crate::chats) fn resolve_acp(
    (chat, agent, place, cloud): (&AgentRef, AcpAgentId, &ChatPlace, Option<&CloudChat>),
    (brief, choices): (&ChatBrief, &Choices),
    mcp: Vec<McpServerStart>,
    work: &mut ChatWork<'_>,
) -> Result<Resolved, Unready> {
    let preset = AgentPreset::Acp(agent);
    let name = work.facts.settings.acp.harness_name(preset);
    let agent = work
        .facts
        .settings
        .acp
        .agent(agent)
        .ok_or_else(|| problem(&name, NO_PROGRAM_TEXT))?;
    let (runner, cwd, system_prompt, bus_vars) = match cloud {
        Some(cloud) => {
            let runner = LaunchFacts::cloud_runner(cloud, agent.program.clone());
            let vars = match brief.role {
                ChatRole::Digest => Vec::new(),
                ChatRole::Agent => work.facts.cloud_bus_vars(chat, preset, cloud),
            };
            let prompt = work.facts.cloud_prompt((chat, preset), brief, cloud);
            (runner, cloud.site.placement.worktree.clone(), prompt, vars)
        }
        None => env_runner((chat, &agent, place), brief, work)?,
    };
    let trusted_commands = if bus_vars.is_empty() {
        Vec::new()
    } else {
        trusted_cli_names(&runner)
            .iter()
            .map(|&name| name.to_owned())
            .collect()
    };
    let offered = work.facts.offered(preset, place, choices);
    let config = AcpConfig {
        runner,
        agent: AcpAgentStart {
            agent,
            secrets: HashMap::new(),
        },
        cwd,
        mcp,
        bus_vars: BusVars(bus_vars),
        buffers: work.facts.buffers.of(&chat.environment),
        model: offered
            .model()
            .map(|model| AcpModelId(model.as_str().to_owned())),
        wanted: AcpWanted::default(),
        permission: choices.permission_mode,
        system_prompt,
        trusted_commands,
        import_history: false,
    };
    let model_dropped = matches!(offered, Offered::Dropped(_));
    Ok(Resolved {
        launch: ChatLaunch::Acp(Box::new(config)),
        notices: offered.notice().into_iter().collect(),
        model_dropped,
    })
}

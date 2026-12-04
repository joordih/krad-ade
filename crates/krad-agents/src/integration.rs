mod machine;

use krad_domain::{
    integration_skill, Force, IntegrationAgent, IntegrationAgentFound, IntegrationBase,
    IntegrationItem, IntegrationItemKind, IntegrationReport, IntegrationState, IntegrationTask,
    SkillOnDisk, SkillRoot,
};
use std::io::Write as _;
use std::path::Path;

use machine::Machine;

const INTEGRATION_VERB: &str = "integration";
const SETUP: &str = "setup";
const STATUS: &str = "status";
const REMOVE: &str = "remove";
const FLAG_AGENT: &str = "--agent";
const FLAG_PROJECT: &str = "--project";
const FLAG_DRY_RUN: &str = "--dry-run";
const FLAG_FORCE: &str = "--force";
const FLAG_JSON: &str = "--json";
pub(crate) const INTEGRATION_VERB_FLAGS: [&str; 5] = [
    FLAG_AGENT,
    FLAG_PROJECT,
    FLAG_DRY_RUN,
    FLAG_FORCE,
    FLAG_JSON,
];
const USAGE: &str = "Usage: krad integration <setup|status|remove> [--agent claude|codex|opencode]... [--project] [--dry-run] [--force] [--json]";
const NO_REPOSITORY: &str = "--project needs to run inside a git repository";
const NO_HOME: &str = "cannot find your home folder";
const DRY_RUN_NOTE: &str = "Dry run: nothing was written.";
const FOREIGN_NOTE: &str =
    "A krad skill that krad did not install was left alone; add --force to replace it.";
const EXIT_OK: i32 = 0;
const EXIT_USAGE: i32 = 1;
const EXIT_FAILED: i32 = 7;
const COLUMN: usize = 10;

#[derive(Clone, Debug, PartialEq, Eq, Default)]
struct Options {
    agents: Vec<IntegrationAgent>,
    project: bool,
    dry_run: bool,
    force: Force,
    json: bool,
}

#[derive(Debug, PartialEq, Eq, thiserror::Error)]
enum IntegrationError {
    #[error("{USAGE}")]
    Usage,
    #[error("{0}")]
    UnknownAgent(#[from] krad_domain::UnknownIntegrationAgent),
    #[error("{NO_REPOSITORY}")]
    NoRepository,
    #[error("{NO_HOME}")]
    NoHome,
}

impl IntegrationError {
    const fn exit(&self) -> i32 {
        match self {
            Self::Usage | Self::UnknownAgent(_) | Self::NoRepository => EXIT_USAGE,
            Self::NoHome => EXIT_FAILED,
        }
    }
}

pub(crate) fn run(args: &[String]) -> Option<i32> {
    let (verb, rest) = args.split_first()?;
    if verb != INTEGRATION_VERB {
        return None;
    }
    Some(match parse(rest) {
        Ok((task, options)) => answer(task, &options, &Machine::current()),
        Err(error) => fail(&error),
    })
}

fn fail(error: &IntegrationError) -> i32 {
    let mut err = std::io::stderr().lock();
    writeln!(err, "{error}").unwrap_or_default();
    error.exit()
}

fn parse(args: &[String]) -> Result<(IntegrationTask, Options), IntegrationError> {
    let (task, flags) = args.split_first().ok_or(IntegrationError::Usage)?;
    let task = match task.as_str() {
        SETUP => IntegrationTask::Setup,
        STATUS => IntegrationTask::Status,
        REMOVE => IntegrationTask::Remove,
        _ => return Err(IntegrationError::Usage),
    };
    let mut options = Options::default();
    let mut words = flags.iter();
    while let Some(word) = words.next() {
        match word.as_str() {
            FLAG_AGENT => {
                let agent = words.next().ok_or(IntegrationError::Usage)?.parse()?;
                if !options.agents.contains(&agent) {
                    options.agents.push(agent);
                }
            }
            FLAG_PROJECT => options.project = true,
            FLAG_DRY_RUN => options.dry_run = true,
            FLAG_FORCE => options.force = Force::Replace,
            FLAG_JSON => options.json = true,
            _ => return Err(IntegrationError::Usage),
        }
    }
    Ok((task, options))
}

fn answer(task: IntegrationTask, options: &Options, machine: &Machine) -> i32 {
    match plan(task, options, machine) {
        Ok(report) => {
            let report = if options.dry_run {
                report
            } else {
                apply(report)
            };
            print(&report, options.json)
        }
        Err(error) => fail(&error),
    }
}

fn base(options: &Options, machine: &Machine) -> Result<IntegrationBase, IntegrationError> {
    if options.project {
        let root = machine.repository().ok_or(IntegrationError::NoRepository)?;
        return Ok(IntegrationBase::Project { root });
    }
    let home = machine.home.clone().ok_or(IntegrationError::NoHome)?;
    Ok(IntegrationBase::User {
        home,
        claude_config: machine.claude_config.clone(),
    })
}

fn chosen_agents(
    task: IntegrationTask,
    options: &Options,
    machine: &Machine,
) -> Vec<IntegrationAgent> {
    if !options.agents.is_empty() {
        return options.agents.clone();
    }
    let detected: Vec<IntegrationAgent> = IntegrationAgent::ALL
        .into_iter()
        .filter(|agent| machine.detects(*agent))
        .collect();
    match task {
        IntegrationTask::Status | IntegrationTask::Remove => IntegrationAgent::ALL.to_vec(),
        IntegrationTask::Setup if detected.is_empty() => {
            vec![IntegrationAgent::Codex, IntegrationAgent::Opencode]
        }
        IntegrationTask::Setup => detected,
    }
}

fn plan(
    task: IntegrationTask,
    options: &Options,
    machine: &Machine,
) -> Result<IntegrationReport, IntegrationError> {
    let base = base(options, machine)?;
    let agents = chosen_agents(task, options, machine);
    let mut roots: Vec<(SkillRoot, Vec<IntegrationAgent>)> = Vec::new();
    for agent in &agents {
        let root = agent.skill_root();
        match roots.iter_mut().find(|(known, _)| *known == root) {
            Some((_, sharing)) => sharing.push(*agent),
            None => roots.push((root, vec![*agent])),
        }
    }
    let items = roots
        .into_iter()
        .map(|(root, agents)| {
            let path = base.skill_file(root);
            let state = IntegrationState::of(&on_disk(&path));
            let action = match task {
                IntegrationTask::Setup => Some(state.on_setup(options.force)),
                IntegrationTask::Remove => Some(state.on_remove()),
                IntegrationTask::Status => None,
            };
            IntegrationItem {
                kind: IntegrationItemKind::Skill,
                agents,
                path,
                state,
                action,
                error: None,
            }
        })
        .collect();
    Ok(IntegrationReport {
        task,
        scope: base.scope(),
        dry_run: options.dry_run,
        agents: IntegrationAgent::ALL
            .into_iter()
            .map(|agent| IntegrationAgentFound {
                agent,
                detected: machine.detects(agent),
            })
            .collect(),
        items,
    })
}

fn on_disk(path: &Path) -> SkillOnDisk {
    match std::fs::read_to_string(path) {
        Ok(text) => SkillOnDisk::Text(text),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => SkillOnDisk::Absent,
        Err(_) => SkillOnDisk::Unreadable,
    }
}

fn apply(mut report: IntegrationReport) -> IntegrationReport {
    for item in &mut report.items {
        let Some(action) = item.action else {
            continue;
        };
        let done = if action.writes() {
            write_skill(&item.path)
        } else if action.deletes() {
            remove_skill(&item.path)
        } else {
            Ok(())
        };
        match done {
            Ok(()) => item.state = IntegrationState::of(&on_disk(&item.path)),
            Err(error) => item.error = Some(error.to_string()),
        }
    }
    report
}

fn write_skill(path: &Path) -> std::io::Result<()> {
    if let Some(folder) = path.parent() {
        std::fs::create_dir_all(folder)?;
    }
    std::fs::write(path, integration_skill())
}

fn remove_skill(path: &Path) -> std::io::Result<()> {
    std::fs::remove_file(path)?;
    let Some(folder) = path.parent() else {
        return Ok(());
    };
    let empty = std::fs::read_dir(folder)?.next().is_none();
    if empty {
        std::fs::remove_dir(folder)?;
    }
    Ok(())
}

fn print(report: &IntegrationReport, json: bool) -> i32 {
    let exit = if report.failed() {
        EXIT_FAILED
    } else {
        EXIT_OK
    };
    let mut out = std::io::stdout().lock();
    if json {
        let line = serde_json::to_string(report).unwrap_or_default();
        writeln!(out, "{line}").unwrap_or_default();
        return exit;
    }
    writeln!(out, "{}", render(report)).unwrap_or_default();
    exit
}

fn render(report: &IntegrationReport) -> String {
    let mut lines: Vec<String> = report
        .items
        .iter()
        .map(|item| {
            let agents: Vec<&str> = item.agents.iter().map(|agent| agent.label()).collect();
            let outcome = item
                .error
                .clone()
                .or_else(|| item.action.map(|action| action.name().to_owned()))
                .unwrap_or_else(|| item.state.name().to_owned());
            format!(
                "{outcome:<COLUMN$} {}  ({})",
                item.path.display(),
                agents.join(", ")
            )
        })
        .collect();
    if report.dry_run {
        lines.push(DRY_RUN_NOTE.to_owned());
    }
    if report.skipped_foreign() {
        lines.push(FOREIGN_NOTE.to_owned());
    }
    lines.join("\n")
}

#[cfg(test)]
mod tests;

use super::*;
use krad_domain::{IntegrationAction, IntegrationScope, INTEGRATION_MARKER};
use std::path::PathBuf;

type TestResult = Result<(), Box<dyn std::error::Error>>;

struct Scratch(PathBuf);

impl Scratch {
    fn new(name: &str) -> std::io::Result<Self> {
        let root =
            std::env::temp_dir().join(format!("krad-integration-{name}-{}", std::process::id()));
        if root.exists() {
            std::fs::remove_dir_all(&root)?;
        }
        std::fs::create_dir_all(&root)?;
        Ok(Self(root))
    }

    fn machine(&self) -> Machine {
        Machine {
            home: Some(self.0.join("home")),
            here: Some(self.0.join("repo").join("src")),
            ..Machine::default()
        }
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        std::fs::remove_dir_all(&self.0).unwrap_or_default();
    }
}

fn options(agents: &[IntegrationAgent]) -> Options {
    Options {
        agents: agents.to_vec(),
        ..Options::default()
    }
}

fn args(words: &[&str]) -> Vec<String> {
    words.iter().map(|word| (*word).to_owned()).collect()
}

fn outcomes(report: &IntegrationReport) -> Vec<(IntegrationState, Option<IntegrationAction>)> {
    report
        .items
        .iter()
        .map(|item| (item.state, item.action))
        .collect()
}

#[test]
fn setup_installs_once_per_folder_and_a_second_run_changes_nothing() -> TestResult {
    let scratch = Scratch::new("setup")?;
    let machine = scratch.machine();
    let all = options(&IntegrationAgent::ALL);
    let first = apply(plan(IntegrationTask::Setup, &all, &machine)?);
    assert_eq!(first.items.len(), 2);
    assert_eq!(
        first.items[1].agents,
        vec![IntegrationAgent::Codex, IntegrationAgent::Opencode]
    );
    assert_eq!(
        outcomes(&first),
        vec![
            (
                IntegrationState::Current,
                Some(IntegrationAction::Installed)
            ),
            (
                IntegrationState::Current,
                Some(IntegrationAction::Installed)
            ),
        ]
    );
    let skill = scratch.0.join("home/.claude/skills/krad/SKILL.md");
    assert_eq!(std::fs::read_to_string(&skill)?, integration_skill());
    let again = apply(plan(IntegrationTask::Setup, &all, &machine)?);
    assert!(again
        .items
        .iter()
        .all(|item| item.action == Some(IntegrationAction::Unchanged)));
    Ok(())
}

#[test]
fn an_edited_skill_is_outdated_and_setup_updates_it() -> TestResult {
    let scratch = Scratch::new("outdated")?;
    let machine = scratch.machine();
    let claude = options(&[IntegrationAgent::Claude]);
    apply(plan(IntegrationTask::Setup, &claude, &machine)?);
    let skill = scratch.0.join("home/.claude/skills/krad/SKILL.md");
    std::fs::write(&skill, format!("{INTEGRATION_MARKER}\nold guide\n"))?;
    let status = plan(IntegrationTask::Status, &claude, &machine)?;
    assert_eq!(outcomes(&status), vec![(IntegrationState::Outdated, None)]);
    let updated = apply(plan(IntegrationTask::Setup, &claude, &machine)?);
    assert_eq!(
        outcomes(&updated),
        vec![(IntegrationState::Current, Some(IntegrationAction::Updated))]
    );
    Ok(())
}

#[test]
fn a_foreign_skill_is_left_alone_unless_forced_and_never_removed() -> TestResult {
    let scratch = Scratch::new("foreign")?;
    let machine = scratch.machine();
    let skill = scratch.0.join("home/.agents/skills/krad/SKILL.md");
    std::fs::create_dir_all(skill.parent().ok_or("a folder")?)?;
    std::fs::write(&skill, "---\nname: krad\n---\nsomeone else's\n")?;
    let codex = options(&[IntegrationAgent::Codex]);
    let kept = apply(plan(IntegrationTask::Setup, &codex, &machine)?);
    assert_eq!(
        outcomes(&kept),
        vec![(IntegrationState::Foreign, Some(IntegrationAction::Skipped))]
    );
    assert!(kept.skipped_foreign());
    let removed = apply(plan(IntegrationTask::Remove, &codex, &machine)?);
    assert_eq!(removed.items[0].action, Some(IntegrationAction::Skipped));
    assert!(skill.exists());
    let forced = Options {
        force: Force::Replace,
        ..codex
    };
    let replaced = apply(plan(IntegrationTask::Setup, &forced, &machine)?);
    assert_eq!(
        outcomes(&replaced),
        vec![(IntegrationState::Current, Some(IntegrationAction::Replaced))]
    );
    Ok(())
}

#[test]
fn remove_deletes_only_what_setup_wrote_and_its_folder() -> TestResult {
    let scratch = Scratch::new("remove")?;
    let machine = scratch.machine();
    let claude = options(&[IntegrationAgent::Claude]);
    apply(plan(IntegrationTask::Setup, &claude, &machine)?);
    let removed = apply(plan(IntegrationTask::Remove, &claude, &machine)?);
    assert_eq!(
        outcomes(&removed),
        vec![(IntegrationState::Missing, Some(IntegrationAction::Removed))]
    );
    assert!(!scratch.0.join("home/.claude/skills/krad").exists());
    assert!(scratch.0.join("home/.claude/skills").exists());
    let again = plan(IntegrationTask::Remove, &claude, &machine)?;
    assert_eq!(again.items[0].action, Some(IntegrationAction::Absent));
    Ok(())
}

#[test]
fn a_dry_run_plans_without_writing() -> TestResult {
    let scratch = Scratch::new("dry")?;
    let machine = scratch.machine();
    let dry = Options {
        dry_run: true,
        ..options(&[IntegrationAgent::Claude])
    };
    let report = plan(IntegrationTask::Setup, &dry, &machine)?;
    assert_eq!(report.items[0].action, Some(IntegrationAction::Installed));
    assert!(render(&report).ends_with(DRY_RUN_NOTE));
    assert!(!scratch.0.join("home/.claude").exists());
    Ok(())
}

#[test]
fn project_scope_writes_into_the_repository_root() -> TestResult {
    let scratch = Scratch::new("project")?;
    let machine = scratch.machine();
    std::fs::create_dir_all(scratch.0.join("repo/src"))?;
    let project = Options {
        project: true,
        ..options(&[IntegrationAgent::Codex])
    };
    assert_eq!(
        plan(IntegrationTask::Setup, &project, &machine).err(),
        Some(IntegrationError::NoRepository)
    );
    std::fs::create_dir_all(scratch.0.join("repo/.git"))?;
    let report = apply(plan(IntegrationTask::Setup, &project, &machine)?);
    assert_eq!(report.scope, IntegrationScope::Project);
    assert_eq!(
        report.items[0].path,
        scratch.0.join("repo/.agents/skills/krad/SKILL.md")
    );
    assert!(report.items[0].path.exists());
    Ok(())
}

#[test]
fn setup_without_agents_takes_the_detected_ones() -> TestResult {
    let scratch = Scratch::new("detect")?;
    let machine = scratch.machine();
    let shared = chosen_agents(IntegrationTask::Setup, &Options::default(), &machine);
    assert_eq!(
        shared,
        vec![IntegrationAgent::Codex, IntegrationAgent::Opencode]
    );
    std::fs::create_dir_all(scratch.0.join("home/.claude"))?;
    assert_eq!(
        chosen_agents(IntegrationTask::Setup, &Options::default(), &machine),
        vec![IntegrationAgent::Claude]
    );
    assert_eq!(
        chosen_agents(IntegrationTask::Status, &Options::default(), &machine),
        IntegrationAgent::ALL.to_vec()
    );
    Ok(())
}

#[test]
fn the_report_prints_as_json_with_its_states() -> TestResult {
    let scratch = Scratch::new("json")?;
    let report = plan(
        IntegrationTask::Status,
        &options(&[IntegrationAgent::Claude]),
        &scratch.machine(),
    )?;
    let line = serde_json::to_string(&report)?;
    assert!(line.starts_with(r#"{"task":"status","scope":"user","dry_run":false,"agents":[{"agent":"claude","detected":false}"#));
    assert!(line.contains(r#""kind":"skill","agents":["claude"]"#));
    assert!(line.contains(r#""state":"missing"}"#));
    Ok(())
}

#[test]
fn the_verb_parses_its_tasks_and_flags() {
    assert_eq!(run(&args(&["list"])), None);
    let parsed = parse(&args(&[
        "setup",
        "--agent",
        "codex",
        "--agent",
        "codex",
        "--project",
        "--dry-run",
        "--json",
    ]));
    assert_eq!(
        parsed,
        Ok((
            IntegrationTask::Setup,
            Options {
                agents: vec![IntegrationAgent::Codex],
                project: true,
                dry_run: true,
                force: Force::Keep,
                json: true,
            }
        ))
    );
    assert_eq!(parse(&args(&[])), Err(IntegrationError::Usage));
    assert_eq!(parse(&args(&["install"])), Err(IntegrationError::Usage));
    assert!(matches!(
        parse(&args(&["setup", "--agent", "pi"])),
        Err(IntegrationError::UnknownAgent(_))
    ));
}

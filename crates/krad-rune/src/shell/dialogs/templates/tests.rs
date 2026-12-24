use super::*;
use crate::{
    runtime::bridge::Bridge,
    shell::{commands, Profile},
    test_support::press,
    Page, State, WINDOW,
};
use krad_domain::{EnvironmentData, EnvironmentName, RuntimeState};
use rune::{Env, Key, KeyEvent, Mods, Runtime};
use std::{
    error::Error,
    fs,
    time::{Duration, Instant},
};

const FILE: &str = "repo/.krad-ade/templates/new.json";
type Result<T> = std::result::Result<T, Box<dyn Error>>;

fn wait(rt: &mut Runtime<State>) {
    let start = Instant::now();
    loop {
        rt.update(|s, tx| {
            s.home.poll(tx);
        });
        rt.frame(0.01);
        let home = &rt.state.home;
        if home.bridge.connected()
            && !home.templates.pending()
            && !matches!(home.templates.catalog, Load::Pending(_))
        {
            return;
        }
        assert!(start.elapsed() < Duration::from_secs(15));
        std::thread::sleep(Duration::from_millis(5));
    }
}

fn app(dir: &std::path::Path) -> Result<(Runtime<State>, crate::runtime::connection::Connection)> {
    let mut env = EnvironmentData::empty(EnvironmentName::new("office".into()));
    env.add_group(dir.join("repo").canonicalize()?, None);
    fs::write(
        krad_store::LayoutFile::State.path_in(dir),
        serde_json::to_vec(&RuntimeState {
            environments: vec![env.clone()],
            ..Default::default()
        })?,
    )?;
    let conn = crate::runtime::connection::connect_in(dir)?.ok_or("busy")?;
    let mut s = State::default();
    s.home.bridge = Bridge::for_client(conn.client.clone())?;
    s.home.profile = Load::Ready(Profile {
        environments: vec![env.into()],
        ..Profile::default()
    });
    s.home.start_chat.draft.replace_text("Keep this");
    let mut rt = Runtime::new(s, crate::view, WINDOW, Env::new(true, 1.));
    rt.set_strict_keys(true);
    rt.set_system_reduced_motion(true);
    rt.frame(0.);
    wait(&mut rt);
    Ok((rt, conn))
}

#[test]
fn preview_cancel_and_confirm_from_the_palette() -> Result<()> {
    let dir = crate::features::palette::TestProject::new("preview-template", &[FILE])?;
    fs::write(
        dir.0.join(FILE),
        r#"{"format":1,"name":"Explore","session_name":"Triage","harness":"Gateway"}"#,
    )?;
    let (mut rt, conn) = app(&dir.0)?;
    let file = krad_store::LayoutFile::State.path_in(&dir.0);
    let original = fs::read(&file)?;
    press(&mut rt, "Workspaces");
    press(&mut rt, TEMPLATES);
    wait(&mut rt);
    press(&mut rt, "template-0");
    assert!(rt.find("template-preview").is_some());
    press(&mut rt, CANCEL);
    wait(&mut rt);
    assert_eq!(fs::read(file)?, original);
    rt.update(commands::open_palette);
    rt.frame(0.);
    for key in [Key::Text(TEMPLATES.into()), Key::Enter] {
        rt.key(KeyEvent {
            key,
            mods: Mods::NONE,
        });
        rt.frame(0.01);
    }
    wait(&mut rt);
    press(&mut rt, "template-0");
    press(&mut rt, "Start session");
    wait(&mut rt);
    let home = &rt.state.home;
    assert!(home.menu == Menu::Closed, "{:?}", home.templates.problem);
    assert_eq!(home.start_chat.draft.text, "Keep this");
    assert_eq!(rt.state.page, Page::Session);
    assert_eq!(
        home.group().ok_or("missing group")?.sessions[0].title,
        "Triage"
    );
    drop(rt);
    drop(conn);
    let (layout, _) = crate::runtime::profile::read_layout(&dir.0)?;
    assert_eq!(layout.state.environments[0].sessions.len(), 1);
    Ok(())
}

#[test]
#[cfg(unix)]
fn issue_preview_creates_the_requested_worktree_only_after_confirmation() -> Result<()> {
    use crate::shell::workspace::tests::git;
    use krad_domain::review::IssueNumber;
    let dir = crate::features::palette::TestProject::new("issue-template", &[FILE])?;
    fs::write(
        dir.0.join(FILE),
        r##"{"format":1,"name":"Issue","harness":"ClaudeCode","model":"sonnet","worktree":{"branch":"issue-{{issue.number}}-{{issue.slug}}"},"session_name":"#{{issue.number}} {{issue.title}}","prompt":"Fix {{issue.url}} on {{branch}}"}"##,
    )?;
    let root = dir.0.join("repo").canonicalize()?;
    git(&root, &["init"])?;
    git(&root, &["commit", "--allow-empty", "-m", "base"])?;
    let program = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../krad-runtime/tests/fixtures/fake-harness/claude-bullets")
        .canonicalize()?;
    let mut settings = krad_domain::Settings::default();
    settings.harness_commands.insert(
        krad_domain::AgentPreset::ClaudeCode,
        program.to_string_lossy().into_owned(),
    );
    fs::write(
        krad_store::settings_file_in(&dir.0),
        serde_json::to_vec(&settings)?,
    )?;
    let (mut rt, conn) = app(&dir.0)?;
    press(&mut rt, "Workspaces");
    press(&mut rt, TEMPLATES);
    wait(&mut rt);
    press(&mut rt, "template-0");
    rt.update(|s, _| {
        s.home.templates.issues = Load::Ready(vec![Issue {
            number: IssueNumber(42),
            title: "Broken link".into(),
            web_url: "https://example.invalid/42".into(),
            ..Issue::default()
        }]);
    });
    rt.frame(0.01);
    press(&mut rt, "issue-0");
    let plan = rt.state.home.templates.plan.as_ref().ok_or("no preview")?;
    assert_eq!(
        plan.launch.prompt.as_deref(),
        Some("Fix https://example.invalid/42 on issue-42-broken-link")
    );
    assert_eq!(plan.choice.model, krad_domain::ModelId::parse("sonnet"));
    let tree = krad_repo::worktree_path(&root, "issue-42-broken-link");
    press(&mut rt, "Back");
    assert!(!tree.exists());
    press(&mut rt, "issue-0");
    press(&mut rt, "Start and send");
    wait(&mut rt);
    assert!(
        rt.state.home.menu == Menu::Closed,
        "{:?}",
        rt.state.home.templates.problem
    );
    let group = rt.state.home.group().ok_or("missing tree")?;
    assert_eq!(group.root, tree);
    assert_eq!(group.sessions[0].title, "#42 Broken link");
    assert_eq!(
        git(&tree, &["branch", "--show-current"])?.trim(),
        "issue-42-broken-link"
    );
    let deadline = Instant::now() + Duration::from_secs(15);
    loop {
        let snapshot = conn
            .client
            .handle()
            .snapshot(krad_protocol::Scope::Runtime)
            .wait_timeout(Duration::from_secs(5))?;
        let nodes = &snapshot.environments[0].nodes;
        assert_eq!(nodes.len(), 1);
        if nodes[0].resume.is_some() {
            break;
        }
        assert!(Instant::now() < deadline, "the fake agent never answered");
        std::thread::sleep(Duration::from_millis(20));
    }
    Ok(())
}

#[test]
fn broken_template_and_stale_project_cannot_start_a_chat() -> Result<()> {
    let dir = crate::features::palette::TestProject::new(
        "bad-template",
        &[FILE, "repo/.krad-ade/templates/bad.json"],
    )?;
    fs::write(
        dir.0.join(FILE),
        r#"{"format":1,"name":"Explore","harness":"Gateway"}"#,
    )?;
    let (mut rt, _conn) = app(&dir.0)?;
    let file = krad_store::LayoutFile::State.path_in(&dir.0);
    let original = fs::read(&file)?;
    press(&mut rt, "Workspaces");
    press(&mut rt, TEMPLATES);
    wait(&mut rt);
    press(&mut rt, "template-0");
    assert!(rt.state.home.templates.plan.is_none());
    press(&mut rt, "template-1");
    rt.update(|s, _| s.home.templates.project = None);
    rt.frame(0.);
    press(&mut rt, "Start session");
    assert_eq!(rt.state.home.templates.problem.as_deref(), Some(STALE));
    assert_eq!(fs::read(file)?, original);
    Ok(())
}

#[test]
fn direct_issue_action_reports_an_unavailable_host_without_writes() -> Result<()> {
    let dir = crate::features::palette::TestProject::new("issue-no-host", &["repo/main.rs"])?;
    let (mut rt, _conn) = app(&dir.0)?;
    let file = krad_store::LayoutFile::State.path_in(&dir.0);
    let original = fs::read(&file)?;
    press(&mut rt, "Workspaces");
    press(&mut rt, ISSUES);
    let deadline = Instant::now() + Duration::from_secs(10);
    while matches!(rt.state.home.templates.issues, Load::Pending(_)) {
        wait(&mut rt);
        assert!(Instant::now() < deadline);
        std::thread::sleep(Duration::from_millis(10));
    }
    assert!(
        matches!(&rt.state.home.templates.issues, Load::Failed(message) if !message.is_empty())
    );
    assert!(rt.find("Start and send").is_none());
    press(&mut rt, CANCEL);
    assert_eq!(fs::read(file)?, original);
    Ok(())
}

#[test]
#[cfg(unix)]
fn terminal_agent_requires_confirmation_and_receives_the_prompt_in_its_worktree() -> Result<()> {
    use crate::shell::workspace::tests::git;
    let dir = crate::features::palette::TestProject::new("agent-composer", &[FILE])?;
    let root = dir.0.join("repo").canonicalize()?;
    git(&root, &["init"])?;
    git(&root, &["commit", "--allow-empty", "-m", "base"])?;
    let mut rt = agent_app(&dir.0)?;
    cancel_agent_shortcut(&mut rt);
    rt.update(commands::open_palette);
    rt.frame(0.);
    for key in [Key::Text(agent::TITLE.into()), Key::Enter] {
        rt.key(KeyEvent {
            key,
            mods: Mods::NONE,
        });
        rt.frame(0.01);
    }
    assert!(rt.state.home.templates.agent.open);
    assert!(rt
        .state
        .home
        .bridge
        .terminal_agents()
        .any(|a| a == krad_domain::AgentPreset::ClaudeCode));
    rt.settle_all();
    rt.frame(0.);
    press(&mut rt, "Claude Code");
    for (field, value) in [
        ("What should the agent do?", "Fix the broken link today"),
        ("Model ID", "test-model"),
    ] {
        press(&mut rt, field);
        rt.key(KeyEvent {
            key: Key::Text(value.into()),
            mods: Mods::NONE,
        });
        rt.frame(0.01);
    }
    press(&mut rt, "New worktree");
    let tree = krad_repo::worktree_path(&root, "fix-the-broken-link");
    assert!(!tree.exists());
    assert!(rt
        .state
        .home
        .group()
        .is_some_and(|group| group.sessions.is_empty()));
    press(&mut rt, "Start agent");
    wait(&mut rt);
    assert!(
        rt.state.home.menu == Menu::Closed,
        "{:?}",
        rt.state.home.templates.problem
    );
    let group = rt.state.home.group().ok_or("missing agent session")?;
    assert_eq!(group.root, tree);
    assert_eq!(
        group.sessions[0].panes[0].kind,
        krad_domain::NodeKind::Terminal
    );
    let deadline = Instant::now() + Duration::from_secs(30);
    let expected = "--model\ntest-model\nFix the broken link today\n";
    let received = || fs::read_to_string(tree.join("agent-args")).unwrap_or_default();
    while received() != expected {
        assert!(Instant::now() < deadline, "agent received {:?}", received());
        std::thread::sleep(Duration::from_millis(15));
    }
    check_agent_focus(&mut rt, &tree);
    assert!(!root.join("agent-args").exists());
    assert_eq!(rt.state.home.start_chat.draft.text, "Keep this");
    Ok(())
}

#[cfg(unix)]
fn cancel_agent_shortcut(rt: &mut Runtime<State>) {
    rt.set_key_platform(rune::KeyPlatform::Mac);
    rt.update(|s, tx| {
        assert!(crate::on_key(
            s,
            &KeyEvent {
                key: Key::Command('n'),
                mods: Mods {
                    cmd: true,
                    alt: true,
                    ..Mods::NONE
                }
            },
            tx
        ));
    });
    rt.frame(0.);
    assert!(rt.find("Start agent").is_none());
    press(rt, CANCEL);
    wait(rt);
    assert_eq!(rt.state.home.start_chat.draft.text, "Keep this");
}

#[cfg(unix)]
fn check_agent_focus(rt: &mut Runtime<State>, tree: &std::path::Path) {
    use crate::{features::session::terminal::INPUT_KEY, test_support::focused};
    let deadline = Instant::now() + Duration::from_secs(8);
    while rt.find(INPUT_KEY).is_none() || rt.find("session-status").is_some() {
        wait(rt);
        assert!(Instant::now() < deadline, "terminal never became live");
        std::thread::sleep(Duration::from_millis(10));
    }
    assert_eq!(focused(rt).as_deref(), Some(INPUT_KEY));
    for key in [Key::Text("hello".into()), Key::Enter] {
        rt.key(KeyEvent {
            key,
            mods: Mods::NONE,
        });
        wait(rt);
    }
    while fs::read_to_string(tree.join("agent-input"))
        .unwrap_or_default()
        .trim()
        != "hello"
    {
        wait(rt);
        assert!(
            Instant::now() < deadline,
            "first line did not reach the agent"
        );
        std::thread::sleep(Duration::from_millis(10));
    }
}

#[cfg(unix)]
fn agent_app(dir: &std::path::Path) -> Result<Runtime<State>> {
    let mut settings = krad_domain::Settings::default();
    let script = dir.join("test-agent.sh");
    fs::write(
        &script,
        r#"if [ "$1" = "--model" ]; then printf '%s\n' "$@" > agent-args; read -r answer; echo "$answer" > agent-input; fi"#,
    )?;
    settings.harness_commands.insert(
        krad_domain::AgentPreset::ClaudeCode,
        format!("/bin/sh '{}'", script.display()),
    );
    fs::write(dir.join("settings.json"), serde_json::to_vec(&settings)?)?;
    let (mut rt, conn) = app(dir)?;
    rt.state.home.bridge = Bridge::for_connection(conn)?;
    let start = Instant::now();
    while rt.state.home.bridge.terminal_agents().next().is_none() {
        wait(&mut rt);
        assert!(start.elapsed() < Duration::from_secs(8));
        std::thread::sleep(Duration::from_millis(12));
    }

    Ok(rt)
}

#[cfg(unix)]
#[path = "docs_tests.rs"]
mod documentation;

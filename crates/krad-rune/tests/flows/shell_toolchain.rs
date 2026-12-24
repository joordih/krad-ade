use super::*;
use crate::{
    features::palette::TestProject,
    features::settings as live_settings,
    runtime::bridge::Bridge,
    shell::{commands, Profile},
    test_support::press,
    WINDOW,
};
use krad_domain::{EnvironmentData, EnvironmentName, RuntimeState, Settings};
use rune::{Env, KeyEvent, Mods, Runtime};
use std::{
    error::Error,
    fs,
    path::Path,
    time::{Duration, Instant},
};

type Result<T> = std::result::Result<T, Box<dyn Error>>;

fn wait(rt: &mut Runtime<State>, done: impl Fn(&Runtime<State>) -> bool) -> Result<()> {
    let start = Instant::now();
    loop {
        rt.update(|s, tx| {
            s.home.poll(tx);
        });
        rt.frame(0.01);
        if done(rt) {
            return Ok(());
        }
        if start.elapsed() > Duration::from_secs(12) {
            return Err("editor did not settle".into());
        }
        std::thread::sleep(Duration::from_millis(10));
    }
}

fn app(dir: &Path) -> Result<Runtime<State>> {
    let root = dir.join("project").canonicalize()?;
    let mut env = EnvironmentData::empty(EnvironmentName::new("office".into()));
    env.add_group(root, None);
    fs::write(
        krad_store::LayoutFile::State.path_in(dir),
        serde_json::to_vec(&RuntimeState {
            environments: vec![env.clone()],
            ..Default::default()
        })?,
    )?;
    let mut s = State::default();
    s.home.profile = Load::Ready(Profile {
        environments: vec![env.into()],
        ..Profile::default()
    });
    s.home.settings = Load::Ready(live_settings::Model::from_settings(Settings::default()));
    s.home.bridge =
        Bridge::for_connection(crate::runtime::connection::connect_in(dir)?.ok_or("busy")?)?;
    s.home.navigate(Page::Editor);
    let mut rt = Runtime::new(s, crate::view, WINDOW, Env::new(true, 1.));
    rt.set_strict_keys(true);
    rt.set_system_reduced_motion(true);
    rt.frame(0.);
    wait(&mut rt, |rt| {
        rt.state.home.editor.toolchain_search().is_some() && rt.find("editor-node-0").is_some()
    })?;
    Ok(rt)
}

fn command(rt: &mut Runtime<State>, query: &str) {
    rt.update(commands::open_palette);
    rt.frame(0.);
    for key in [Key::Text(query.into()), Key::Enter] {
        rt.key(KeyEvent {
            key,
            mods: Mods::NONE,
        });
        rt.frame(0.01);
    }
    assert!(!rt.state.palette.open);
}

#[cfg(unix)]
fn open(rt: &mut Runtime<State>) -> Result<()> {
    command(rt, SELECT);
    wait(rt, |rt| rt.find(AUTO).is_some())
}

#[test]
#[cfg(unix)]
fn selecting_the_local_python_environment_only_changes_its_own_scope() -> Result<()> {
    let dir = TestProject::new(
        "tools",
        &[
            "project/lib/main.py",
            "project/lib/pyproject.toml",
            "project/lib/.venv/pyvenv.cfg",
            "project/lib/.venv/bin/python",
        ],
    )?;
    let view = krad_store::LayoutFile::View.path_in(&dir.0);
    let original = br#"{"other":{"saved":42}}"#;
    fs::write(&view, original)?;
    let mut rt = app(&dir.0)?;
    let root = dir.0.join("project").canonicalize()?;
    rt.update(|s, _| {
        s.home
            .editor
            .open_project_file(&root, "lib/main.py".into(), &s.home.drafts);
    });
    rt.frame(0.);
    open(&mut rt)?;
    press(&mut rt, CANCEL);
    assert_eq!(fs::read(&view)?, original);
    open(&mut rt)?;
    let Load::Ready(options) = &rt.state.home.toolchain.options else {
        return Err("missing options".into());
    };
    let scope = options.scope.clone();
    assert_eq!(scope.folder(), root.join("lib"));
    let binary = root.join("lib/.venv/bin/python");
    let index = options
        .candidates
        .iter()
        .position(|t| t.path() == Some(&binary))
        .ok_or("missing local environment")?;
    press(&mut rt, &format!("toolchain-{index}"));
    wait(&mut rt, |rt| rt.state.home.menu == Menu::Closed)?;
    let (json, choices) = crate::features::editor::toolchains::preferences(&dir.0)?;
    assert_eq!(json["other"]["saved"], 42);
    assert!(
        matches!(choices.selection(&scope), ToolchainSelection::Chosen(ref tool) if tool.path()==Some(&binary))
    );
    let mut other = scope.clone();
    other.project_folder = krad_domain::ProjectFolder::default();
    assert_eq!(choices.selection(&other), ToolchainSelection::Auto);
    open(&mut rt)?;
    press(&mut rt, AUTO);
    wait(&mut rt, |rt| rt.state.home.menu == Menu::Closed)?;
    assert!(crate::features::editor::toolchains::preferences(&dir.0)?
        .1
        .is_empty());
    Ok(())
}

#[test]
fn close_file_viewer_preserves_pinned_tabs() -> Result<()> {
    let dir = TestProject::new("close-viewer", &["project/a.txt", "project/b.txt"])?;
    let mut rt = app(&dir.0)?;
    press(&mut rt, "editor-node-0");
    press(&mut rt, "editor-node-0");
    press(&mut rt, "editor-node-1");
    assert_eq!(
        rt.state.home.editor.selected_path(),
        Some(Path::new("b.txt"))
    );
    command(&mut rt, "Close file viewer");
    assert_eq!(
        rt.state.home.editor.selected_path(),
        Some(Path::new("a.txt"))
    );
    assert!(!rt.state.home.editor.has_viewer(&rt.state.home.drafts));
    Ok(())
}

#[test]
#[cfg(unix)]
fn browsing_a_python_folder_requires_explicit_version_check_and_selection() -> Result<()> {
    use std::os::unix::fs::PermissionsExt;
    let dir = TestProject::new("tools-entered", &["project/main.py", "custom/bin/python"])?;
    let python = dir.0.join("custom/bin/python");
    fs::write(
        &python,
        "#!/bin/sh\ntouch \"$0.checked\"\necho 'Python 3.12.1'\n",
    )?;
    fs::set_permissions(&python, fs::Permissions::from_mode(0o755))?;
    let checked = python.with_extension("checked");
    let mut rt = app(&dir.0)?;
    press(&mut rt, "editor-node-0");
    open(&mut rt)?;
    press(&mut rt, BROWSE);
    rt.resolve_file_dialog(Some(dir.0.join("custom").canonicalize()?))?;
    rt.frame(0.);
    assert!(!checked.exists());
    press(&mut rt, CHECK);
    wait(&mut rt, |rt| {
        !matches!(rt.state.home.toolchain.options, Load::Pending(_))
    })?;
    assert!(checked.exists());
    let Load::Ready(options) = &rt.state.home.toolchain.options else {
        return Err("missing checked tool".into());
    };
    assert_eq!(
        options.entered.as_ref().and_then(Toolchain::path),
        Some(python.canonicalize()?.as_path())
    );
    press(&mut rt, CANCEL);
    assert!(!krad_store::LayoutFile::View.path_in(&dir.0).exists());
    Ok(())
}

#[test]
#[cfg(unix)]
fn rescan_cannot_overwrite_a_newer_profile_format() -> Result<()> {
    let dir = TestProject::new(
        "tools-future",
        &[
            "project/main.py",
            "project/.venv/pyvenv.cfg",
            "project/.venv/bin/python",
        ],
    )?;
    let view = krad_store::LayoutFile::View.path_in(&dir.0);
    let mut rt = app(&dir.0)?;
    press(&mut rt, "editor-node-0");
    open(&mut rt)?;
    let future =
        serde_json::to_vec(&serde_json::json!({"version":krad_domain::LAYOUT_SCHEMA_VERSION+1}))?;
    fs::write(&view, &future)?;
    press(&mut rt, "toolchain-0");
    wait(&mut rt, |rt| rt.find("toolchain-error").is_some())?;
    press(&mut rt, SCAN);
    wait(&mut rt, |rt| {
        matches!(rt.state.home.toolchain.options, Load::Failed(_))
    })?;
    assert_eq!(fs::read(view)?, future);
    assert!(rt.find(AUTO).is_none());
    Ok(())
}

#[test]
#[cfg(unix)]
fn activation_is_saved_only_after_choosing_a_project_override() -> Result<()> {
    use krad_domain::GroupActivation;
    let dir = TestProject::new("shell-choice", &["project/main.py"])?;
    if !crate::features::session::terminal::start::can_activate(&dir.0) {
        return Ok(());
    }
    let mut rt = app(&dir.0)?;
    let file = krad_store::LayoutFile::State.path_in(&dir.0);
    let initial = fs::read(&file)?;
    press(&mut rt, "Workspaces");
    press(&mut rt, crate::shell::activation::TITLE);
    wait(&mut rt, |rt| rt.find("activation-On").is_some())?;
    press(&mut rt, "Done");
    assert_eq!(fs::read(&file)?, initial);
    command(&mut rt, crate::shell::activation::TITLE);
    for (key, mode) in [
        ("activation-On", GroupActivation::On),
        ("activation-Off", GroupActivation::Off),
        ("activation-Use Settings", GroupActivation::Inherit),
    ] {
        wait(&mut rt, |rt| rt.find(key).is_some())?;
        press(&mut rt, key);
        wait(&mut rt, |rt| {
            rt.find(key).is_some()
                && crate::runtime::profile::read_layout(&dir.0).is_ok_and(|(layout, _)| {
                    layout.state.environments[0].groups[0].activation == mode
                })
        })?;
    }
    press(&mut rt, "Done");
    assert!(rt.state.home.menu == Menu::Closed);
    Ok(())
}

#[test]
fn reload_from_tree_and_palette_keeps_the_draft_and_refreshes_git() -> Result<()> {
    use crate::shell::workspace::tests::git;
    let dir = TestProject::new("reload-workspace", &["project/a.txt"])?;
    let root = dir.0.join("project");
    let path = Path::new("a.txt");
    git(&root, &["init", "-b", "main"])?;
    git(&root, &["add", "a.txt"])?;
    git(&root, &["commit", "-m", "original"])?;
    let mut rt = app(&dir.0)?;
    press(&mut rt, "editor-node-0");
    rt.update(|s, _| s.home.drafts.edit(path));
    wait(&mut rt, |rt| rt.state.home.drafts.cursor(path).is_some())?;
    press(&mut rt, "source-a.txt");
    rt.key(KeyEvent {
        key: Key::Text("unsaved".into()),
        mods: Mods::NONE,
    });
    rt.frame(0.);
    let draft = rt
        .state
        .home
        .drafts
        .cursor(path)
        .ok_or("missing draft")?
        .0
        .text
        .clone();
    assert!(draft.contains("unsaved"));
    fs::write(root.join(path), "external change")?;
    fs::write(root.join("b.txt"), "new")?;
    press(&mut rt, crate::features::editor::RELOAD);
    wait(&mut rt, |rt| {
        rt.find("editor-node-1").is_some() && rt.state.home.editor.git_statuses.contains_key(path)
    })?;
    fs::remove_file(root.join("b.txt"))?;
    command(&mut rt, crate::features::editor::RELOAD);
    wait(&mut rt, |rt| rt.find("editor-node-1").is_none())?;
    assert_eq!(rt.state.home.editor.selected_path(), Some(path));
    assert_eq!(
        rt.state
            .home
            .drafts
            .cursor(path)
            .ok_or("draft was lost")?
            .0
            .text,
        draft
    );
    assert_eq!(fs::read_to_string(root.join(path))?, "external change");
    Ok(())
}

#[test]
fn reload_repeats_only_submitted_project_searches() -> Result<()> {
    let dir = TestProject::new("reload-search", &["project/a.txt"])?;
    let mut rt = app(&dir.0)?;
    press(&mut rt, "Find in files");
    let key = |rt: &mut Runtime<State>, key| {
        rt.key(KeyEvent {
            key,
            mods: Mods::NONE,
        });
        rt.frame(0.);
    };
    key(&mut rt, Key::Text("needle".into()));
    fs::write(dir.0.join("project/b.txt"), "needle")?;
    command(&mut rt, crate::features::editor::RELOAD);
    wait(&mut rt, |rt| rt.find("editor-search-input").is_some())?;
    assert!(rt.find("editor-match-0").is_none());
    key(&mut rt, Key::Enter);
    wait(&mut rt, |rt| rt.find("editor-match-0").is_some())?;
    fs::write(dir.0.join("project/c.txt"), "needle")?;
    command(&mut rt, crate::features::editor::RELOAD);
    wait(&mut rt, |rt| rt.find("editor-match-1").is_some())?;
    press(&mut rt, "Back to files");
    wait(&mut rt, |rt| rt.find("editor-node-2").is_some())?;
    Ok(())
}

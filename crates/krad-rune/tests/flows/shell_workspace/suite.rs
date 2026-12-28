use super::*;
use crate::{
    runtime::bridge::Bridge,
    shell::{commands, Profile},
    test_support::focused,
    test_support::press,
    WINDOW,
};
use krad_domain::{EnvironmentData, EnvironmentName, RuntimeState};
use rune::{Env, KeyEvent, Mods, Runtime};
use std::time::{Duration, Instant};

fn wait(rt: &mut Runtime<State>) {
    let start = Instant::now();
    loop {
        rt.update(|s, tx| {
            s.home.poll(tx);
        });
        rt.frame(0.01);
        if rt.state.home.bridge.connected() && !rt.state.home.folder.pending() {
            return;
        }
        assert!(start.elapsed() < Duration::from_secs(10));
        std::thread::sleep(Duration::from_millis(5));
    }
}

fn open_form(rt: &mut Runtime<State>, title: &str) {
    rt.update(commands::open_palette);
    rt.frame(0.);
    for key in [Key::Text(title.into()), Key::Enter] {
        rt.key(KeyEvent {
            key,
            mods: Mods::default(),
        });
        rt.frame(0.01);
    }
    assert_eq!(focused(rt).as_deref(), Some(PATH));
}

fn choose(rt: &mut Runtime<State>, title: &str) {
    open_form(rt, title);
    press(rt, BROWSE);
    assert_eq!(
        rt.file_dialog().map(|(kind, _)| kind),
        Some(rune::FileDialogKind::Folder)
    );
}

#[test]
fn palette_folder_actions_only_persist_confirmed_projects() -> Result<(), Box<dyn std::error::Error>>
{
    let dir = crate::features::palette::TestProject::new(
        "workspace-folders",
        &["first/main.rs", "second/main.rs"],
    )?;
    let first = dir.0.join("first").canonicalize()?;
    let second = dir.0.join("second").canonicalize()?;
    let env = EnvironmentData::empty(EnvironmentName::new("office".into()));
    let file = krad_store::LayoutFile::State.path_in(&dir.0);
    let bytes = serde_json::to_vec(&RuntimeState {
        environments: vec![env.clone()],
        ..RuntimeState::default()
    })?;
    std::fs::write(&file, &bytes)?;
    let conn = crate::runtime::connection::connect_in(&dir.0)?.ok_or("busy")?;
    let mut state = State::default();
    state.home.bridge = Bridge::for_client(conn.client.clone())?;
    state.home.profile = Load::Ready(Profile {
        environments: vec![env.into()],
        ..Profile::default()
    });
    state.home.start_chat.draft.replace_text("Keep this");
    let mut rt = Runtime::new(state, crate::view, WINDOW, Env::new(true, 1.));
    rt.set_strict_keys(true);
    rt.set_system_reduced_motion(true);
    rt.frame(0.);
    wait(&mut rt);
    choose(&mut rt, NEW);
    rt.resolve_file_dialog(Some(second.clone()))?;
    rt.frame(0.01);
    press(&mut rt, BROWSE);
    assert_eq!(
        rt.file_dialog()
            .and_then(|(_, opts)| opts.directory.as_ref()),
        Some(&second)
    );
    rt.resolve_file_dialog(None)?;
    rt.frame(0.01);
    press(&mut rt, "Cancel");
    assert_eq!(std::fs::read(&file)?, bytes);
    assert_eq!(rt.state.home.start_chat.draft.text, "Keep this");
    for (title, root) in [(ADD, &first), (NEW, &second)] {
        choose(&mut rt, title);
        rt.resolve_file_dialog(Some(root.clone()))?;
        rt.frame(0.01);
        press(&mut rt, "Open folder");
        wait(&mut rt);
        assert_eq!(&rt.state.home.group().ok_or("missing group")?.root, root);
    }
    drop(rt);
    drop(conn);
    let (layout, _) = crate::runtime::profile::read_layout(&dir.0)?;
    let saved = layout.state.environments;
    assert_eq!(saved.len(), 2);
    assert_eq!(saved[0].name.as_str(), "office");
    assert_eq!(saved[0].groups[0].root, first);
    assert_eq!(saved[1].groups[0].root, second);
    Ok(())
}

pub(in crate::shell) fn git(
    root: &std::path::Path,
    args: &[&str],
) -> Result<String, Box<dyn std::error::Error>> {
    let output = std::process::Command::new("git")
        .current_dir(root)
        .args([
            "-c",
            "user.name=Rune",
            "-c",
            "user.email=rune@example.invalid",
            "-c",
            "commit.gpgsign=false",
        ])
        .args(args)
        .output()?;
    if !output.status.success() {
        return Err(String::from_utf8_lossy(&output.stderr).into_owned().into());
    }
    Ok(String::from_utf8(output.stdout)?.trim().to_owned())
}

#[test]
fn worktree_opens_a_new_branch_and_persists_its_origin_only_after_confirmation(
) -> Result<(), Box<dyn std::error::Error>> {
    let dir =
        crate::features::palette::TestProject::new("workspace-worktree", &["repo/src/main.rs"])?;
    let repo = dir.0.join("repo").canonicalize()?;
    git(&repo, &["init", "-q", "-b", "main"])?;
    git(&repo, &["add", "src/main.rs"])?;
    git(&repo, &["commit", "-qm", "base"])?;
    let custom = repo.parent().ok_or("missing parent")?.join("trees");
    let mut settings = krad_domain::Settings::default();
    settings.worktrees.folder = krad_domain::WorktreeFolder::Custom(custom.clone());
    settings.worktrees.branch_prefix = krad_domain::BranchPrefix::from("rune/");
    std::fs::write(
        krad_store::settings_file_in(&dir.0),
        serde_json::to_vec(&settings)?,
    )?;
    git(&repo, &["branch", "rune/main"])?;
    let mut env = EnvironmentData::empty(EnvironmentName::new("office".into()));
    env.add_group(repo.join("src"), None);
    let file = krad_store::LayoutFile::State.path_in(&dir.0);
    let bytes = serde_json::to_vec(&RuntimeState {
        environments: vec![env.clone()],
        ..RuntimeState::default()
    })?;
    std::fs::write(&file, &bytes)?;
    let conn = crate::runtime::connection::connect_in(&dir.0)?.ok_or("busy")?;
    let mut state = State::default();
    state.home.bridge = Bridge::for_connection(conn)?;
    state.home.profile = Load::Ready(Profile {
        environments: vec![env.into()],
        ..Profile::default()
    });
    let mut rt = Runtime::new(state, crate::view, WINDOW, Env::new(true, 1.));
    rt.set_strict_keys(true);
    rt.set_system_reduced_motion(true);
    rt.frame(0.);
    let start = Instant::now();
    while !rt
        .state
        .home
        .folder_actions()
        .any(|a| a == FolderAction::NewWorktree)
    {
        wait(&mut rt);
        assert!(start.elapsed() < Duration::from_secs(10));
        std::thread::sleep(Duration::from_millis(5));
    }
    press(&mut rt, "Workspaces");
    press(&mut rt, WORKTREE);
    assert!(rt.find(BROWSE).is_none());
    press(&mut rt, "Cancel");
    assert_eq!(std::fs::read(&file)?, bytes);
    open_form(&mut rt, "New worktree");
    for name in ["../bad", "main"] {
        rt.update(|s, _| s.home.folder.path.replace_text(name));
        rt.frame(0.);
        press(&mut rt, CREATE);
        wait(&mut rt);
        assert!(rt.find("folder-error").is_some());
        assert_eq!(std::fs::read(&file)?, bytes);
    }
    rt.update(|s, _| s.home.folder.path.replace_text("feature"));
    rt.frame(0.);
    press(&mut rt, CREATE);
    wait(&mut rt);
    let target = custom.join("repo/feature");
    assert_eq!(rt.state.home.group().ok_or("missing group")?.root, target);
    assert_eq!(rt.state.home.page, Page::NewChat);
    assert_eq!(git(&target, &["branch", "--show-current"])?, "rune/feature");
    assert_eq!(git(&repo, &["branch", "--show-current"])?, "main");
    assert_eq!(
        git(&repo, &["rev-parse", "HEAD"])?,
        git(&target, &["rev-parse", "HEAD"])?
    );
    drop(rt);
    let start = Instant::now();
    loop {
        if let Some(reopened) = crate::runtime::connection::connect_in(&dir.0)? {
            drop(reopened);
            break;
        }
        assert!(start.elapsed() < Duration::from_secs(10));
        std::thread::sleep(Duration::from_millis(5));
    }
    let (layout, _) = crate::runtime::profile::read_layout(&dir.0)?;
    let groups = &layout.state.environments[0].groups;
    assert_eq!(groups.len(), 2);
    let group = groups
        .iter()
        .find(|group| group.root == target)
        .ok_or("missing worktree")?;
    let origin = group.worktree.as_ref().ok_or("missing origin")?;
    assert_eq!(origin.repo_root, repo);
    assert_eq!(origin.branch, "rune/feature");
    Ok(())
}

mod removal;

#[test]
fn branch_collisions_show_the_effective_name_only_for_worktrees() {
    let message = "Preparing worktree\nfatal: a branch named 'rune/topic' already exists\n";
    assert_eq!(
        folder_error(message, true),
        "Branch ‘rune/topic’ already exists. Choose a different worktree name."
    );
    assert_eq!(folder_error(message, false), message);
    assert_eq!(folder_error("Permission denied", true), "Permission denied");
}

#[test]
fn a_wsl_form_offers_distributions_and_keeps_linux_paths() -> Result<(), Box<dyn std::error::Error>>
{
    rune::ensure_el_hooks();
    let ubuntu: WslDistro = "Ubuntu".parse()?;
    let debian: WslDistro = "Debian".parse()?;
    let mut state = State::default();
    state.home.menu = Menu::Folder;
    state.home.folder.place = Place::Wsl {
        distros: Load::Ready(vec![ubuntu.clone(), debian.clone()]),
        chosen: Some(ubuntu),
    };
    let mut rt = Runtime::new(
        state,
        |s: &State, _| form(&s.home),
        WINDOW,
        Env::new(true, 1.),
    );
    rt.set_strict_keys(true);
    rt.frame(0.);
    press(&mut rt, "wsl-distro-Debian");
    let folder = &rt.state.home.folder;
    assert_eq!(folder.distro(), Some(&debian));
    assert_eq!(
        folder.picked(wsl_unc_path("Debian", "/home/dev/api")),
        Ok("/home/dev/api".to_owned())
    );
    assert_eq!(
        folder.picked(wsl_unc_path("Ubuntu", "/home/dev/api")),
        Err(OTHER_DISTRO.to_owned())
    );
    assert_eq!(
        rt.state.home.browse_start(),
        Some(wsl_unc_path("Debian", WSL_START))
    );
    Ok(())
}

mod machines;

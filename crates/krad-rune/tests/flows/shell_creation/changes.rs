use super::*;
use crate::{test_support::focused, test_support::press};
use std::{fs, path::Path, process::Command};

struct Project(PathBuf);

impl Drop for Project {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn project() -> Result<Project, Box<dyn std::error::Error>> {
    let root = std::env::temp_dir()
        .canonicalize()?
        .join(krad_domain::new_uuid());
    fs::create_dir(&root)?;
    let temp = Project(root);
    let git = |args: &[&str]| -> std::io::Result<()> {
        let output = Command::new("git")
            .current_dir(&temp.0)
            .args(args)
            .output()?;
        assert!(output.status.success(), "{args:?}");
        Ok(())
    };
    git(&["init", "-q"])?;
    fs::write(temp.0.join("example.txt"), "one\ntwo\nthree\n")?;
    git(&["add", "example.txt"])?;
    git(&[
        "-c",
        "user.name=Rune",
        "-c",
        "user.email=rune@example.invalid",
        "-c",
        "commit.gpgsign=false",
        "commit",
        "-qm",
        "base",
    ])?;
    fs::write(temp.0.join("example.txt"), "one\ntwo\nchanged\n")?;
    Ok(temp)
}

fn wait(rt: &mut Runtime<State>, key: &str) {
    let started = Instant::now();
    while rt.find(key).is_none() {
        assert!(started.elapsed() < DEADLINE, "missing {key}");
        rt.update(|s, tx| {
            s.home.poll(tx);
        });
        rt.frame(0.016);
        std::thread::sleep(Duration::from_millis(5));
    }
}

#[test]
fn reviewing_session_changes_opens_only_the_selected_diff_and_reveals_its_line(
) -> Result<(), Box<dyn std::error::Error>> {
    let project = project()?;
    let second = Path::new("other.txt");
    fs::write(project.0.join(second), "second file")?;
    let Setup { mut rt, .. } = setup_in(&project.0)?;
    rt.set_strict_keys(true);
    wait(&mut rt, "chat-send");
    assert_eq!(rt.state.home.changes_views, 0);
    assert!(rt.state.home.detail.changes.selected_path().is_none());
    press(&mut rt, "session-overflow");
    press(&mut rt, "session-menu-changes");
    assert_eq!(focused(&rt).as_deref(), Some("Files changed"));
    wait(&mut rt, "Open changed file in editor");
    let file = Path::new("example.txt");
    assert_eq!(
        rt.state.home.detail.change_location(&project.0),
        Some((file.to_owned(), 3))
    );
    assert!(rt
        .state
        .home
        .detail
        .change_location(&project.0.join("nested"))
        .is_none());
    press(&mut rt, "session-diff-file-1");
    assert!(rt.find("Open changed file in editor").is_none());
    wait(&mut rt, "Open changed file in editor");
    assert_eq!(
        rt.state.home.detail.change_location(&project.0),
        Some((second.to_owned(), 1))
    );
    press(&mut rt, "Terminal");
    assert_eq!(rt.state.home.changes_views, 0);
    fs::write(project.0.join("another.txt"), "new first file")?;
    rt.update(crate::shell::commands::open_palette);
    rt.update(|s, _| {
        s.palette
            .query
            .replace_text(crate::features::session::REVIEW_CHANGES);
        s.palette.reset_selection();
    });
    rt.frame(0.02);
    assert!(rt.find("palette-group-Workspace").is_some());
    rt.key(rune::KeyEvent {
        key: rune::Key::Enter,
        mods: rune::Mods::NONE,
    });
    rt.frame(0.02);
    assert!(rt.find("terminal-content").is_none());
    wait(&mut rt, "Open changed file in editor");
    assert_eq!(rt.state.home.detail.changes.selected_path(), Some(second));
    assert!(rt.find("session-diff-file-2").is_some());
    press(&mut rt, "Open changed file in editor");
    assert_eq!(rt.state.home.page, Page::Editor);
    assert_eq!(rt.state.home.editor.selected_path(), Some(second));
    assert_eq!(rt.state.home.changes_views, 0);
    Ok(())
}

#[test]
fn review_marks_follow_content_across_refresh_and_survive_reopening(
) -> Result<(), Box<dyn std::error::Error>> {
    use crate::runtime::connection::connect_in;
    use krad_protocol::{Command, EnvironmentCommand, Reply, Scope};
    let project = project()?;
    let profile = project.0.join(".git/rune-test");
    let connection = connect_in(&profile)?.ok_or("profile busy")?;
    let client = &connection.client;
    let handle = client.handle();
    let mut env = EnvironmentData::empty(EnvironmentName::new(WORKSPACE.into()));
    env.add_group(project.0.clone(), None);
    let command = Command::Environments(EnvironmentCommand::Open {
        environment: Box::new(env),
    });
    assert_eq!(
        handle
            .send(handle.next_request(), command)
            .wait_timeout(DEADLINE)?,
        Reply::Accepted
    );
    let (data, _) = crate::runtime::mutations::create(
        client,
        WORKSPACE,
        &project.0,
        AgentPreset::Gateway,
        ChatChoice::default(),
    )?;
    let id = data.active_session.ok_or("no session")?;
    let mut rt = review_window(client, data)?;
    let file = project.0.join("example.txt");
    let before = fs::read(&file)?;
    press(&mut rt, "Mark reviewed");
    wait(&mut rt, "Mark unreviewed");
    assert_eq!(fs::read(&file)?, before);
    press(&mut rt, "Mark unreviewed");
    wait(&mut rt, "Mark reviewed");
    press(&mut rt, "Mark reviewed");
    wait(&mut rt, "Mark unreviewed");
    let prints = rt
        .state
        .home
        .detail
        .review_target()
        .ok_or("missing patch")?
        .1
        .to_vec();
    fs::write(&file, "different text")?;
    press(&mut rt, "Refresh changes");
    wait(&mut rt, "Mark reviewed");
    fs::write(&file, before)?;
    press(&mut rt, "Refresh changes");
    wait(&mut rt, "Mark unreviewed");
    drop(rt);
    handle.settle().wait_timeout(DEADLINE)?;
    drop(connection);
    let started = Instant::now();
    let reopened = loop {
        if let Some(conn) = connect_in(&profile)? {
            break conn;
        }
        assert!(started.elapsed() < DEADLINE);
        std::thread::sleep(Duration::from_millis(10));
    };
    let snapshot = reopened
        .client
        .handle()
        .snapshot(Scope::Runtime)
        .wait_timeout(DEADLINE)?;
    let saved = snapshot.environments[0]
        .session(id)
        .and_then(|s| s.changes.as_ref())
        .ok_or("missing marks")?;
    assert!(saved.is_reviewed(&prints));
    Ok(())
}

#[test]
fn pending_review_marks_follow_the_original_session_and_file(
) -> Result<(), Box<dyn std::error::Error>> {
    let dir = project()?;
    fs::write(dir.0.join("other.txt"), "second")?;
    let Setup {
        mut rt,
        index,
        session,
        ..
    } = setup_in(&dir.0)?;
    rt.set_strict_keys(true);
    wait(&mut rt, "chat-send");
    press(&mut rt, "Show side panel");
    wait(&mut rt, "Mark reviewed");
    press(&mut rt, "Mark reviewed");
    assert!(rt.find("Mark reviewed").is_none());
    rt.update(|s, _| s.home.open_session(1 - index));
    rt.frame(0.);
    press(&mut rt, "Show side panel");
    wait(&mut rt, "Mark reviewed");
    let group = rt.state.home.group().ok_or("missing group")?;
    assert_eq!(group.reviews.len(), 1);
    assert_eq!(group.reviews[0].session, Some(session));
    rt.update(|s, _| s.home.open_session(index));
    rt.frame(0.);
    wait(&mut rt, "Mark unreviewed");
    press(&mut rt, "session-diff-file-1");
    wait(&mut rt, "Mark reviewed");
    press(&mut rt, "Mark reviewed");
    wait(&mut rt, "Mark unreviewed");
    press(&mut rt, "session-diff-file-0");
    wait(&mut rt, "Mark unreviewed");
    press(&mut rt, "Mark unreviewed");
    wait(&mut rt, "Mark reviewed");
    press(&mut rt, "session-diff-file-1");
    wait(&mut rt, "Mark unreviewed");
    Ok(())
}

fn review_window(
    client: &krad_client::InProcess,
    data: EnvironmentData,
) -> Result<Runtime<State>, Box<dyn std::error::Error>> {
    let mut state = State::default();
    state.home.bridge = Bridge::for_client(client.clone())?;
    state.home.profile = Load::Ready(Profile {
        environments: vec![data.into()],
        ..Profile::default()
    });
    state.home.open_in_group(0, 0);
    let mut rt = Runtime::new(
        state,
        crate::view,
        (1440., 900.),
        Env {
            system_dark: true,
            scale: 1.,
        },
    );
    rt.set_strict_keys(true);
    wait(&mut rt, "chat-send");
    press(&mut rt, "Show side panel");
    wait(&mut rt, "Mark reviewed");
    Ok(rt)
}

#[test]
fn concurrent_reviewers_keep_both_files_and_observe_each_others_updates(
) -> Result<(), Box<dyn std::error::Error>> {
    let dir = project()?;
    fs::write(dir.0.join("other.txt"), "second")?;
    let mut env = EnvironmentData::empty(EnvironmentName::new(WORKSPACE.into()));
    env.add_group(dir.0.clone(), None);
    let mut setup = krad_runtime::RuntimeSetup::default();
    setup.environments.state.environments.push(env);
    let client = krad_client::InProcess::new(krad_runtime::Runtime::start(setup)?);
    let (data, _) = crate::runtime::mutations::create(
        &client,
        WORKSPACE,
        &dir.0,
        AgentPreset::Gateway,
        ChatChoice::default(),
    )?;
    let mut first = review_window(&client, data.clone())?;
    let mut second = review_window(&client, data)?;
    press(&mut second, "session-diff-file-1");
    wait(&mut second, "Mark reviewed");
    press(&mut first, "Mark reviewed");
    wait(&mut first, "Mark unreviewed");
    press(&mut second, "Mark reviewed");
    wait(&mut second, "Mark unreviewed");
    press(&mut first, "session-diff-file-1");
    wait(&mut first, "Mark unreviewed");
    press(&mut second, "Mark unreviewed");
    wait(&mut first, "Mark reviewed");
    press(&mut first, "session-diff-file-0");
    wait(&mut first, "Mark unreviewed");
    Ok(())
}

#[test]
fn returning_to_changes_restores_only_the_path_and_panel_not_the_patch(
) -> Result<(), Box<dyn std::error::Error>> {
    let dir = project()?;
    let path = Path::new("other.txt");
    fs::write(dir.0.join(path), "other")?;
    let Setup { mut rt, index, .. } = setup_in(&dir.0)?;
    rt.set_strict_keys(true);
    wait(&mut rt, "chat-send");
    let switch = |rt: &mut Runtime<State>, at| {
        rt.update(|s, _| s.home.open_session(at));
        rt.frame(0.);
    };
    press(&mut rt, "Show side panel");
    wait(&mut rt, "session-diff-file-1");
    press(&mut rt, "session-diff-file-1");
    wait(&mut rt, "Open changed file in editor");
    assert_eq!(rt.state.home.detail.changes.selected_path(), Some(path));
    switch(&mut rt, index);
    assert!(rt.state.home.detail.change_location(&dir.0).is_some());
    press(&mut rt, "session-diff-fold");

    rt.update(|s, _| {
        s.home.open_session(1 - index);
        assert!(s.home.changes_views > 0);
        assert!(s.home.changes_access().is_none());
    });
    rt.frame(0.);
    assert_eq!(rt.state.home.changes_views, 0);
    assert!(rt.state.home.changes_access().is_none());
    assert!(rt.state.home.detail.changes.count().is_none());
    press(&mut rt, "Show side panel");
    wait(&mut rt, "Open changed file in editor");
    assert_eq!(
        rt.state.home.detail.changes.selected_path(),
        Some(Path::new("example.txt"))
    );
    press(&mut rt, "Terminal");
    fs::write(dir.0.join("another.txt"), "new first file")?;

    switch(&mut rt, index);
    wait(&mut rt, "session-diff-file-2");
    assert_eq!(rt.state.home.detail.changes.selected_path(), Some(path));
    assert!(rt.state.home.detail.change_location(&dir.0).is_none());
    assert!(rt.find("Open changed file in editor").is_none());
    press(&mut rt, "session-diff-fold");
    wait(&mut rt, "Open changed file in editor");
    assert_eq!(
        rt.state.home.detail.change_location(&dir.0),
        Some((path.to_owned(), 1))
    );

    press(&mut rt, "session-diff-fold");
    switch(&mut rt, 1 - index);
    assert!(rt.state.home.detail.terminal_tab());
    assert!(rt.state.home.changes_access().is_none());
    fs::remove_file(dir.0.join(path))?;
    switch(&mut rt, index);
    wait(&mut rt, "Open changed file in editor");
    assert_eq!(rt.state.home.detail.changes.count(), Some(2));
    assert_ne!(rt.state.home.detail.changes.selected_path(), Some(path));
    Ok(())
}

#[cfg(unix)]
#[test]
fn editor_uses_the_project_path_when_git_resolves_a_parent_alias(
) -> Result<(), Box<dyn std::error::Error>> {
    let dir = project()?;
    let alias = dir.0.join(".git/parent");
    std::os::unix::fs::symlink(dir.0.parent().ok_or("missing parent")?, &alias)?;
    let root = alias.join(dir.0.file_name().ok_or("missing project")?);
    let Setup { mut rt, .. } = setup_in(&root)?;
    wait(&mut rt, "chat-send");
    press(&mut rt, "Show side panel");
    wait(&mut rt, "Mark reviewed");
    let file = Path::new("example.txt");
    assert_eq!(
        rt.state.home.detail.change_location(&root),
        Some((file.into(), 3))
    );
    assert!(rt
        .state
        .home
        .detail
        .change_location(&root.join("nested"))
        .is_none());
    rt.settle_all();
    rt.frame(0.016);
    press(&mut rt, "Open changed file in editor");
    assert_eq!(rt.state.home.page, Page::Editor);
    wait(&mut rt, "editor-tab-0");
    assert_eq!(rt.state.home.editor.selected_path(), Some(file));
    Ok(())
}

use super::*;
use crate::{test_support::focused, test_support::press};
use rune::{Key, KeyEvent, KeyPlatform, Mods};

type Result = std::result::Result<(), Box<dyn std::error::Error>>;

pub(super) fn wait(rt: &mut Runtime<State>, name: &str) {
    let start = Instant::now();
    loop {
        rt.update(|s, tx| {
            s.home.poll(tx);
        });
        rt.frame(0.02);
        if rt.find(name).is_some() {
            break;
        }
        assert!(
            start.elapsed() < DEADLINE,
            "Missing {name}, {:?}",
            rt.state.home.split_error()
        );
        std::thread::sleep(Duration::from_millis(10));
    }
}

fn shortcut(rt: &mut Runtime<State>, platform: KeyPlatform) {
    rt.set_key_platform(platform);
    let mac = platform == KeyPlatform::Mac;
    let event = KeyEvent {
        key: Key::Command('d'),
        mods: Mods {
            cmd: mac,
            ctrl: !mac,
            shift: !mac,
            ..Mods::NONE
        },
    };
    rt.update(|s, tx| {
        assert!(crate::on_key(s, &event, tx));
        assert!(s.home.creation.pending());
        s.home.split_terminal();
    });
    rt.frame(0.01);
}

pub(super) fn written(root: &std::path::Path, name: &str) -> bool {
    std::fs::read_to_string(root.join(name)).is_ok_and(|text| text.ends_with('\n'))
}

fn shell_tab(rt: &Runtime<State>, index: usize) -> String {
    let id = rt
        .state
        .home
        .tab_session()
        .and_then(|session| session.panes.get(index))
        .map(|pane| pane.id.0);
    format!("side-shell-{}", id.unwrap_or_default())
}

fn show_shell(rt: &mut Runtime<State>, index: usize) {
    let tab = shell_tab(rt, index);
    press(rt, &tab);
    wait(rt, "terminal-running");
}

pub(super) fn write(rt: &mut Runtime<State>, input: &str, value: &str) {
    press(rt, input);
    for key in [Key::Text(value.into()), Key::Enter] {
        rt.key(KeyEvent {
            key,
            mods: Mods::NONE,
        });
        rt.frame(0.01);
    }
}

fn paste_into_split_shell(rt: &mut Runtime<State>) {
    let board = rune::clipboard::memory();
    board.set_text("marker=secondary; echo $marker > second");
    rt.use_clipboard(&board);
    rt.set_key_platform(KeyPlatform::Mac);
    press(rt, "split-command");
    for key in [Key::Command('v'), Key::Enter] {
        let cmd = matches!(key, Key::Command(_));
        rt.key(KeyEvent {
            key,
            mods: Mods { cmd, ..Mods::NONE },
        });
        rt.frame(0.01);
    }
}

#[test]
fn two_shells_run_independently_and_reconnect_without_losing_their_drafts() -> Result {
    let project = crate::features::palette::TestProject::new("shell-pair", &["project.txt"])?;
    let Setup {
        mut rt,
        first,
        session,
        ..
    } = setup_in(&project.0)?;
    rt.set_strict_keys(true);
    rt.set_system_reduced_motion(true);
    rt.frame(0.);
    shortcut(&mut rt, KeyPlatform::Mac);
    settle(&mut rt);
    wait(&mut rt, "split-running");
    assert_eq!(focused(&rt).as_deref(), Some("split-command"));
    assert_eq!(
        rt.state.home.chat_key().ok_or("missing chat")?.terminal,
        first
    );
    assert_eq!(
        rt.state
            .home
            .tab_session()
            .ok_or("missing session")?
            .panes
            .len(),
        2
    );
    write(&mut rt, "split-command", "marker=primary");
    shortcut(&mut rt, KeyPlatform::Linux);
    settle(&mut rt);
    wait(&mut rt, "split-running");
    let saved = rt.state.home.tab_session().ok_or("missing session")?;
    assert_eq!(saved.id, Some(session));
    assert_eq!(saved.panes.len(), 3);
    assert_eq!(rt.state.home.detail.split_index(saved), Some(2));
    assert_eq!(rt.state.home.detail.active(saved), Some(0));
    assert!(rt.find(&crate::test_support::tab_key(&rt, 1)).is_none());
    paste_into_split_shell(&mut rt);
    show_shell(&mut rt, 1);
    write(&mut rt, "terminal-command", "echo $marker > first");
    let start = Instant::now();
    while !written(&project.0, "second") || !written(&project.0, "first") {
        assert!(start.elapsed() < DEADLINE, "shells did not write");
        rt.update(|s, tx| {
            s.home.poll(tx);
        });
        rt.frame(0.02);
        std::thread::sleep(Duration::from_millis(10));
    }
    assert_eq!(
        std::fs::read_to_string(project.0.join("first"))?,
        "primary\n"
    );
    assert_eq!(
        std::fs::read_to_string(project.0.join("second"))?,
        "secondary\n"
    );
    show_shell(&mut rt, 2);
    press(&mut rt, "terminal-command");
    rt.key(KeyEvent {
        key: Key::Text("echo $marker > third".into()),
        mods: Mods::NONE,
    });
    rt.frame(0.01);
    press(&mut rt, "Hide side panel");
    wait(&mut rt, "Show side panel");
    assert_eq!(rt.state.home.terminal_views, 0);
    press(&mut rt, "Show side panel");
    wait(&mut rt, "terminal-running");
    press(&mut rt, "terminal-command");
    rt.key(KeyEvent {
        key: Key::Enter,
        mods: Mods::NONE,
    });
    rt.frame(0.01);
    while !written(&project.0, "third") {
        assert!(start.elapsed() < DEADLINE, "draft missing");
        std::thread::sleep(Duration::from_millis(10));
    }
    assert_eq!(
        std::fs::read_to_string(project.0.join("third"))?,
        "secondary\n"
    );
    Ok(())
}

#[test]
fn split_arriving_after_navigation_does_not_open_a_shell_in_another_session() -> Result {
    let Setup { mut rt, index, .. } = setup()?;
    rt.frame(0.);
    let other = 1 - index;
    rt.update(|s, _| {
        s.home.split_terminal();
        assert!(s.home.creation.pending());
        s.home.open_in_group(0, other);
    });
    settle(&mut rt);
    let home = &rt.state.home;
    let sessions = &home.group().ok_or("missing group")?.sessions;
    assert_eq!(home.selected(), Some(other));
    assert_eq!(home.detail.shell(&sessions[index]), Some(1));
    assert_eq!(home.detail.shell(&sessions[other]), None);
    assert!(home.detail.split.pane.is_none());
    assert!(!home.detail.split.start);
    assert!(!home.detail.split.terminal.connected());
    Ok(())
}

fn choose(rt: &mut Runtime<State>, command: &str) {
    rt.update(crate::shell::commands::open_palette);
    rt.frame(0.01);
    write(rt, crate::features::palette::QUERY_KEY, command);
}

#[test]
fn palette_keeps_the_focused_shell_across_search_rename_and_split() -> Result {
    let project = crate::features::palette::TestProject::new("shell-focus", &["project.txt"])?;
    let Setup { mut rt, .. } = setup_in(&project.0)?;
    rt.set_strict_keys(true);
    rt.set_system_reduced_motion(true);
    rt.frame(0.);
    shortcut(&mut rt, KeyPlatform::Mac);
    settle(&mut rt);
    wait(&mut rt, "split-running");
    shortcut(&mut rt, KeyPlatform::Mac);
    settle(&mut rt);
    wait(&mut rt, "split-running");
    let right = rt.state.home.detail.split.pane.ok_or("missing shell")?;
    press(&mut rt, "split-command");
    choose(&mut rt, "Find in terminal");
    assert_eq!(focused(&rt).as_deref(), Some("split-query"));
    assert!(rt.find("terminal-query").is_none());
    rt.key(KeyEvent {
        key: Key::Escape,
        mods: Mods::NONE,
    });
    rt.frame(0.01);
    assert_eq!(focused(&rt).as_deref(), Some("split-command"));
    choose(&mut rt, "Rename focused terminal");
    assert_eq!(focused(&rt).as_deref(), Some("session-name"));
    for key in [Key::Text("Build".into()), Key::Enter] {
        rt.key(KeyEvent {
            key,
            mods: Mods::NONE,
        });
        rt.frame(0.01);
    }
    let start = Instant::now();
    loop {
        rt.update(|s, tx| {
            s.home.poll(tx);
        });
        rt.frame(0.02);
        let session = rt.state.home.tab_session().ok_or("missing session")?;
        assert_ne!(session.panes[1].title, "Build");
        if session.panes[2].title == "Build" {
            break;
        }
        assert!(
            start.elapsed() < DEADLINE,
            "rename failed: {:?}",
            session.panes[2].title
        );
        std::thread::sleep(Duration::from_millis(10));
    }
    press(&mut rt, "split-command");
    choose(&mut rt, "Split terminal");
    settle(&mut rt);
    wait(&mut rt, "split-running");
    let home = &rt.state.home;
    let session = home.tab_session().ok_or("missing session")?;
    assert_eq!(session.panes.len(), 4);
    assert_eq!(session.panes[2].id, right);
    assert_eq!(home.detail.active(session), Some(0));
    assert_eq!(home.detail.split_index(session), Some(3));
    Ok(())
}

#[test]
fn closing_a_focused_shell_requires_confirmation_and_preserves_its_neighbor() -> Result {
    let project = crate::features::palette::TestProject::new("shell-close", &["project.txt"])?;
    let (
        Setup {
            mut rt,
            first,
            session,
            ..
        },
        client,
    ) = setup_with_client(&project.0)?;
    rt.set_strict_keys(true);
    rt.set_system_reduced_motion(true);
    rt.frame(0.);
    shortcut(&mut rt, KeyPlatform::Mac);
    settle(&mut rt);
    wait(&mut rt, "split-running");
    let left = rt.state.home.detail.split.pane.ok_or("missing first")?;
    shortcut(&mut rt, KeyPlatform::Mac);
    settle(&mut rt);
    wait(&mut rt, "split-running");
    let right = rt.state.home.detail.split.pane.ok_or("missing second")?;
    let snapshot = || {
        client
            .handle()
            .snapshot(krad_protocol::Scope::Runtime)
            .wait_timeout(DEADLINE)
    };
    press(&mut rt, "split-command");
    choose(&mut rt, "Close focused terminal");
    assert_eq!(focused(&rt).as_deref(), Some("Cancel"));
    press(&mut rt, "Cancel");
    let before = snapshot()?;
    for id in [left, right] {
        assert!(before
            .terminals
            .iter()
            .any(|t| t.terminal.terminal == id && t.run.is_running()));
    }
    press(&mut rt, "split-command");
    choose(&mut rt, "Close focused terminal");
    press(&mut rt, "Close terminal");
    wait(&mut rt, "terminal-running");
    let after = snapshot()?;
    assert!(!after.terminals.iter().any(|t| t.terminal.terminal == right));
    assert!(after
        .terminals
        .iter()
        .any(|t| t.terminal.terminal == left && t.run.is_running()));
    assert!(after.environments[0]
        .session(session)
        .ok_or("lost session")?
        .tiles()
        .eq([first, left]));
    let home = &rt.state.home;
    let saved = home.tab_session().ok_or("missing session")?;
    assert_eq!(home.detail.active(saved), Some(0));
    assert_eq!(saved.panes.len(), 2);
    assert!(home.detail.split.pane.is_none());
    assert!(home
        .creation
        .temporary
        .iter()
        .all(|(_, s)| s.panes.iter().all(|p| p.id != right)));
    Ok(())
}

#[test]
fn closing_an_idle_shell_keeps_the_chat_and_rejects_a_stale_title() -> Result {
    let project = crate::features::palette::TestProject::new("shell-idle", &["project.txt"])?;
    let (
        Setup {
            mut rt,
            first,
            session,
            ..
        },
        client,
    ) = setup_with_client(&project.0)?;
    rt.set_strict_keys(true);
    rt.set_system_reduced_motion(true);
    rt.frame(0.);
    press(&mut rt, "Show side panel");
    press(&mut rt, "Terminal");
    rt.update(|s, tx| {
        s.home.poll(tx);
    });
    press(&mut rt, "Hide side panel");
    let start = Instant::now();
    while rt.state.home.creation.pending() {
        rt.update(|s, tx| {
            s.home.poll(tx);
        });
        rt.frame(0.02);
        assert!(start.elapsed() < DEADLINE);
        std::thread::sleep(Duration::from_millis(5));
    }
    press(&mut rt, "Show side panel");
    rt.update(|s, _| {
        let home = &mut s.home;
        home.creation.viewed_panel = home.target().map(|project| (project, session));
    });
    wait(&mut rt, "terminal-start");
    let shell = rt.state.home.tab_session().ok_or("missing session")?.panes[1].clone();
    let snapshot = || {
        client
            .handle()
            .snapshot(krad_protocol::Scope::Runtime)
            .wait_timeout(DEADLINE)
    };
    let rename = |title| {
        crate::runtime::mutations::edit(
            &client,
            &snapshot()?.environments[0],
            krad_domain::NodeEdit::Set {
                terminal: shell.id,
                field: krad_domain::NodeField::Title(title),
            },
        )
        .map_err(Box::<dyn std::error::Error>::from)
    };
    press(&mut rt, "terminal-command");
    choose(&mut rt, "Close focused terminal");
    rename("Changed while confirming".into())?;
    press(&mut rt, "Close terminal");
    wait(&mut rt, "close-shell-error");
    assert_eq!(
        snapshot()?.environments[0].session_of(shell.id),
        Some(session)
    );
    press(&mut rt, "Cancel");
    rename(shell.title.clone())?;
    let start = Instant::now();
    while rt.state.home.tab_session().ok_or("missing session")?.panes[1].title != shell.title {
        assert!(start.elapsed() < DEADLINE, "title never caught up");
        rt.update(|s, tx| {
            s.home.poll(tx);
        });
        std::thread::sleep(Duration::from_millis(5));
    }
    rt.frame(0.01);
    press(&mut rt, "terminal-command");
    choose(&mut rt, "Close focused terminal");
    press(&mut rt, "Close terminal");
    wait(&mut rt, "add-terminal");
    let saved = snapshot()?;
    assert_eq!(saved.terminals.len(), 0);
    assert!(saved.environments[0]
        .session(session)
        .ok_or("lost session")?
        .tiles()
        .eq([first]));
    assert_eq!(rt.state.home.chat_key().ok_or("lost chat")?.terminal, first);
    Ok(())
}

#[test]
fn editor_terminal_opens_in_one_action_and_survives_switching_tools() -> Result {
    let project = crate::features::palette::TestProject::new("editor-shell", &["project.txt"])?;
    let (Setup { mut rt, .. }, client) = setup_with_client(&project.0)?;
    rt.set_strict_keys(true);
    rt.set_system_reduced_motion(true);
    rt.update(|s, _| s.home.navigate(Page::Editor));
    rt.frame(0.);
    wait(&mut rt, "terminal-running");
    assert!(rt.find("terminal-start").is_none());
    assert!(rt.find("add-terminal").is_some());
    write(
        &mut rt,
        "terminal-command",
        "marker=kept; echo ready > ready",
    );
    let start = Instant::now();
    while !written(&project.0, "ready") {
        assert!(start.elapsed() < DEADLINE);
        std::thread::sleep(Duration::from_millis(10));
    }
    press(&mut rt, "editor-util-problems");
    wait(&mut rt, "editor-util-body-problems");
    assert!(rt.find("terminal-command").is_none());
    press(&mut rt, "editor-util-terminal");
    wait(&mut rt, "terminal-running");
    write(&mut rt, "terminal-command", "echo $marker > restored");
    let start = Instant::now();
    while !written(&project.0, "restored") {
        assert!(start.elapsed() < DEADLINE);
        std::thread::sleep(Duration::from_millis(10));
    }
    assert_eq!(
        std::fs::read_to_string(project.0.join("restored"))?.trim(),
        "kept"
    );
    assert_eq!(
        client
            .handle()
            .snapshot(krad_protocol::Scope::Runtime)
            .wait_timeout(DEADLINE)?
            .terminals
            .len(),
        1
    );
    Ok(())
}

#[test]
fn editor_cycles_independent_terminals_without_changing_chat() -> Result {
    let project = crate::features::palette::TestProject::new("editor-shells", &["project.txt"])?;
    let (Setup { mut rt, .. }, client) = setup_with_client(&project.0)?;
    rt.set_strict_keys(true);
    rt.set_system_reduced_motion(true);
    rt.update(|s, _| s.home.navigate(Page::Editor));
    rt.frame(0.);
    wait(&mut rt, "terminal-running");
    let chat = rt.state.home.chat_key().ok_or("no selected chat")?;
    let first = rt.state.home.visible_shell(false).ok_or("no shell")?;
    for (command, file, expected) in [
        ("marker=first; echo $marker > one", "one", "first"),
        ("marker=second; echo $marker > two", "two", "second"),
        ("echo $marker > three", "three", "first"),
        ("echo $marker > four", "four", "second"),
    ] {
        if file == "two" {
            press(&mut rt, "add-terminal");
            wait(&mut rt, "add-terminal");
        } else if file == "three" || file == "four" {
            let id = if file == "three" {
                first
            } else {
                rt.state
                    .home
                    .shell_session()
                    .and_then(|s| {
                        s.panes
                            .iter()
                            .find(|p| p.kind == krad_domain::NodeKind::Terminal && p.id != first)
                    })
                    .ok_or("second shell")?
                    .id
            };
            press(&mut rt, "editor-terminal-menu");
            assert!(rt.find("editor-terminal-new").is_some());
            press(&mut rt, &format!("editor-terminal-{}", id.0));
        }
        wait(&mut rt, "terminal-running");
        assert_eq!(rt.state.home.chat_key().as_ref(), Some(&chat));
        write(&mut rt, "terminal-command", command);
        let start = Instant::now();
        while !written(&project.0, file) {
            assert!(start.elapsed() < DEADLINE, "{file}");
            std::thread::sleep(Duration::from_millis(10));
        }
        assert_eq!(
            std::fs::read_to_string(project.0.join(file))?.trim(),
            expected
        );
    }
    assert_eq!(
        client
            .handle()
            .snapshot(krad_protocol::Scope::Runtime)
            .wait_timeout(DEADLINE)?
            .terminals
            .len(),
        2
    );
    Ok(())
}

#[test]
fn editor_from_home_opens_a_terminal_in_an_empty_project() -> Result {
    let project = crate::features::palette::TestProject::new("editor-empty", &["project.txt"])?;
    let mut data = EnvironmentData::empty(EnvironmentName::new(WORKSPACE.into()));
    data.add_group(project.0.clone(), None);
    let mut runtime = krad_runtime::RuntimeSetup::default();
    runtime.environments.state.environments.push(data.clone());
    let client = krad_client::InProcess::new(krad_runtime::Runtime::start(runtime)?);
    let mut state = State::default();
    state.home.bridge = Bridge::for_client(client.clone())?;
    state.home.profile = Load::Ready(Profile {
        environments: vec![data.into()],
        ..Profile::default()
    });
    state.home.navigate(Page::NewChat);
    let mut rt = Runtime::new(state, crate::view, (1440., 900.), Env::new(true, 1.));
    rt.set_system_reduced_motion(true);
    rt.frame(0.);
    press(&mut rt, "Editor");
    wait(&mut rt, "terminal-running");
    assert!(rt.find("terminal-start").is_none());
    press(&mut rt, "editor-terminal-menu");
    wait(&mut rt, "terminal-profile-sh");
    press(&mut rt, "terminal-profile-sh");
    wait(&mut rt, "add-terminal");
    wait(&mut rt, "terminal-running");
    write(&mut rt, "terminal-command", "echo $0 > shell");
    let start = Instant::now();
    while !written(&project.0, "shell") {
        assert!(start.elapsed() < DEADLINE);
        std::thread::sleep(Duration::from_millis(10));
    }
    assert!(std::fs::read_to_string(project.0.join("shell"))?
        .trim()
        .ends_with("sh"));
    let snap = client
        .handle()
        .snapshot(krad_protocol::Scope::Runtime)
        .wait_timeout(DEADLINE)?;
    assert_eq!(snap.environments[0].sessions.len(), 1);
    assert_eq!(snap.terminals.len(), 2);
    Ok(())
}

#[test]
fn editor_split_runs_a_second_shell_then_returns_to_one_view() -> Result {
    let project = crate::features::palette::TestProject::new("editor-split", &["project.txt"])?;
    let (Setup { mut rt, .. }, client) = setup_with_client(&project.0)?;
    rt.set_strict_keys(true);
    rt.set_system_reduced_motion(true);
    rt.update(|s, _| s.home.navigate(Page::Editor));
    rt.frame(0.);
    wait(&mut rt, "terminal-running");
    press(&mut rt, "editor-terminal-menu");
    press(&mut rt, "editor-split-terminal");
    wait(&mut rt, "split-running");
    let (left, _) = rt.find("terminal-command").ok_or("main")?;
    let (right, _) = rt.find("split-command").ok_or("split")?;
    assert!(right > left + 100.);
    let (x, y) = rt.find("Resize terminals").ok_or("divider")?;
    rt.pointer_move(x, y);
    rt.pointer_down(x, y);
    rt.frame(0.);
    rt.pointer_move(x + 50., y);
    rt.frame(0.);
    rt.pointer_up(x + 50., y);
    rt.frame(0.01);
    let (after, _) = rt.find("Resize terminals").ok_or("divider after resize")?;
    assert!((after - x - 50.).abs() < 1.);
    write(&mut rt, "terminal-command", "echo main > left");
    write(&mut rt, "split-command", "echo split > right");
    let start = Instant::now();
    while !written(&project.0, "left") || !written(&project.0, "right") {
        assert!(start.elapsed() < DEADLINE);
        std::thread::sleep(Duration::from_millis(10));
    }
    press(&mut rt, "editor-terminal-menu");
    press(&mut rt, "editor-split-terminal");
    wait(&mut rt, "terminal-running");
    assert!(rt.find("split-command").is_none());
    assert_eq!(
        client
            .handle()
            .snapshot(krad_protocol::Scope::Runtime)
            .wait_timeout(DEADLINE)?
            .terminals
            .len(),
        2
    );
    Ok(())
}

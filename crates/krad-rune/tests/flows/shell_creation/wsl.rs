use super::*;
use rune::{Key, KeyEvent, KeyPlatform, Mods};

type Result = std::result::Result<(), Box<dyn std::error::Error>>;

fn find_wsl(rt: &mut Runtime<State>, platform: KeyPlatform) -> bool {
    rt.set_key_platform(platform);
    rt.update(crate::shell::commands::open_palette);
    rt.frame(0.);
    rt.key(KeyEvent {
        key: Key::Text("New WSL terminal".into()),
        mods: Mods::NONE,
    });
    rt.frame(0.01);
    rt.find("palette-item-0").is_some()
}

#[test]
fn wsl_requires_windows_and_a_launcher_before_adding_a_tab() -> Result {
    let Setup { mut rt, first, .. } = setup()?;
    rt.set_system_reduced_motion(true);
    rt.frame(0.);
    for platform in [KeyPlatform::Mac, KeyPlatform::Linux] {
        assert!(!find_wsl(&mut rt, platform));
        rt.update(|s, tx| s.palette.cancel(tx));
        rt.frame(0.);
    }
    assert!(find_wsl(&mut rt, KeyPlatform::Windows));
    rt.key(KeyEvent {
        key: Key::Enter,
        mods: Mods::NONE,
    });
    rt.frame(0.);
    settle(&mut rt);
    let home = &rt.state.home;
    assert!(home
        .split_error()
        .is_some_and(|s| s.contains("WSL launcher unavailable")));
    let session = home.tab_session().ok_or("no session")?;
    assert_eq!(session.panes.len(), 1);
    assert_eq!(session.panes[0].id, first);
    rt.update(|s, _| s.home.navigate(Page::NewChat));
    rt.frame(0.);
    assert!(!find_wsl(&mut rt, KeyPlatform::Windows));
    Ok(())
}

#[test]
fn wsl_launch_selects_a_tab_only_in_the_invoking_session() -> Result {
    for switched in [false, true] {
        let project = crate::features::palette::TestProject::new("wsl-tabs", &["project.txt"])?;
        let root = project.0.canonicalize()?;
        let (
            Setup {
                mut rt,
                first,
                session,
                index,
            },
            client,
        ) = setup_with_client(&root)?;
        rt.set_system_reduced_motion(true);
        rt.frame(0.);
        rt.state.home.add_wsl(first);
        settle(&mut rt);
        assert!(rt.state.home.split_error().is_some());
        let launch = krad_runtime::TerminalLaunch {
            program: "/bin/sh".into(),
            args: vec!["-c".into(), "echo ready; exec /bin/sh -s".into()],
            cwd: Some(root.clone()),
            vars: Vec::new(),
            place: krad_runtime::TerminalPlace::Here,
            harness: None,
            prefill: Vec::new(),
            typed: None,
            tap: None,
        };
        let (data, id) =
            crate::runtime::mutations::add_wsl(&client, WORKSPACE, &root, session, first, launch)?;
        assert_eq!(data.session_of(id), Some(session));
        rt.state.home.creation.terminal.request.start(move || {
            Ok(Created {
                data: Box::new(data),
                id,
                session: Some(session),
                rejected: None,
            })
        });
        if switched {
            rt.state.home.open_in_group(0, 1 - index);
        }
        settle(&mut rt);
        let home = &rt.state.home;
        let group = home.group().ok_or("missing group")?;
        let panes = &group.sessions[index].panes;
        assert_eq!(panes[0].id, first);
        assert_eq!(panes[1].id, id);
        assert!(panes[1].title.starts_with("WSL"));
        assert_eq!(
            home.selected(),
            Some(if switched { 1 - index } else { index })
        );
        assert_eq!(
            home.detail
                .active(home.tab_session().ok_or("no selected session")?),
            Some(0)
        );
        assert_eq!(home.detail.terminal_tab(), !switched);
        assert!(home.detail.split.pane.is_none());
        assert_eq!(home.start_chat.draft.text, "home draft");
        if !switched {
            check_input(&mut rt, &root);
        }
    }
    Ok(())
}

fn check_input(rt: &mut Runtime<State>, root: &std::path::Path) {
    let deadline = Instant::now() + DEADLINE;
    let poll = |rt: &mut Runtime<State>| {
        assert!(Instant::now() < deadline, "terminal did not receive input");
        rt.update(|s, tx| {
            s.home.poll(tx);
        });
        rt.frame(0.02);
        std::thread::sleep(Duration::from_millis(10));
    };
    while rt.find("terminal-running").is_none() {
        poll(rt);
    }
    assert_eq!(
        crate::test_support::focused(rt).as_deref(),
        Some(crate::features::session::terminal::INPUT_KEY)
    );
    for key in [Key::Text("echo received > first-line".into()), Key::Enter] {
        rt.key(KeyEvent {
            key,
            mods: Mods::NONE,
        });
        poll(rt);
    }
    while std::fs::read_to_string(root.join("first-line"))
        .unwrap_or_default()
        .trim()
        != "received"
    {
        poll(rt);
    }
}

mod changes;
mod header;
#[cfg(unix)]
mod images;
mod search;
#[cfg(unix)]
mod split;
#[cfg(unix)]
mod wsl;

use super::*;
use crate::{runtime::bridge::Bridge, runtime::profile::Environment, State};
use krad_domain::{AgentPreset, ChatChoice, EnvironmentData, EnvironmentName, TerminalId};
use rune::{Env, Runtime};
use std::time::{Duration, Instant};

const WORKSPACE: &str = "workspace";
const DEADLINE: Duration = Duration::from_secs(30);

struct Setup {
    rt: Box<Runtime<State>>,
    first: TerminalId,
    session: SessionId,
    index: usize,
}

fn setup() -> Result<Setup, Box<dyn std::error::Error>> {
    setup_in(&std::env::temp_dir())
}

fn setup_in(root: &std::path::Path) -> Result<Setup, Box<dyn std::error::Error>> {
    Ok(setup_with_client(root)?.0)
}

fn setup_with_client(
    root: &std::path::Path,
) -> Result<(Setup, krad_client::InProcess), Box<dyn std::error::Error>> {
    let mut data = EnvironmentData::empty(EnvironmentName::new(WORKSPACE.into()));
    data.add_group(root.to_owned(), None);
    let mut runtime = krad_runtime::RuntimeSetup::default();
    runtime.environments.state.environments.push(data);
    let client = krad_client::InProcess::new(krad_runtime::Runtime::start(runtime)?);
    let create = || {
        crate::runtime::mutations::create(
            &client,
            WORKSPACE,
            root,
            AgentPreset::Gateway,
            ChatChoice::default(),
        )
    };
    let (first_env, first) = create()?;
    let session = first_env.active_session.ok_or("missing session")?;
    let (env, _) = create()?;
    let mut state = State::default();
    state.home.bridge = Bridge::for_client(client.clone())?;
    state.home.profile = Load::Ready(Profile {
        environments: vec![env.into()],
        ..Profile::default()
    });
    let index = state
        .home
        .group()
        .and_then(|group| group.sessions.iter().position(|s| s.id == Some(session)))
        .ok_or("missing saved session")?;
    let mut rt = Box::new(Runtime::new(
        state,
        crate::view,
        (1440., 900.),
        Env {
            system_dark: true,
            scale: 1.,
        },
    ));
    let started = Instant::now();
    while !rt.state.home.bridge.connected() {
        assert!(started.elapsed() < DEADLINE, "runtime never connected");
        rt.update(|s, tx| {
            s.home.poll(tx);
        });
        std::thread::sleep(Duration::from_millis(5));
    }
    rt.update(|s, tx| {
        s.home.new_chat(tx);
        s.home.start_chat.draft.replace_text("home draft");
        s.home.back_to_sessions();
        s.home.session = Some(index);
    });
    Ok((
        Setup {
            rt,
            first,
            session,
            index,
        },
        client,
    ))
}

fn settle(rt: &mut Runtime<State>) {
    let started = Instant::now();
    while rt.state.home.creation.pending() {
        assert!(started.elapsed() < DEADLINE, "chat never created");
        rt.update(|s, tx| {
            s.home.poll(tx);
        });
        std::thread::sleep(Duration::from_millis(5));
    }
}

#[test]
fn editor_chat_creation_preserves_the_session_and_home_draft(
) -> Result<(), Box<dyn std::error::Error>> {
    use crate::test_support::press;
    let Setup {
        mut rt,
        first,
        session,
        index,
    } = setup()?;
    rt.set_strict_keys(true);
    rt.set_system_reduced_motion(true);
    rt.update(|s, tx| {
        s.home.navigate(Page::Editor);
        s.home
            .editor
            .set_utility_tab(crate::features::editor::UtilityTab::Activity);
        s.home.poll(tx);
    });
    rt.frame(0.);
    for expected in [2, 3] {
        if expected == 2 {
            press(&mut rt, "editor-chat-new");
        } else {
            press(&mut rt, "editor-chat-agents");
            press(&mut rt, "editor-agent-0");
        }
        settle(&mut rt);
        rt.update(|s, tx| {
            s.home.poll(tx);
        });
        rt.frame(0.01);
        let home = &rt.state.home;
        assert_eq!(home.page, Page::Editor);
        assert_eq!(home.selected(), Some(index));
        let current = &home.group().ok_or("no group")?.sessions[index];
        assert_eq!(current.id, Some(session));
        assert_eq!(current.panes.len(), expected);
        assert_eq!(home.chat_key().map(|k| k.terminal), current.last_chat);
        assert_ne!(current.last_chat, Some(first));
        assert_eq!(home.start_chat.draft.text, "home draft");
    }
    Ok(())
}

#[test]
fn plus_opens_the_chat_as_a_new_tab_of_the_same_session() -> Result<(), Box<dyn std::error::Error>>
{
    let Setup {
        mut rt,
        first,
        session,
        index,
    } = setup()?;
    rt.update(|s, tx| s.home.new_chat_tab(tx));
    assert_eq!(rt.state.home.page, Page::NewChat);
    assert_eq!(rt.state.home.start_chat.draft.text, "");
    rt.update(|s, _| {
        s.home.start_chat.harness = AgentPreset::Gateway;
        s.home.start_chat.draft.replace_text("tab prompt");
        s.home.create_chat();
    });
    assert!(rt.state.home.creation.pending());
    settle(&mut rt);
    let home = &rt.state.home;
    assert_eq!(home.creation.problem(), None);
    assert_eq!(home.page, Page::Session);
    let group = home.group().ok_or("missing project")?;
    assert_eq!(group.sessions.len(), 2);
    assert_eq!(home.selected(), Some(index));
    let saved = &group.sessions[index];
    assert_eq!(saved.id, Some(session));
    assert_eq!(saved.panes.len(), 2);
    assert_eq!(saved.panes[0].id, first);
    let added = saved.panes[1].id;
    assert_eq!(saved.last_chat, Some(added));
    assert_eq!(home.detail.active(saved), Some(1));
    assert_eq!(home.start_chat.draft.text, "home draft");
    assert!(home.creation.tab.is_none());
    assert!(home.creation.temporary.iter().any(|(_, kept)| {
        kept.id == Some(session) && kept.panes.iter().map(|p| p.id).eq([first, added])
    }));
    let mut reloaded = Profile {
        environments: vec![Environment {
            id: WORKSPACE.into(),
            local: true,
            groups: vec![crate::runtime::profile::Group {
                root: std::env::temp_dir(),
                sessions: vec![Session {
                    id: Some(session),
                    panes: saved.panes[..1].to_vec(),
                    ..Session::default()
                }],
                ..Default::default()
            }],
            ..Default::default()
        }],
        ..Profile::default()
    };
    home.creation.restore(&mut reloaded);
    let sessions = &reloaded.environments[0].groups[0].sessions;
    assert_eq!(sessions.len(), 1);
    assert!(sessions[0].panes.iter().map(|p| p.id).eq([first, added]));
    Ok(())
}

#[test]
fn cancel_returns_to_the_session_and_keeps_both_drafts_apart(
) -> Result<(), Box<dyn std::error::Error>> {
    let Setup {
        mut rt,
        session,
        index,
        ..
    } = setup()?;
    assert!(!rt.state.home.cancel_chat_tab());
    rt.update(|s, tx| {
        s.home.new_chat_tab(tx);
        s.home.start_chat.draft.replace_text("tab draft");
    });
    assert!(rt.state.home.cancel_chat_tab());
    let home = &rt.state.home;
    assert_eq!(home.page, Page::Session);
    assert_eq!(home.session, Some(index));
    assert_eq!(
        home.group().and_then(|g| g.sessions.get(index)?.id),
        Some(session)
    );
    assert_eq!(home.start_chat.draft.text, "home draft");
    assert!(!rt.state.home.cancel_chat_tab());
    rt.update(|s, tx| s.home.new_chat_tab(tx));
    assert_eq!(rt.state.home.start_chat.draft.text, "tab draft");
    rt.update(|s, tx| s.home.new_chat(tx));
    assert_eq!(rt.state.home.page, Page::NewChat);
    assert_eq!(rt.state.home.start_chat.draft.text, "home draft");
    assert!(!rt.state.home.cancel_chat_tab());
    rt.update(|s, _| s.home.create_chat());
    assert!(rt.state.home.creation.pending());
    settle(&mut rt);
    let home = &rt.state.home;
    assert_eq!(home.group().map(|g| g.sessions.len()), Some(3));
    assert_eq!(home.group().map(|g| g.sessions[index].panes.len()), Some(1));
    Ok(())
}

#[test]
fn plus_needs_a_connected_local_session() {
    let mut model = Model {
        page: Page::Session,
        ..Model::default()
    };
    let mut rt = Runtime::new(
        State::default(),
        crate::view,
        (1440., 900.),
        Env {
            system_dark: true,
            scale: 1.,
        },
    );
    rt.update(|_, tx| model.new_chat_tab(tx));
    assert_eq!(model.page, Page::Session);
    assert!(model.creation.tab.is_none());
    assert!(!model.cancel_chat_tab());
}

#[test]
fn the_terminal_drawer_opens_a_single_shell_beside_the_chat(
) -> Result<(), Box<dyn std::error::Error>> {
    use crate::test_support::press;
    let Setup {
        mut rt,
        first,
        index,
        session,
    } = setup()?;
    rt.set_strict_keys(true);
    rt.frame(0.);
    let previous = rt.state.home.group().ok_or("missing group")?.sessions[index].last_chat;
    assert!(rt.find("add-terminal").is_none());
    press(&mut rt, "Show side panel");
    rt.settle_all();
    rt.frame(0.01);
    press(&mut rt, "Terminal");
    rt.settle_all();
    rt.frame(0.01);
    assert!(rt.find("terminal-content").is_some());
    assert!(rt.find("terminal-empty").is_none());
    assert!(rt.find("add-terminal").is_some());
    assert_eq!(
        rt.state.home.group().ok_or("missing group")?.sessions[index]
            .panes
            .len(),
        1
    );
    press(&mut rt, "add-terminal");
    rt.update(|s, _| s.home.add_terminal());
    let started = Instant::now();
    while rt.find("terminal-running").is_none() {
        assert!(started.elapsed() < DEADLINE, "terminal never became ready");
        rt.update(|s, tx| {
            s.home.poll(tx);
        });
        rt.frame(0.01);
        std::thread::sleep(Duration::from_millis(5));
    }
    let home = &rt.state.home;
    let saved = &home.group().ok_or("missing project")?.sessions[index];
    assert_eq!(saved.id, Some(session));
    assert_eq!(saved.panes.len(), 2);
    assert_eq!(home.detail.shell(saved), Some(1));
    assert_eq!(saved.last_chat, previous);
    assert_eq!(home.detail.active(saved), Some(0));
    assert_eq!(home.chat_key().ok_or("lost chat")?.terminal, first);
    assert!(rt.find("add-terminal").is_none());
    press(&mut rt, "Hide side panel");
    rt.settle_all();
    rt.frame(0.01);
    assert!(rt.find("terminal-start").is_none());
    assert!(rt.find("add-terminal").is_none());
    Ok(())
}

#[test]
fn a_cloud_or_disconnected_session_cannot_add_a_shell() -> Result<(), Box<dyn std::error::Error>> {
    let Setup { rt, index, .. } = setup()?;
    let mut home = rt.state.home;
    let mut session = home.group().ok_or("missing project")?.sessions[index].clone();
    assert!(home.terminal_offer(&session).is_some());
    session.panes[0].cloud = true;
    assert!(home.terminal_offer(&session).is_none());
    session.panes[0].cloud = false;
    home.bridge = Bridge::default();
    assert!(!home.can_split());
    assert!(home.terminal_offer(&session).is_none());
    home.add_terminal();
    assert!(home.creation.temporary.is_empty());
    Ok(())
}

#[test]
fn editor_terminal_arriving_after_a_switch_stays_with_its_original_chat(
) -> Result<(), Box<dyn std::error::Error>> {
    let Setup { mut rt, index, .. } = setup()?;
    rt.set_strict_keys(true);
    rt.update(|s, _| s.home.navigate(Page::Editor));
    rt.frame(0.);
    rt.settle_all();
    rt.frame(0.01);
    crate::test_support::press(&mut rt, "add-terminal");
    let other = 1 - index;
    rt.update(|s, _| s.home.open_in_group(0, other));
    let started = Instant::now();
    loop {
        assert!(
            started.elapsed() < DEADLINE,
            "missing terminal in original session"
        );
        let mut arrived = false;
        rt.update(|s, tx| {
            arrived = s.home.poll_new_terminal(tx);
        });
        if arrived {
            break;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    let home = &rt.state.home;
    assert_eq!(home.selected(), Some(other));
    let sessions = &home.group().ok_or("missing group")?.sessions;
    assert_eq!(home.detail.shell(&sessions[index]), Some(1));
    assert_eq!(home.detail.shell(&sessions[other]), None);
    assert!(!home.detail.terminal.connected());
    Ok(())
}

#[test]
fn new_tab_shortcut_opens_an_empty_chat_without_touching_home(
) -> Result<(), Box<dyn std::error::Error>> {
    let Setup { mut rt, index, .. } = setup()?;
    rt.set_key_platform(rune::KeyPlatform::Mac);
    rt.frame(0.);
    rt.update(|s, tx| {
        assert!(crate::on_key(
            s,
            &rune::KeyEvent {
                key: rune::Key::Command('t'),
                mods: rune::Mods {
                    cmd: true,
                    ..Default::default()
                }
            },
            tx
        ));
    });
    rt.frame(0.);
    assert!(rt.state.home.inline_draft());
    assert!(rt.find("home-arcade").is_some());
    assert!(!rt.state.home.creation.pending());
    rt.update(|s, tx| {
        assert!(crate::on_key(
            s,
            &rune::KeyEvent {
                key: rune::Key::Command('w'),
                mods: rune::Mods {
                    cmd: true,
                    ..Default::default()
                }
            },
            tx
        ));
    });

    assert_eq!(rt.state.home.selected(), Some(index));
    assert_eq!(rt.state.home.start_chat.draft.text, "home draft");
    Ok(())
}

mod rename;

#[test]
fn text_size_follows_the_original_tab_across_fast_switches(
) -> Result<(), Box<dyn std::error::Error>> {
    use krad_domain::TextScale;
    use rune::{Key, KeyEvent, KeyPlatform, Mods};
    let Setup { mut rt, index, .. } = setup()?;
    rt.set_key_platform(KeyPlatform::Mac);
    rt.frame(0.);
    let shortcut = |key, mac| KeyEvent {
        key: Key::Command(key),
        mods: Mods {
            cmd: mac,
            ctrl: !mac,
            alt: true,
            ..Default::default()
        },
    };
    rt.update(|s, tx| {
        for _ in 0..2 {
            assert!(crate::on_key(s, &shortcut('=', true), tx));
        }
        s.home.open_session(1 - index);
    });
    let check = |rt: &mut Runtime<State>, expected: TextScale| {
        let start = Instant::now();
        loop {
            rt.update(|s, tx| {
                s.home.poll_sizes(tx);
            });
            rt.frame(0.02);
            let sessions = &rt
                .state
                .home
                .group()
                .into_iter()
                .flat_map(|group| &group.sessions)
                .collect::<Vec<_>>();
            assert_eq!(
                sessions[1 - index].panes[0].text_scale,
                TextScale::default()
            );
            if sessions[index].panes[0].text_scale == expected {
                break;
            }
            assert!(start.elapsed() < DEADLINE, "text change timed out");
            std::thread::sleep(Duration::from_millis(5));
        }
    };
    check(&mut rt, TextScale::default().bigger().bigger());
    rt.update(|s, _| s.home.open_session(index));
    rt.set_key_platform(KeyPlatform::Linux);
    rt.update(|s, tx| assert!(crate::on_key(s, &shortcut('-', false), tx)));
    check(&mut rt, TextScale::default().bigger().bigger().smaller());
    rt.update(crate::shell::commands::open_palette);
    rt.frame(0.);
    rt.update(|s, _| {
        s.palette.query.replace_text("Reset text size");
        s.palette.reset_selection();
    });
    rt.frame(0.02);
    rt.key(KeyEvent {
        key: Key::Enter,
        mods: Mods::default(),
    });
    rt.frame(0.);
    assert!(!rt.state.palette.open);
    check(&mut rt, TextScale::default());
    Ok(())
}

#[cfg(unix)]
mod transfer;

#[test]
fn side_quote_keeps_the_regular_tab_draft_separate() -> Result<(), Box<dyn std::error::Error>> {
    let Setup { mut rt, .. } = setup()?;
    rt.update(|s, tx| {
        let m = &mut s.home;
        m.new_chat_tab(tx);
        m.start_chat.draft.replace_text("already written");
        assert!(m.cancel_chat_tab());
        m.ask_in_side_chat("just this", tx);
        assert_eq!(m.start_chat.draft.text, "> just this\n\n");
        assert!(m.cancel_chat_tab());
        m.new_chat_tab(tx);
        assert_eq!(m.start_chat.draft.text, "already written");
    });
    Ok(())
}

mod panes;

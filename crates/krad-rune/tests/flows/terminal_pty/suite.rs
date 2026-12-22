mod clipboard;

use super::{
    start::{self, Target, Watch},
    Status,
};
use crate::{test_support::press, State};
use krad_client::InProcess;
use krad_domain::{
    AgentState, ChatBookmarks, ChatCheckpoints, ChatChoice, ChatUsage, EnvironmentData,
    EnvironmentName, NodeKind, RuntimeState, SessionSpec, TerminalId, TerminalNode, TextScale,
};
use krad_protocol::AgentRef;
use krad_runtime::{EnvironmentsSetup, Runtime, RuntimeSetup, TerminalLaunch, TerminalPlace};
use rune::{col, Env, Key, KeyEvent, Mods};
use std::{
    error::Error,
    thread,
    time::{Duration, Instant},
};

const FRAME: Duration = Duration::from_millis(20);
const TIMEOUT: Duration = Duration::from_secs(8);
type Window = rune::Runtime<State>;

fn shell() -> Result<(InProcess, Target), Box<dyn Error>> {
    let root = std::env::temp_dir().canonicalize()?;
    let mut env = EnvironmentData::empty(EnvironmentName::new("pty".into()));
    let group = env.add_group(root.clone(), None);
    let session = env.new_session(Some(group), SessionSpec::default());
    let id = TerminalId(env.next_id);
    env.next_id += 1;
    env.nodes.push(TerminalNode {
        id,
        title: "Test shell".into(),
        group: Some(group),
        kind: NodeKind::Terminal,
        state: AgentState::Idle,
        harness: None,
        resume: None,
        text_scale: TextScale::default(),
        file: None,
        extension: None,
        bookmarks: ChatBookmarks::default(),
        usage: ChatUsage::default(),
        checkpoints: ChatCheckpoints::default(),
        choice: ChatChoice::default(),
        cloud: None,
    });
    env.place_terminal(id, None);
    let key = AgentRef {
        environment: env.name.clone(),
        terminal: id,
    };
    let handle = Runtime::start(RuntimeSetup {
        environments: EnvironmentsSetup {
            state: RuntimeState {
                environments: vec![env],
                ..RuntimeState::default()
            },
            file: None,
        },
        ..RuntimeSetup::default()
    })?;
    drop(handle.open_terminal(
        key.clone(),
        TerminalLaunch {
            program: "/bin/sh".into(),
            args: vec![
                "-c".into(),
                "stty -echo; echo ready; exec /bin/sh -s".into(),
            ],
            cwd: Some(root.clone()),
            vars: Vec::new(),
            place: TerminalPlace::Here,
            harness: None,
            prefill: Vec::new(),
            typed: None,
            tap: None,
        },
    ));
    Ok((
        InProcess::new(handle),
        Target {
            host: krad_domain::Host::Local,
            key,
            session,
            root,
        },
    ))
}

fn attach(client: &InProcess, target: &Target, rt: &mut Window) -> Result<Watch, Box<dyn Error>> {
    let query = rt
        .state
        .home
        .detail
        .terminal
        .sync_target(Some(target.clone()))
        .ok_or("already attached")?;
    start::start(client, query).ok_or_else(|| "could not attach to PTY".into())
}

fn wait_for(
    rt: &mut Window,
    watch: &mut Watch,
    client: &InProcess,
    text: &str,
) -> Result<(), Box<dyn Error>> {
    let end = Instant::now() + TIMEOUT;
    loop {
        if watch.done(client) {
            return Err("terminal stopped".into());
        }
        rt.update(|s, tx| {
            s.home.detail.terminal.poll(tx);
        });
        rt.frame(FRAME.as_secs_f64());
        let model = &rt.state.home.detail.terminal;
        if model.grid.size().is_some()
            && model.status == Status::Running
            && model.lines.iter().any(|line| line.contains(text))
        {
            return Ok(());
        }
        if Instant::now() >= end {
            return Err(format!("Missing {text} in {:?} at {:?}", model.lines, model.grid).into());
        }
        thread::sleep(FRAME);
    }
}

fn command(rt: &mut Window, text: &str) {
    press(rt, "terminal-command");
    for key in [Key::Text(text.into()), Key::Enter] {
        rt.key(KeyEvent {
            key,
            mods: Mods::default(),
        });
        rt.frame(FRAME.as_secs_f64());
    }
}

fn copy_result(rt: &mut Window, expected: &str) -> Result<(), Box<dyn Error>> {
    let board = rune::clipboard::memory();
    rt.use_clipboard(&board);
    rt.settle_all();
    rt.frame(0.);
    let at = rt
        .state
        .home
        .detail
        .terminal
        .lines
        .iter()
        .position(|line| line.contains(expected))
        .ok_or("missing output")?;
    let row = rt.state.home.detail.terminal.lines[at].clone();
    let ([x, y, w, h], _) = rt
        .presented(&format!("terminal-line-{at}"))
        .ok_or("missing terminal row")?;
    let middle = y + h / 2.;
    rt.pointer_down(x + 1., middle);
    rt.pointer_move(x + w - 2., middle);
    rt.pointer_up(x + w - 2., middle);
    rt.frame(FRAME.as_secs_f64());
    assert_eq!(
        rt.selected_text().as_deref().map(str::trim),
        Some(row.trim())
    );
    rt.key(KeyEvent {
        key: Key::Command('c'),
        mods: Mods {
            cmd: true,
            ..Mods::default()
        },
    });
    rt.frame(FRAME.as_secs_f64());
    assert_eq!(
        board.text().as_deref().map(|text| text.trim()),
        Some(row.trim())
    );
    rt.set_key_platform(rune::KeyPlatform::Linux);
    board.set_text("unchanged");
    rt.update(|_, tx| {
        assert!(super::copy_output(
            krad_domain::CopyMode::Shortcut,
            &clipboard::linux('c'),
            tx
        ));
    });
    rt.frame(FRAME.as_secs_f64());
    assert_eq!(
        board.text().as_deref().map(|text| text.trim()),
        Some(row.trim())
    );
    rt.set_key_platform(rune::KeyPlatform::Mac);
    Ok(())
}

#[test]
fn resizing_and_reattaching_preserve_the_real_shell() -> Result<(), Box<dyn Error>> {
    let (client, target) = shell()?;
    let mut rt = Window::new(
        State::default(),
        |s, _| {
            let zoomed = s.page == crate::Page::Editor;
            let w = if zoomed { 410. } else { 580. };
            col().child(col().size(w, 400.).child(super::scaled_view(
                &s.home.detail.terminal,
                Some(&std::sync::Arc::default()),
                if zoomed { 1.5 } else { 1. },
            )))
        },
        (600., 420.),
        Env {
            system_dark: true,
            scale: 1.,
        },
    );
    rt.add_static_font(include_bytes!(
        "../../../../../assets/fonts/IBMPlexMono-Regular.ttf"
    ));
    rt.frame(0.);
    let mut watch = attach(&client, &target, &mut rt)?;
    wait_for(&mut rt, &mut watch, &client, "ready")?;
    let first = rt
        .state
        .home
        .detail
        .terminal
        .grid
        .size()
        .ok_or("no initial grid")?;
    command(&mut rt, "marker=retained; stty size");
    wait_for(
        &mut rt,
        &mut watch,
        &client,
        &format!("{} {}", first.rows, first.cols),
    )?;
    rt.state.home.detail.terminal.disconnect();
    drop(watch);
    rt.update(|s, _| s.page = crate::Page::Editor);
    rt.frame(0.);
    let mut watch = attach(&client, &target, &mut rt)?;
    wait_for(&mut rt, &mut watch, &client, "ready")?;
    let second = rt
        .state
        .home
        .detail
        .terminal
        .grid
        .size()
        .ok_or("no resized grid")?;
    assert!(second.cols < first.cols);
    assert!(second.rows < first.rows, "{first:?} -> {second:?}");
    assert!(second.cell_width_px > first.cell_width_px);
    assert_eq!(first.cell_height_px, 22);
    assert_eq!(second.cell_height_px, 33);
    rt.settle_all();
    rt.frame(0.);
    let (bounds, _) = rt.presented("terminal-line-0").ok_or("missing output")?;
    assert!((bounds[3] - 33.).abs() < 1., "{bounds:?}");
    command(&mut rt, "echo \"$marker $(stty size)\"");
    wait_for(
        &mut rt,
        &mut watch,
        &client,
        &format!("retained {} {}", second.rows, second.cols),
    )?;
    copy_result(
        &mut rt,
        &format!("retained {} {}", second.rows, second.cols),
    )
}

#[test]
fn find_reaches_scrollback_beyond_the_live_tail_and_keeps_the_shell_draft(
) -> Result<(), Box<dyn Error>> {
    let (client, target) = shell()?;
    let mut rt = Window::new(
        State::default(),
        |s, _| {
            super::scaled_view(
                &s.home.detail.terminal,
                Some(&std::sync::Arc::default()),
                1.,
            )
        },
        (410., 280.),
        Env {
            system_dark: true,
            scale: 1.,
        },
    );
    rt.set_strict_keys(true);
    rt.set_system_reduced_motion(true);
    rt.frame(0.);
    let mut watch = attach(&client, &target, &mut rt)?;
    wait_for(&mut rt, &mut watch, &client, "ready")?;
    watch.drop_subscription();
    command(
        &mut rt,
        "echo MARK-old; i=0; while [ $i -lt 640 ]; do echo $i; i=$((i+1)); done; echo MARK-new",
    );
    wait_for(&mut rt, &mut watch, &client, "MARK-new")?;
    assert!(!rt
        .state
        .home
        .detail
        .terminal
        .lines
        .iter()
        .any(|line| line.contains("MARK-old")));
    rt.key(KeyEvent {
        key: Key::Text("echo draft".into()),
        mods: Mods::NONE,
    });
    rt.frame(0.);
    rt.update(|s, tx| s.home.detail.terminal.find(tx));
    rt.frame(0.);
    let key = |rt: &mut Window, key, shift| {
        rt.key(KeyEvent {
            key,
            mods: Mods {
                shift,
                ..Mods::NONE
            },
        });
        rt.frame(0.);
    };
    key(&mut rt, Key::Text("mark-".into()), false);
    let end = Instant::now() + TIMEOUT;
    loop {
        if watch.done(&client) {
            return Err("terminal stopped".into());
        }
        rt.update(|s, tx| {
            let terminal = &mut s.home.detail.terminal;
            terminal.poll(tx);
            terminal.poll_search(&std::sync::Arc::default(), tx);
        });
        rt.frame(FRAME.as_secs_f64());
        if rt
            .state
            .home
            .detail
            .terminal
            .search
            .as_ref()
            .and_then(super::find::Search::selected)
            .is_some()
        {
            break;
        }
        if Instant::now() >= end {
            return Err("terminal search timed out".into());
        }
        thread::sleep(FRAME);
    }
    let selected = |rt: &Window| -> Option<String> {
        let search = rt.state.home.detail.terminal.search.as_ref()?;
        search.snapshot()?.get(search.selected()?).cloned()
    };
    assert_eq!(selected(&rt).as_deref(), Some("MARK-new"));
    key(&mut rt, Key::Enter, false);
    assert!(selected(&rt).is_some_and(|line| line.ends_with("MARK-old")));
    for _ in 0..5 {
        rt.frame(FRAME.as_secs_f64());
    }
    assert!(rt.find("terminal-line-1").is_some());
    key(&mut rt, Key::Enter, true);
    assert_eq!(selected(&rt).as_deref(), Some("MARK-new"));
    key(&mut rt, Key::Escape, false);
    assert!(rt.state.home.detail.terminal.search.is_none());
    assert!(rt.find("terminal-line-511").is_some());
    key(&mut rt, Key::Enter, false);
    wait_for(&mut rt, &mut watch, &client, "draft")
}

#[test]
fn direct_input_delivers_tabs_text_arrows_ctrl_c_and_escape() -> Result<(), Box<dyn Error>> {
    use crate::test_support::focused;
    let (client, target) = shell()?;
    let mut rt = Window::new(
        State::default(),
        |s, _| {
            super::scaled_view(
                &s.home.detail.terminal,
                Some(&std::sync::Arc::default()),
                1.,
            )
        },
        (410., 280.),
        Env::new(true, 1.),
    );
    rt.set_strict_keys(true);
    rt.set_system_reduced_motion(true);
    rt.frame(0.);
    let mut watch = attach(&client, &target, &mut rt)?;
    wait_for(&mut rt, &mut watch, &client, "ready")?;
    command(
        &mut rt,
        "stty raw -echo; echo capturing; dd bs=1 count=11 2>/dev/null | od -An -tx1 | tr -d ' '; stty sane",
    );
    wait_for(&mut rt, &mut watch, &client, "capturing")?;
    let key = |rt: &mut Window, key, shift| {
        rt.key(KeyEvent {
            key,
            mods: Mods {
                shift,
                ..Mods::NONE
            },
        });
        rt.frame(0.01);
    };
    assert!(rt.find("terminal-controls").is_none());
    assert!(rt.find("terminal-caret").is_some());
    assert_eq!(focused(&rt).as_deref(), Some(super::INPUT_KEY));
    key(&mut rt, Key::Tab, false);
    key(&mut rt, Key::Tab, true);
    rt.set_key_platform(rune::KeyPlatform::Linux);
    for (c, shift) in [('p', true), (',', false), ('k', false), ('c', false)] {
        rt.key(KeyEvent {
            key: Key::Command(c),
            mods: Mods {
                ctrl: true,
                shift,
                ..Mods::NONE
            },
        });
        rt.frame(0.01);
    }
    key(&mut rt, Key::Text("k".into()), false);
    key(&mut rt, Key::Up, false);
    assert_eq!(focused(&rt).as_deref(), Some(super::INPUT_KEY));
    key(&mut rt, Key::Escape, false);
    wait_for(&mut rt, &mut watch, &client, "091b5b5a0b036b1b5b411b")?;
    Ok(())
}

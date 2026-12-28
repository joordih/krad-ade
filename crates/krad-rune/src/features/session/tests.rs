use super::*;
use crate::{test_support::press, State};
use rune::{Env, Runtime, Tx};
use std::path::PathBuf;

fn session() -> Session {
    Session {
        id: Some(krad_domain::SessionId(7)),
        title: "Work".into(),
        detail: "Discussion".into(),
        last_chat: Some(krad_domain::TerminalId(2)),
        panes: vec![
            Pane {
                text_scale: krad_domain::TextScale::default(),
                id: krad_domain::TerminalId(1),
                cloud: false,
                title: "Shell".into(),
                kind: NodeKind::Terminal,
                file: None,
                transcript: None,
                extension: None,
                lines: ["hello".into()].into(),
            },
            Pane {
                text_scale: krad_domain::TextScale::default(),
                id: krad_domain::TerminalId(2),
                cloud: false,
                title: "Discussion".into(),
                kind: NodeKind::Chat,
                file: None,
                transcript: None,
                extension: None,
                lines: std::sync::Arc::default(),
            },
        ],
        ..Session::default()
    }
}

fn local() -> (Environment, Group) {
    let env = Environment {
        id: "local".into(),
        local: true,
        ..Environment::default()
    };
    let group = Group {
        name: "krad".into(),
        root: PathBuf::from("/tmp"),
        ..Group::default()
    };
    (env, group)
}

fn render(s: &State, width: f32, docked: bool) -> El {
    view(
        &s.home.detail,
        &s.home.chat,
        &Group::default(),
        &session(),
        || ("Read only", None),
        &Frame {
            width: width - if docked { 240. } else { 0. },
            docked,
            ..Frame::default()
        },
    )
}

fn detail(wide: bool) -> Runtime<State> {
    let scene: fn(&State, &mut rune::Cx<State>) -> El = if wide {
        |s, _| render(s, 1440., true)
    } else {
        |s, _| render(s, 800., false)
    };
    let mut rt = Runtime::new(
        State::default(),
        scene,
        crate::WINDOW,
        Env {
            system_dark: true,
            scale: 1.,
        },
    );
    rt.set_strict_keys(true);
    rt.frame(0.);
    rt
}

#[test]
fn saved_chat_pages_locally_and_never_renders_the_previous_pane() {
    let mut state = State::default();
    state.home.detail.source = Some(Transcript::Acp("selected".into()));
    let mut page = TranscriptPage::default();
    page.messages = (0..60)
        .map(|i| krad_domain::ChatMessage::new(krad_domain::Speaker::User, format!("Saved {i}")))
        .map(std::sync::Arc::new)
        .collect();
    state.home.detail.transcript = Load::Ready(page);
    let mut rt = Runtime::new(
        state,
        |s, _| {
            let mut selected = session();
            selected.panes[1].transcript = Some(Transcript::Acp("selected".into()));
            history(&s.home.detail, &s.home.chat, 1, &selected.panes[1])
        },
        (700., 4000.),
        Env {
            scale: 1.,
            system_dark: true,
        },
    );
    rt.frame(0.);
    assert!(rt
        .find(&format!("chat-message-{}", usize::MAX - 1))
        .is_some());
    assert!(rt
        .find(&format!("chat-message-{}", usize::MAX - 60))
        .is_none());
    press(&mut rt, "chat-earlier");
    rt.frame(0.);
    assert!(rt
        .find(&format!("chat-message-{}", usize::MAX - 60))
        .is_some());
    assert!(!rt.state.home.chat.take_earlier());
    rt.update(|s, _| s.home.detail.source = Some(Transcript::Acp("previous".into())));
    rt.frame(0.);
    assert!(rt.find("chat-history").is_none());
}

#[test]
fn switching_from_saved_to_live_chat_preserves_the_header() {
    let mut rt = Runtime::new(
        State::default(),
        |state: &State, _| {
            let mut session = session();
            session.panes.remove(0);
            let live = state
                .preview
                .then(|| crate::features::chat::view(&state.home.chat, &[], false, None, &[]));
            view(
                &state.home.detail,
                &state.home.chat,
                &Group::default(),
                &session,
                || ("", live),
                &Frame {
                    width: 800.,
                    docked: true,
                    ..Frame::default()
                },
            )
        },
        crate::WINDOW,
        Env {
            system_dark: true,
            scale: 1.,
        },
    );
    rt.set_strict_keys(true);
    rt.enable_key_warnings();
    for live in [false, true, false] {
        rt.update(|s, _| s.preview = live);
        rt.frame(0.);
        assert_eq!(rt.key_warnings(), Some([].as_slice()));
        assert!(rt.find("session-header").is_some());
        assert_eq!(rt.find("session-live-chat").is_some(), live);
        assert_eq!(rt.find("chat-history").is_some(), live);
    }
}

#[test]
fn saved_chat_click_loads_only_one_earlier_page_without_a_runtime_request() -> Result<(), String> {
    use std::{
        fs,
        time::{Duration, Instant},
    };
    let file = std::env::temp_dir().join(format!("saved-{}.jsonl", krad_domain::new_uuid()));
    let mut bytes = Vec::new();
    for index in 0..60 {
        let entry = krad_domain::ChatEntry::User {
            text: format!("Turn {index}"),
            preset: krad_domain::AgentPreset::ClaudeCode,
            model: None,
            images: Vec::new(),
        };
        serde_json::to_writer(&mut bytes, &entry).map_err(|error| error.to_string())?;
        bytes.push(b'\n');
    }
    fs::write(&file, bytes).map_err(|error| error.to_string())?;
    let mut saved = session();
    saved.panes[1].transcript = Some(Transcript::Acp(file.clone()));
    let mut rt = Runtime::new(
        State::default(),
        |s, _| {
            let mut selected = session();
            selected.panes[1]
                .transcript
                .clone_from(&s.home.detail.source);
            history(&s.home.detail, &s.home.chat, 1, &selected.panes[1])
        },
        (700., 4000.),
        Env {
            scale: 1.,
            system_dark: true,
        },
    );
    let mut tx = Tx::default();
    let poll = |rt: &mut Runtime<State>, count| -> Result<(), String> {
        let deadline = Instant::now() + Duration::from_secs(5);
        while Instant::now() < deadline {
            rt.update(|s, tx| {
                let home = &mut s.home;
                home.detail.poll(&saved, true, home.chat.window(), tx);
            });
            rt.frame(1. / 60.);
            if matches!(&rt.state.home.detail.transcript, Load::Ready(page) if page.messages.len() == count)
            {
                return Ok(());
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        Err(format!("Missing saved page of {count} messages"))
    };
    rt.state.home.detail.poll(&saved, false, 48, &mut tx);
    assert!(matches!(rt.state.home.detail.transcript, Load::Idle));
    poll(&mut rt, 48)?;
    press(&mut rt, "chat-earlier");
    assert!(!rt.state.home.chat.take_earlier());
    poll(&mut rt, 96)?;
    assert!(matches!(rt.state.home.detail.older, Load::Idle));
    assert_eq!(rt.state.home.chat.window(), 96);
    fs::remove_file(file).map_err(|error| error.to_string())
}

#[test]
fn provider_history_is_detached_when_the_runtime_connects() {
    let mut saved = session();
    let source = Transcript::Claude(krad_domain::new_session_id());
    saved.panes[1].transcript = Some(source.clone());
    let mut model = Model {
        source: Some(source.clone()),
        transcript: Load::Ready(TranscriptPage::default()),
        ..Model::default()
    };
    let mut tx = Tx::default();
    model.poll(&saved, true, 48, &mut tx);
    assert_eq!(model.source, Some(source));
    model.poll(&saved, false, 48, &mut tx);
    assert!(model.source.is_none());
    assert!(matches!(model.transcript, Load::Idle));
}

#[test]
fn saved_chat_identity_survives_duplicate_titles() {
    let mut saved = session();
    saved.panes[0].title.clone_from(&saved.detail);
    assert_eq!(Model::default().active(&saved), Some(1));
    saved.detail.clear();
    assert_eq!(Model::default().active(&saved), Some(1));
}

fn select_shell(rt: &mut Runtime<State>) {
    rt.update(|s, tx| {
        s.home.detail.select_pane(0);
        s.home.detail.poll(&session(), false, 48, tx);
    });
    rt.settle_all();
    rt.frame(0.);
}

#[test]
fn a_selected_shell_opens_in_the_side_panel_and_the_chat_stays_active() {
    let mut rt = detail(true);
    assert!(rt.find("session-side").is_none());
    select_shell(&mut rt);
    assert_eq!(rt.state.home.detail.active(&session()), Some(1));
    assert!(rt.find("session-chat").is_some());
    assert!(rt.find("terminal-content").is_some());
    assert_eq!(rt.state.home.terminal_views, 1);
    press(&mut rt, "Files changed");
    rt.settle_all();
    rt.frame(0.);
    assert!(rt.find("changes-content").is_some());
    assert_eq!(rt.state.home.terminal_views, 0);
}

#[test]
fn the_side_panel_keeps_only_the_tabs_left_open() {
    let mut rt = detail(true);
    press(&mut rt, side::OPEN);
    rt.settle_all();
    rt.frame(0.);
    press(&mut rt, "close-side-Terminal");
    rt.settle_all();
    rt.frame(0.);
    assert_eq!(
        rt.state.home.detail.side_panel().open,
        [krad_store::SideTab::Changes]
    );
    assert!(rt.find("Terminal").is_none());
    let width = rt.state.home.detail.side_preferences();
    rt.update(|s, _| {
        s.home.detail.reset_for_session();
        s.home.detail.restore_side(width);
    });
    rt.settle_all();
    rt.frame(0.);
    assert!(rt.find("Terminal").is_none());
    assert!(rt.find("changes-content").is_some());
    press(&mut rt, "Add to side panel");
    crate::test_support::key(&mut rt, rune::Key::Text("t".into()));
    rt.settle_all();
    rt.frame(0.);
    assert!(rt.find("terminal-content").is_some());
    press(&mut rt, "close-side-Terminal");
    rt.settle_all();
    rt.frame(0.);
    press(&mut rt, "close-side-Files changed");
    rt.settle_all();
    rt.frame(0.);
    assert!(rt.find("session-side").is_none());
    press(&mut rt, side::OPEN);
    assert!(rt.find("side-add-D").is_some());
}

#[test]
fn side_tabs_switch_between_changes_and_the_shell() {
    let mut rt = detail(true);
    press(&mut rt, side::OPEN);
    rt.settle_all();
    rt.frame(0.);
    assert!(rt.find("changes-content").is_some());
    press(&mut rt, "Terminal");
    assert!(rt.find("terminal-content").is_some());
    assert!(rt.find("changes-content").is_none());
    press(&mut rt, "Files changed");
    assert!(rt.find("changes-content").is_some());
}

#[test]
fn narrow_detail_offers_back_and_shows_the_shell_in_place() {
    let mut rt = detail(false);
    assert!(rt.find(header::BACK).is_some());
    assert!(rt.find("session-side").is_none());
    select_shell(&mut rt);
    assert!(rt.find("terminal-content").is_some());
    assert!(rt.find("history-0").is_none());
}

#[test]
fn saved_pane_history_only_builds_rows_near_the_viewport() {
    let mut rt = Runtime::new(
        State::default(),
        |s: &State, _| {
            let mut pane = session().panes.remove(0);
            pane.lines = (0..300).map(|i| format!("saved line {i}")).collect();
            if s.page == crate::Page::Editor {
                history(&s.home.detail, &s.home.chat, 0, &pane)
            } else {
                terminal::view(&s.home.detail.terminal, Some(&pane))
            }
        },
        (500., 300.),
        Env {
            system_dark: true,
            scale: 1.,
        },
    );
    rt.set_strict_keys(true);
    for (page, prefix) in [
        (crate::Page::Session, "terminal-line"),
        (crate::Page::Editor, "history-0"),
    ] {
        rt.update(|s, _| s.page = page);
        rt.frame(0.);
        rt.settle_all();
        rt.frame(0.);
        assert!(rt.find(&format!("{prefix}-299")).is_some());
        assert!(rt.find(&format!("{prefix}-0")).is_none());
    }
}

#[test]
fn terminal_target_follows_the_local_shell_pane() {
    let (env, group) = local();
    let target =
        Model::terminal_target(&krad_domain::Host::Local, &env, &group, &session(), Some(0));
    assert_eq!(
        target.map(|t| (t.key.terminal, t.session, t.root)),
        Some((
            krad_domain::TerminalId(1),
            krad_domain::SessionId(7),
            PathBuf::from("/tmp")
        ))
    );
    let remote = Environment {
        local: false,
        ..env.clone()
    };
    assert!(Model::terminal_target(
        &krad_domain::Host::Local,
        &remote,
        &group,
        &session(),
        Some(0)
    )
    .is_none());
    let mut cloud = session();
    cloud.panes[0].cloud = true;
    assert!(
        Model::terminal_target(&krad_domain::Host::Local, &env, &group, &cloud, Some(0)).is_none()
    );
    let unsaved = Session {
        id: None,
        ..session()
    };
    assert!(
        Model::terminal_target(&krad_domain::Host::Local, &env, &group, &unsaved, Some(0))
            .is_none()
    );
}

#[test]
fn terminal_opens_once_per_target_and_reports_an_unavailable_runtime() {
    let (env, group) = local();
    let mut model = Model::default();
    let mut opened = Vec::new();
    assert!(model.poll_terminal(
        &krad_domain::Host::Local,
        &env,
        &group,
        &session(),
        |q| {
            opened.push(q.target.key.terminal);
            true
        },
        &mut Tx::default()
    ));
    assert!(!model.poll_terminal(
        &krad_domain::Host::Local,
        &env,
        &group,
        &session(),
        |_| {
            opened.push(krad_domain::TerminalId(0));
            true
        },
        &mut Tx::default()
    ));
    assert_eq!(opened, [krad_domain::TerminalId(1)]);

    let mut refused = Model::default();
    assert!(refused.poll_terminal(
        &krad_domain::Host::Local,
        &env,
        &group,
        &session(),
        |_| false,
        &mut Tx::default()
    ));
    assert!(!refused.terminal.connected());
}

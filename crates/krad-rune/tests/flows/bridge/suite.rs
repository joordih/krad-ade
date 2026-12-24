use super::*;
use crate::runtime::chat::feed::SharedPage;
use krad_domain::{AgentPreset, AskKind, EnvironmentName, TerminalId, ToolKind};
use krad_protocol::{ChatAsk, ChatState};

fn key(name: &str) -> AgentRef {
    AgentRef {
        environment: EnvironmentName::new(name.into()),
        terminal: TerminalId(1),
    }
}
fn summary(name: &str) -> Box<SharedChat> {
    Box::new(SharedChat {
        tail: SharedPage {
            chat: key(name),
            from: 0,
            len: 0,
            messages: crate::runtime::chat::feed::Messages::default(),
        },
        state: ChatState::new(AgentPreset::ClaudeCode),
        asks: Vec::new(),
    })
}
pub(super) fn setup() -> (Bridge, Receiver<Request>, Sender<Update>) {
    let (send, input) = channel();
    let (output, receive) = channel();
    let bridge = Bridge {
        link: Some(Link {
            send,
            receive,
            worker: None,
        }),
        connected: true,
        active: Some(key("a")),
        summary: Some(summary("a").into()),
        ..Bridge::default()
    };
    (bridge, input, output)
}

#[test]
fn same_terminal_number_in_another_environment_never_receives_old_actions_or_errors() {
    let (mut bridge, input, _output) = setup();
    let mut model = chat_view::Model::default();
    assert!(!bridge.submit(Some(key("b")), "wrong".into(), &[]));
    assert!(bridge.submit(Some(key("a")), "draft".into(), &[]));
    assert!(matches!(input.try_recv(),Ok(Request::Send(k,t)) if k==key("a") && t=="draft"));
    bridge.poll(&mut model, Some(key("b")), true);
    bridge.apply(&mut model, Update::Delivered(key("a"), Err("error".into())));
    bridge.apply(&mut model, Update::Chat(summary("a")));
    assert!(bridge.summary.is_none());
    assert!(!bridge.errors.contains_key(&key("b")));
    let mut next = summary("b");
    next.state.working = true;
    bridge.apply(&mut model, Update::Chat(next));
    assert!(!bridge.submit(Some(key("b")), "busy".into(), &[]));
    bridge.interrupt(Some(key("a")));
    bridge.interrupt(Some(key("b")));
    assert!(matches!(input.try_recv(),Ok(Request::Select(Some(k))) if k==key("b")));
    assert!(matches!(input.try_recv(),Ok(Request::Interrupt(k)) if k==key("b")));
    assert!(input.try_recv().is_err());
}

#[test]
fn pending_permission_can_be_answered_only_once_and_only_in_its_chat() {
    let (mut bridge, input, _output) = setup();
    let mut model = chat_view::Model::default();
    let mut chat = summary("a");
    let request = ChatAsk {
        chat: key("a"),
        ask: ChatAskId(4),
        can_allow_always: true,
        kind: AskKind::Permission {
            tool: "Read".into(),
            kind: ToolKind::Read,
            summary: "README".into(),
            title: None,
            edit: None,
        },
    };
    let commands = chat_view::permission_commands(&request);
    chat.asks.push(request);
    bridge.apply(&mut model, Update::Chat(chat));
    assert!(!bridge.answer(Some(key("b")), commands[0].1.clone()));
    assert!(bridge.answer(Some(key("a")), commands[1].1.clone()));
    assert!(!bridge.answer(Some(key("a")), commands[0].1.clone()));
    assert!(
        matches!(input.try_recv(),Ok(Request::Answer(k,ChatAskId(4),c)) if k==key("a") && *c==commands[1].1)
    );
    assert!(input.try_recv().is_err());
}

#[test]
fn dropped_worker_falls_back_to_saved_history() {
    let (mut bridge, _input, output) = setup();
    drop(output);
    let mut model = chat_view::Model::default();
    assert!(bridge.poll(&mut model, Some(key("a")), true));
    assert!(bridge.read_only());
    assert!(bridge
        .view(&model, Some(&key("a")), None, false)
        .1
        .is_none());
    assert!(!bridge.submit(Some(key("a")), "offline".into(), &[]));
}

impl Bridge {
    pub(crate) fn for_connection(connection: connection::Connection) -> std::io::Result<Self> {
        let (send, input) = channel();
        let (output, receive) = channel();
        let worker = std::thread::Builder::new().spawn(move || {
            let _ = serve_connected(&connection, &input, |event| {
                let _ = output.send(event);
            });
        })?;
        Ok(Self {
            link: Some(Link {
                send,
                receive,
                worker: Some(worker),
            }),
            ..Self::default()
        })
    }

    pub(crate) fn for_project(env: krad_domain::EnvironmentData) -> std::io::Result<Self> {
        let mut setup = krad_runtime::RuntimeSetup::default();
        setup.environments.state.environments.push(env);
        let client = krad_client::InProcess::new(krad_runtime::Runtime::start(setup)?);
        Self::for_client(client)
    }

    pub(crate) fn for_client(client: krad_client::InProcess) -> std::io::Result<Self> {
        let (send, input) = channel();
        let (output, receive) = channel();
        let worker = std::thread::Builder::new().spawn(move || {
            let _ = serve(&client, &input, |event| {
                let _ = output.send(event);
            });
        })?;
        Ok(Self {
            link: Some(Link {
                send,
                receive,
                worker: Some(worker),
            }),
            ..Self::default()
        })
    }
}

#[test]
fn terminal_queries_require_a_connected_runtime() -> Result<(), &'static str> {
    let (mut bridge, input, _output) = setup();
    let target = terminal::start::Target {
        host: krad_domain::Host::Local,
        key: key("a"),
        session: krad_domain::SessionId(3),
        root: std::env::temp_dir(),
    };
    let query = || {
        terminal::Model::default()
            .sync_target(Some(target.clone()))
            .ok_or("missing terminal query")
    };
    bridge.connected = false;
    assert!(!bridge.terminal(query()?));
    assert!(matches!(input.try_recv(), Err(TryRecvError::Empty)));
    bridge.connected = true;
    assert!(bridge.terminal(query()?));
    assert!(matches!(input.try_recv(), Ok(Request::Terminal(q)) if q.target == target));
    Ok(())
}

#[test]
fn composer_changes_follow_only_the_current_chat() {
    use crate::features::chat::ComposerAction;
    use krad_domain::Effort;
    let (mut bridge, input, _output) = setup();
    let mut model = chat_view::Model::default();
    model.pending_action = Some(ComposerAction::SetEffort(Effort::High));
    bridge.poll(&mut model, Some(key("a")), true);
    assert!(
        matches!(input.try_recv(), Ok(Request::Configure(target, command))
        if target == key("a") && matches!(command.as_ref(), ChatCommand::SetEffort { chat, effort: Some(Effort::High) } if chat == &target))
    );
    model.pending_action = Some(ComposerAction::SetEffort(Effort::Low));
    bridge.poll(&mut model, Some(key("b")), true);
    assert!(matches!(input.try_recv(), Ok(Request::Select(Some(target))) if target == key("b")));
    assert!(matches!(input.try_recv(), Err(TryRecvError::Empty)));
}

#[test]
fn review_reopens_with_a_fresh_request_after_navigation() {
    let (mut bridge, input, _output) = setup();
    let mut model = crate::features::review::Model::default();
    let mut tx = rune::Tx::default();
    let target = crate::features::review::Target {
        environment: key("a").environment,
        root: std::env::temp_dir(),
        harness: AgentPreset::ClaudeCode,
    };
    assert!(bridge.poll_review(&mut model, Some(target.clone()), &mut tx));
    let first = input.try_recv();
    assert!(matches!(first, Ok(Request::Review(_))));
    assert!(!bridge.poll_review(&mut model, Some(target.clone()), &mut tx));
    assert!(matches!(input.try_recv(), Err(TryRecvError::Empty)));
    let mut switched = target.clone();
    switched.harness = AgentPreset::Codex;
    assert!(!bridge.poll_review(&mut model, Some(switched), &mut tx));
    assert!(matches!(input.try_recv(), Err(TryRecvError::Empty)));
    model.selected_iid = Some(krad_domain::review::MergeRequestIid(412));
    bridge.poll_review(&mut model, None, &mut tx);
    assert_eq!(
        model.selected_iid,
        Some(krad_domain::review::MergeRequestIid(412))
    );
    assert!(bridge.poll_review(&mut model, Some(target), &mut tx));
    assert!(matches!(input.try_recv(), Ok(Request::Review(_))));
}

#[test]
fn settings_subscribe_once_and_never_while_locked() {
    let (mut bridge, input, _output) = setup();
    let mut model = live_settings::Model::from_settings(krad_domain::Settings::default());
    bridge.connected = false;
    bridge.offline = Some("Profile in use".into());
    assert!(bridge.poll_settings(&mut model));
    assert!(matches!(input.try_recv(), Err(TryRecvError::Empty)));
    bridge.connected = true;
    bridge.offline = None;
    bridge.poll_settings(&mut model);
    bridge.poll_settings(&mut model);
    assert!(matches!(
        input.try_recv(),
        Ok(Request::Settings(live_settings::Action::Subscribe))
    ));
    assert!(matches!(input.try_recv(), Err(TryRecvError::Empty)));
}

fn with_earlier(name: &str, len: usize) -> Box<SharedChat> {
    let mut chat = summary(name);
    chat.state.earlier = true;
    chat.tail.len = len;
    chat
}

#[test]
fn show_earlier_reaches_the_runtime_once_until_the_chat_changes() {
    use chat_view::Earlier;
    let (mut bridge, input, _output) = setup();
    let mut model = chat_view::Model::default();
    bridge.apply(&mut model, Update::Chat(with_earlier("a", 0)));
    let shown = bridge.summary.as_deref().map(|chat| bridge.earlier(chat));
    assert_eq!(shown, Some(Earlier::Available));
    bridge.request_earlier(&key("a"));
    bridge.request_earlier(&key("a"));
    assert!(matches!(
        input.try_recv(),
        Ok(Request::Configure(k, c)) if k == key("a") && *c == ChatCommand::ShowEarlier { chat: key("a") }
    ));
    assert!(input.try_recv().is_err());
    bridge.apply(&mut model, Update::Chat(with_earlier("a", 0)));
    let shown = bridge.summary.as_deref().map(|chat| bridge.earlier(chat));
    assert_eq!(shown, Some(Earlier::Loading));
    bridge.apply(&mut model, Update::Chat(with_earlier("a", 5)));
    let shown = bridge.summary.as_deref().map(|chat| bridge.earlier(chat));
    assert_eq!(shown, Some(Earlier::Available));
    bridge.request_earlier(&key("a"));
    assert!(matches!(input.try_recv(), Ok(Request::Configure(..))));
    bridge.apply(
        &mut model,
        Update::CommandFinished(key("a"), Err("no history".into())),
    );
    bridge.request_earlier(&key("a"));
    assert!(matches!(input.try_recv(), Ok(Request::Configure(..))));
}

#[test]
fn show_earlier_is_dropped_for_another_chat_or_a_read_only_runtime() {
    let (mut bridge, input, output) = setup();
    let mut model = chat_view::Model::default();
    bridge.apply(&mut model, Update::Chat(with_earlier("a", 0)));
    bridge.request_earlier(&key("b"));
    assert!(input.try_recv().is_err());
    bridge.request_earlier(&key("a"));
    assert!(matches!(input.try_recv(), Ok(Request::Configure(..))));
    bridge.poll(&mut model, Some(key("b")), true);
    assert!(matches!(input.try_recv(), Ok(Request::Select(Some(k))) if k == key("b")));
    assert!(bridge.reading.is_none());
    bridge.apply(&mut model, Update::Chat(with_earlier("b", 0)));
    bridge.apply(&mut model, Update::ReadOnly("Read only".into()));
    drop(output);
    bridge.request_earlier(&key("b"));
    assert!(input.try_recv().is_err());
}

#[test]
fn earlier_click_is_forwarded_only_if_the_same_chat_is_still_open() {
    for next in ["a", "b"] {
        let (bridge, input, _output) = setup();
        let mut state = crate::State::default();
        state.home.bridge = bridge;
        state.home.bridge.summary = Some(with_earlier("a", 0).into());
        let mut rt = rune::Runtime::new(
            state,
            |s, _| {
                s.home
                    .bridge
                    .view(&s.home.chat, Some(&key("a")), None, false)
                    .1
                    .unwrap_or_else(rune::el)
            },
            crate::WINDOW,
            rune::Env {
                system_dark: true,
                scale: 1.,
            },
        );
        rt.frame(0.);
        crate::test_support::press(&mut rt, "chat-earlier");
        let home = &mut rt.state.home;
        assert!(home.bridge.poll(&mut home.chat, Some(key(next)), true));
        if next == "a" {
            assert!(matches!(
                input.try_recv(),
                Ok(Request::Configure(k, c)) if k == key("a") && *c == ChatCommand::ShowEarlier { chat: key("a") }
            ));
        } else {
            assert!(matches!(input.try_recv(), Ok(Request::Select(Some(k))) if k == key("b")));
        }
        assert!(input.try_recv().is_err());
    }
}

#[test]
fn offline_drafts_remain_scoped_across_reconnect() {
    let (mut bridge, _input, _output) = setup();
    let mut model = chat_view::Model::default();
    bridge.apply(&mut model, Update::ReadOnly("Profile is locked".into()));
    bridge.poll(&mut model, Some(key("a")), true);
    model.restore_draft("Draft for A".into());
    bridge.poll(&mut model, Some(key("b")), true);
    assert_eq!(model.draft_text(), "");
    model.restore_draft("Draft for B".into());
    bridge.poll(&mut model, Some(key("a")), true);
    assert_eq!(model.draft_text(), "Draft for A");
    bridge.retry();
    bridge.apply(&mut model, Update::Connected);
    bridge.poll(&mut model, Some(key("a")), true);
    assert_eq!(model.draft_text(), "Draft for A");
    assert!(!bridge.submit(Some(key("a")), "unsent".into(), &[]));
}

#[test]
fn clicking_a_model_sends_its_id_only_to_the_chat_that_opened_the_picker(
) -> Result<(), &'static str> {
    for next in ["a", "b"] {
        let (mut bridge, input, _output) = setup();
        let id = krad_domain::ModelId::parse("test-choice").ok_or("invalid model")?;
        bridge.composer.models.push(chat_view::ModelChoice {
            id: id.clone(),
            name: "Readable name".into(),
            provider: "Provider".into(),
            context: String::new(),
        });
        let mut state = crate::State::default();
        state.home.bridge = bridge;
        let mut rt = rune::Runtime::new(
            state,
            |s, _| {
                s.home
                    .bridge
                    .view(&s.home.chat, Some(&key("a")), None, false)
                    .1
                    .unwrap_or_else(rune::el)
            },
            crate::WINDOW,
            rune::Env {
                system_dark: true,
                scale: 1.,
            },
        );
        rt.frame(0.);
        crate::test_support::press(&mut rt, "chat-model");
        rt.settle_all();
        rt.frame(0.);
        crate::test_support::press(&mut rt, "chat-model-option-0");
        let home = &mut rt.state.home;
        assert!(home.bridge.poll(&mut home.chat, Some(key(next)), true));
        if next == "a" {
            assert!(
                matches!(input.try_recv(), Ok(Request::Configure(target, command))
                if target == key("a") && *command == ChatCommand::SetModel { chat: key("a"), model: id })
            );
        } else {
            assert!(matches!(input.try_recv(), Ok(Request::Select(Some(k))) if k == key("b")));
        }
        assert!(input.try_recv().is_err());
    }
    Ok(())
}

mod timeline;

#[test]
fn stale_theme_selection_after_disconnect_does_not_queue_a_write() {
    let (mut bridge, input, _) = setup();
    bridge.offline = Some("Read only".into());
    bridge.toggle_appearance(true);
    assert!(matches!(input.try_recv(), Err(TryRecvError::Empty)));
}

#[test]
fn workspace_refresh_requests_only_the_selected_git_group() {
    let (mut bridge, input, _output) = setup();
    let group = krad_domain::GroupId(17);
    bridge.refresh_git("office", group);
    assert!(
        matches!(input.try_recv(),Ok(Request::RefreshGit(command)) if command.environment.as_str()=="office" && command.group==group && matches!(command.act,krad_protocol::GitAct::Refresh))
    );
    bridge.connected = false;
    bridge.refresh_git("office", group);
    assert!(input.try_recv().is_err());
}

mod question;
mod sign_in;

#[test]
fn context_readings_belong_to_the_chat_that_reported_them() {
    let (mut bridge, _input, _output) = setup();
    let mut model = chat_view::Model::default();
    let mut chat = summary("a");
    chat.state.context.tokens = Some(16_000);
    chat.state.context.window = Some(200_000);
    bridge.apply(&mut model, Update::Chat(chat.clone()));
    assert_eq!(bridge.chat_metrics(Some(&key("a"))).window, Some(200_000));
    bridge.poll(&mut model, Some(key("b")), true);
    bridge.apply(&mut model, Update::Chat(chat));
    assert_eq!(model.context.samples(), &[] as &[u64]);
    assert_eq!(bridge.chat_metrics(Some(&key("b"))).tokens, None);
    bridge.poll(&mut model, Some(key("a")), true);
    assert_eq!(model.context.samples(), [16_000]);
}

#[test]
fn the_wheel_scales_the_interface_only_with_the_command_key() {
    use krad_domain::ScaleStep;
    use krad_protocol::SettingsCommand;
    use rune::{MagnifyEvent, Mods, WheelEvent};

    const NOTCH: f32 = 40.;
    let (bridge, input, _output) = setup();
    let mut state = crate::State::default();
    state.home.bridge = bridge;
    let mut rt = rune::Runtime::new(
        state,
        |_: &crate::State, _| crate::shell::zoom::watched(rune::el().w_full().h_full()),
        (200., 100.),
        rune::Env::new(true, 1.),
    );
    rt.frame(1. / 60.);
    let turned = |cmd, dy| {
        let mut event = WheelEvent::new(0., dy).at(50., 50.);
        event.mods = Mods {
            cmd,
            ..Mods::default()
        };
        event
    };
    rt.wheel_event(turned(false, NOTCH));
    rt.frame(1. / 60.);
    assert!(input.try_recv().is_err());
    rt.wheel_event(turned(true, NOTCH));
    rt.frame(1. / 60.);
    assert!(matches!(
        input.try_recv(),
        Ok(Request::Appearance(SettingsCommand::StepInterfaceScale {
            step: ScaleStep::Bigger
        }))
    ));
    rt.wheel_event(turned(true, -NOTCH));
    rt.frame(1. / 60.);
    assert!(matches!(
        input.try_recv(),
        Ok(Request::Appearance(SettingsCommand::StepInterfaceScale {
            step: ScaleStep::Smaller
        }))
    ));
    rt.magnify_event(MagnifyEvent::new(0.5).at(50., 50.));
    rt.frame(1. / 60.);
    assert!(input.try_recv().is_err());
    rt.magnify_event(MagnifyEvent::new(0.5).at(50., 50.).wheel(true));
    rt.frame(1. / 60.);
    assert!(matches!(
        input.try_recv(),
        Ok(Request::Appearance(SettingsCommand::StepInterfaceScale {
            step: ScaleStep::Bigger
        }))
    ));
}

#[test]
fn an_open_picture_keeps_the_wheel_from_scaling_the_interface() {
    use crate::{
        features::chat::viewer::{self, Photo, Source, Viewer},
        ui::thumbnail::Gallery,
    };
    use rune::{MagnifyEvent, Mods, Provided, WheelEvent};
    use std::sync::Arc;

    const WINDOW: (f32, f32) = (800., 600.);
    let (bridge, input, _output) = setup();
    let mut state = crate::State::default();
    state.home.bridge = bridge;
    let photo = Photo {
        name: "shot.png".into(),
        source: Source::Bytes(Arc::default()),
    };
    let gallery = Provided::new(Gallery::new(Arc::new(|| {})));
    state.home.viewer = Viewer::new(gallery, [photo].into(), 0, "opener".into()).map(Box::new);
    assert!(state.home.viewer.is_some());
    let mut rt = rune::Runtime::new(
        state,
        |s: &crate::State, cx| {
            let shown = s
                .home
                .viewer
                .as_ref()
                .map(|open| viewer::view(open, cx.window_size()));
            crate::shell::zoom::watched(rune::el().w_full().h_full().children(shown))
        },
        WINDOW,
        rune::Env::new(true, 1.),
    );
    rt.frame(1. / 60.);
    let bar = crate::ui::BAR_HEIGHT + 10.;
    for y in [10., bar, WINDOW.1 / 2.] {
        let mut turned = WheelEvent::new(0., 40.).at(200., y);
        turned.mods = Mods {
            cmd: true,
            ..Mods::default()
        };
        rt.wheel_event(turned);
        rt.frame(1. / 60.);
        rt.magnify_event(MagnifyEvent::new(0.5).at(200., y).wheel(true));
        rt.frame(1. / 60.);
        assert!(input.try_recv().is_err(), "scaled from {y}");
    }
}

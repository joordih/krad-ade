use super::*;

#[test]
fn live_session_and_home_keep_separate_editable_drafts() -> Result<(), Box<dyn std::error::Error>> {
    use krad_domain::{EnvironmentData, EnvironmentName};
    let mut data = EnvironmentData::empty(EnvironmentName::new("workspace".into()));
    let root = std::env::temp_dir();
    data.add_group(root.clone(), None);
    let mut setup = krad_runtime::RuntimeSetup::default();
    setup.environments.state.environments.push(data);
    let client = krad_client::InProcess::new(krad_runtime::Runtime::start(setup)?);
    let (env, _) = crate::runtime::mutations::create(
        &client,
        "workspace",
        &root,
        krad_domain::AgentPreset::Gateway,
        krad_domain::ChatChoice::default(),
    )?;
    let mut state = State::default();
    state.home.bridge = crate::runtime::bridge::Bridge::for_project(env.clone())?;
    state.home.profile = Load::Ready(Profile {
        environments: vec![env.into()],
        ..Profile::default()
    });
    let mut rt = Runtime::new(
        state,
        app_view,
        WINDOW,
        Env {
            system_dark: true,
            scale: 1.,
        },
    );
    rt.set_strict_keys(true);
    rt.frame(0.);
    wait_for(&mut rt, "session-live-chat");
    assert_eq!(rt.state.home.changes_views, 0);
    assert_eq!(rt.state.home.terminal_views, 0);
    assert!(rt.find("Show side panel").is_some());
    let type_draft = |rt: &mut Runtime<State>, name: &str, value: &str| {
        press(rt, name);
        rt.key(KeyEvent {
            key: Key::Text(value.into()),
            mods: rune::Mods::default(),
        });
        rt.frame(0.01);
    };
    type_draft(&mut rt, "chat-draft", "session draft");
    assert_eq!(rt.state.home.chat.draft_text(), "session draft");
    let (x, y) = rt.find("New chat tab").ok_or("missing +")?;
    rt.secondary_down(x, y);
    rt.secondary_up(x, y);
    rt.frame(0.01);
    type_draft(&mut rt, "new-chat-draft", "second chat");
    rt.update(|s, tx| {
        assert!(commands::key(
            s,
            &KeyEvent {
                key: Key::Escape,
                mods: rune::Mods::default(),
            },
            tx
        ));
    });
    rt.frame(0.01);
    assert_eq!(rt.state.home.page, Page::Session);
    wait_for(&mut rt, "session-live-chat");
    assert_eq!(rt.state.home.chat.draft_text(), "session draft");
    press(&mut rt, "Home");
    type_draft(&mut rt, "new-chat-draft", "home draft");
    assert_eq!(rt.state.home.start_chat.draft.text, "home draft");
    rt.update(|s, tx| {
        s.home.poll(tx);
    });
    rt.frame(0.01);
    press(&mut rt, "rail-session-0-0");
    wait_for(&mut rt, "session-live-chat");
    assert_eq!(rt.state.home.chat.draft_text(), "session draft");
    press(&mut rt, "Home");
    assert_eq!(rt.state.home.start_chat.draft.text, "home draft");
    Ok(())
}

#[test]
fn home_keeps_the_composer_and_restores_each_workspaces_draft() {
    let mut state = State::default();
    let (send, receive) = std::sync::mpsc::channel();
    let profile = Profile {
        environments: ["First", "Second"]
            .into_iter()
            .map(|name| Environment {
                id: name.into(),
                name: name.into(),
                local: true,
                groups: vec![Group {
                    root: std::env::temp_dir(),
                    name: name.into(),
                    sessions: vec![profile::Session {
                        title: "Existing".into(),
                        ..Default::default()
                    }],
                    ..Default::default()
                }],
                ..Default::default()
            })
            .collect(),
        ..Default::default()
    };
    assert!(send.send(Ok(profile)).is_ok());
    state.home.profile = Load::Pending(receive);
    let mut rt = Runtime::new(
        state,
        app_view,
        WINDOW,
        Env {
            system_dark: true,
            scale: 1.,
        },
    );
    rt.set_strict_keys(true);
    rt.update(|s, tx| {
        s.home.poll(tx);
    });
    rt.frame(0.);
    assert!(rt.find("home-arcade").is_some());
    for (name, next) in [("First", "workspace-1"), ("Second", "workspace-0")] {
        assert!(rt.find("new-chat-draft").is_some());
        assert_eq!(rt.state.home.start_chat.draft.text, "");
        press(&mut rt, "new-chat-draft");
        rt.key(KeyEvent {
            key: Key::Text(name.into()),
            mods: rune::Mods::default(),
        });
        rt.frame(0.);
        assert_eq!(rt.state.home.start_chat.draft.text, name);
        press(&mut rt, "Workspaces");
        press(&mut rt, next);
        rt.settle_all();
        rt.frame(0.);
        assert_eq!(rt.state.home.page, Page::NewChat);
        assert!(rt.find("session-side").is_none());
    }
    assert_eq!(rt.state.home.start_chat.draft.text, "First");
}

#[test]
fn window_bar_hosts_chat_tabs_and_reopens_a_closed_chat() {
    use crate::features::session::header::tests::session;
    let mut profile = sessions_profile();
    let mut selected = session();
    selected.id = Some(krad_domain::SessionId(1));
    profile.environments[0].groups[0].sessions.push(selected);
    let mut rt = sessions_scene(WINDOW.0);
    rt.update(|s, _| {
        s.home.profile = Load::Ready(profile);
        s.home.open_in_group(0, 0);
    });
    rt.settle_all();
    rt.frame(0.);
    let bounds = |rt: &Runtime<State>, key: &str| rt.presented(key).map_or([0.; 4], |(r, _)| r);
    let title = bounds(&rt, "session-title");
    let search = bounds(&rt, "Search");
    let first = bounds(&rt, &crate::test_support::tab_key(&rt, 1));
    assert!(title[1] > first[1] + first[3]);
    assert!((first[1] + first[3] / 2. - search[1] - search[3] / 2.).abs() < 1.);
    assert_eq!(first[2], 224.);
    crate::test_support::press_tab(&mut rt, 2);
    assert_eq!(rt.state.home.detail.active(&session()), Some(2));
    crate::test_support::press_tab_close(&mut rt, 2);
    assert!(rt.find(&crate::test_support::tab_key(&rt, 2)).is_none());
    assert_eq!(rt.state.home.detail.active(&session()), Some(1));
    press(&mut rt, "Chat tabs");
    press(&mut rt, "choose-pane-2");
    assert_eq!(rt.state.home.detail.active(&session()), Some(2));
    assert!(rt.find(&crate::test_support::tab_key(&rt, 2)).is_some());
    press(&mut rt, "session-overflow");
    press(&mut rt, "session-menu-settings");
    assert_eq!(rt.state.home.page, Page::Settings);
}

#[test]
fn session_rename_is_confirmed_by_the_runtime_and_keeps_the_same_id() -> std::io::Result<()> {
    use krad_domain::{EnvironmentData, EnvironmentName, SessionSpec};
    let mut data = EnvironmentData::empty(EnvironmentName::new("rename".into()));
    let group = data.add_group(std::env::temp_dir(), None);
    data.new_session(
        Some(group),
        SessionSpec {
            name: "Before".into(),
        },
    );
    let id = data.sessions[0].id;
    let mut rt = sessions_scene(WINDOW.0);
    rt.state.home.bridge = crate::runtime::bridge::Bridge::for_project(data.clone())?;
    rt.update(|s, _| {
        s.home.profile = Load::Ready(Profile {
            environments: vec![data.into()],
            ..Default::default()
        });
        s.home.open_in_group(0, 0);
    });
    rt.frame(0.);
    press(&mut rt, "session-overflow");
    wait_for(&mut rt, "session-menu-rename");
    rt.settle_all();
    rt.frame(0.);
    press(&mut rt, "session-menu-rename");
    assert!(rt.state.home.menu == Menu::Rename);
    assert!(rt.find("session-name").is_some());
    rt.key(KeyEvent {
        key: Key::Text("After".into()),
        mods: rune::Mods::default(),
    });
    rt.frame(0.);
    rt.key(KeyEvent {
        key: Key::Enter,
        mods: rune::Mods::default(),
    });
    rt.frame(0.);
    let deadline = std::time::Instant::now() + Duration::from_secs(5);
    while rt.state.home.rename.pending() {
        assert!(std::time::Instant::now() < deadline);
        rt.update(|s, tx| {
            s.home.poll(tx);
        });
        rt.frame(0.01);
        std::thread::sleep(Duration::from_millis(5));
    }
    let renamed = rt.state.home.group().and_then(|g| g.sessions.first());
    assert_eq!(
        renamed.map(|s| (s.id, s.title.as_str())),
        Some((Some(id), "After"))
    );
    assert!(rt.find("session-name").is_none());
    Ok(())
}

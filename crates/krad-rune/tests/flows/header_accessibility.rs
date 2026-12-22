use crate::{
    features::session::header::tests::pane,
    runtime::profile::{self, Environment, Group, Profile},
    shell::{Load, Menu},
    test_support::press,
    view as app_view, Page, State, WINDOW,
};
use krad_domain::NodeKind;
use rune::{Env, Key, KeyEvent, Mods, Runtime};
use serde_json::Value;

const STEP: f64 = 1. / 60.;
const MAX_TABS: usize = 200;
const SPACE: &str = " ";
const NARROW: (f32, f32) = (600., 900.);
const TOGGLE: &str = "Toggle sidebar";
const CHANGE_VIEW: &str = "Change view";

fn state(session: usize) -> State {
    let mut state = State::default();
    state.home.profile = Load::Ready(Profile {
        environments: vec![Environment {
            name: "Workspace".into(),
            host: "host".into(),
            groups: vec![Group {
                name: "krad".into(),
                sessions: ["Split runtime", "ACP transport", "Fix reconnect"]
                    .into_iter()
                    .map(|title| profile::Session {
                        title: title.into(),
                        waiting: title == "Fix reconnect",
                        panes: vec![pane(1, title, NodeKind::Chat)],
                        ..Default::default()
                    })
                    .collect(),
                ..Group::default()
            }],
            ..Environment::default()
        }],
        ..Profile::default()
    });
    state.home.page = Page::Session;
    state.home.session = Some(session);
    state
}

fn scene(size: (f32, f32), session: usize) -> Runtime<State> {
    let mut rt = Runtime::new(
        state(session),
        app_view,
        size,
        Env {
            system_dark: true,
            scale: 1.,
        },
    );
    rt.set_strict_keys(true);
    rt.frame(0.);
    rt
}

fn folded(size: (f32, f32), session: usize) -> Runtime<State> {
    let mut rt = scene(size, session);
    rt.update(|s, _| s.home.collapsed = true);
    rt.frame(STEP);
    rt.settle_all();
    rt.frame(STEP);
    rt
}

fn semantics(rt: &Runtime<State>, key: &str) -> Value {
    let nodes: Vec<Value> = serde_json::from_str(&rt.a11y_json()).unwrap_or_default();
    let suffix = format!("/{key}");
    let node = nodes.into_iter().find(|node| {
        node["p"]
            .as_str()
            .is_some_and(|path| path.ends_with(&suffix))
    });
    assert!(node.is_some(), "Missing {key}");
    node.unwrap_or_default()
}

fn focused(rt: &Runtime<State>) -> Option<String> {
    rt.elements()
        .into_iter()
        .find(|element| element.focused && !element.exiting)
        .and_then(|element| element.key)
}

fn key(rt: &mut Runtime<State>, key: Key) {
    rt.key(KeyEvent {
        key,
        mods: Mods::default(),
    });
    rt.frame(STEP);
}

fn tab_until(rt: &mut Runtime<State>, found: impl Fn(&str) -> bool) -> Option<String> {
    for _ in 0..MAX_TABS {
        if let Some(current) = focused(rt).filter(|current| found(current)) {
            return Some(current);
        }
        key(rt, Key::Tab);
    }
    None
}

#[test]
fn toggle_sidebar_reports_whether_the_docked_sidebar_is_open() {
    let mut rt = scene(WINDOW, 0);
    assert_eq!(semantics(&rt, TOGGLE)["x"], true);
    assert_eq!(
        tab_until(&mut rt, |current| current == TOGGLE).as_deref(),
        Some(TOGGLE)
    );
    key(&mut rt, Key::Text(SPACE.into()));
    assert_eq!(semantics(&rt, TOGGLE)["x"], false);
    assert_eq!(focused(&rt).as_deref(), Some(TOGGLE));
    key(&mut rt, Key::Text(SPACE.into()));
    assert_eq!(semantics(&rt, TOGGLE)["x"], true);
}

#[test]
fn toggle_sidebar_reports_whether_the_projects_menu_is_open() {
    let mut rt = scene(NARROW, 0);
    assert_eq!(semantics(&rt, TOGGLE)["x"], false);
    press(&mut rt, TOGGLE);
    assert_eq!(semantics(&rt, TOGGLE)["x"], true);
}

#[test]
fn change_view_is_a_button_that_opens_the_views_menu_from_the_keyboard() {
    for size in [NARROW, WINDOW] {
        let mut rt = scene(size, 0);
        assert_eq!(semantics(&rt, CHANGE_VIEW)["x"], false);
        assert!(rt.find_by_role("button", CHANGE_VIEW).is_ok());
        assert_eq!(
            tab_until(&mut rt, |name| name == CHANGE_VIEW).as_deref(),
            Some(CHANGE_VIEW)
        );
        key(&mut rt, Key::Text(SPACE.into()));
        assert!(rt.state.home.menu == Menu::Views);
        assert_eq!(focused(&rt).as_deref(), Some("view-Sessions"));
        key(&mut rt, Key::Down);
        assert!(rt.find("view-Editor").is_none());
        assert_eq!(focused(&rt).as_deref(), Some("view-Notes"));
        assert_eq!(rt.state.home.page, Page::Session);
        key(&mut rt, Key::Enter);
        assert_eq!(rt.state.home.page, Page::Notes);
    }
}

#[test]
fn loading_sessions_keeps_header_controls_stable() {
    let mut rt = folded(WINDOW, 0);
    let mut profile = Load::Idle;
    rt.update(|s, _| std::mem::swap(&mut profile, &mut s.home.profile));
    rt.frame(STEP);
    assert!(rt.find("session-tab-strip").is_none());
    rt.update(|s, _| std::mem::swap(&mut profile, &mut s.home.profile));
    rt.frame(STEP);
    assert!(rt.find("session-tab-strip").is_some());
}

#[test]
fn grid_keeps_the_chat_and_collapsed_sidebar_until_a_session_is_chosen() {
    let mut rt = folded(WINDOW, 1);
    rt.update(|s, tx| s.home.chat.add_to_draft("Unsent", tx));
    press(&mut rt, "All sessions");
    assert_eq!(semantics(&rt, "All sessions")["x"], true);
    assert!(rt.find("home-session-detail").is_some());
    assert!(rt.state.home.collapsed);
    assert_eq!(rt.state.home.selected(), Some(1));
    rt.update(|s, tx| {
        assert!(crate::on_key(
            s,
            &KeyEvent {
                key: Key::Escape,
                mods: Mods::default()
            },
            tx
        ));
    });
    rt.frame(STEP);
    assert!(rt.find("session-switcher").is_none());
    assert_eq!(rt.state.home.chat.draft_text(), "Unsent");
    assert_eq!(focused(&rt).as_deref(), Some("All sessions"));
    key(&mut rt, Key::Text(SPACE.into()));
    assert_eq!(focused(&rt).as_deref(), Some("switch-session-0"));
    key(&mut rt, Key::Down);
    assert_eq!(focused(&rt).as_deref(), Some("switch-session-1"));
    key(&mut rt, Key::Down);
    key(&mut rt, Key::Enter);
    assert_eq!(rt.state.home.selected(), Some(2));
    assert!(rt.find("session-switcher").is_none());
}

#[test]
fn grid_mounts_only_visible_choices_and_dismisses_outside() {
    let mut rt = folded(WINDOW, 0);
    rt.update(|s, _| {
        if let Load::Ready(profile) = &mut s.home.profile {
            profile.environments[0].groups[0]
                .sessions
                .resize_with(7_077, profile::Session::default);
        }
    });
    press(&mut rt, "All sessions");
    assert!(rt.find("switch-session-0").is_some());
    assert!(rt.find("switch-session-7076").is_none());
    rt.pointer_down(620., 430.);
    rt.pointer_up(620., 430.);
    rt.frame(STEP);
    assert!(rt.find("session-switcher").is_none());
    assert!(rt.find("home-session-detail").is_some());
}

#[test]
fn the_grid_is_only_available_without_the_sidebar_and_settings_opens_directly() {
    let mut rt = scene(WINDOW, 0);
    assert!(rt.find("All sessions").is_none());
    press(&mut rt, TOGGLE);
    rt.settle_all();
    rt.frame(STEP);
    assert!(rt.find("All sessions").is_some());
    press(&mut rt, TOGGLE);
    rt.settle_all();
    rt.frame(STEP);
    assert!(rt.find("All sessions").is_none());
    press(&mut rt, "Open settings");
    assert_eq!(rt.state.home.page, Page::Settings);
}

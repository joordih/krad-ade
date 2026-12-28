use super::{
    cost, panes, tokens, view_rich, Metrics, Overflow, ACTIVITY, MENU, OVERFLOW, READOUT, STATUS,
};
use crate::{
    runtime::profile::{Environment, Group, Pane, Profile, Session},
    test_support::press,
    test_support::{enter, focused, key, semantics},
    Page, State, WINDOW,
};
use krad_domain::{NodeKind, TerminalId};
use rune::{Env, Key, Runtime, Tx};
use std::cell::Cell;

thread_local! {
    static OPEN: Cell<bool> = const { Cell::new(false) };
    static STARTED: Cell<bool> = const { Cell::new(false) };
    static SCENE: Cell<(&'static str, Metrics, bool)> =
        const { Cell::new(("Live", Metrics { working: false, tokens: None, window: None, cost_cents: None }, true)) };
}

fn toggle(_: &mut State) {
    OPEN.with(|open| open.set(!open.get()));
}

fn start(_: &mut State, _: &mut Tx) {
    STARTED.with(|started| started.set(true));
}

pub(crate) fn pane(id: u64, title: &str, kind: NodeKind) -> Pane {
    Pane {
        text_scale: krad_domain::TextScale::default(),
        id: TerminalId(id),
        cloud: false,
        title: title.into(),
        kind,
        lines: std::sync::Arc::default(),
        file: None,
        transcript: None,
        extension: None,
    }
}

pub(crate) fn session() -> Session {
    Session {
        title: "Work".into(),
        last_chat: Some(TerminalId(2)),
        panes: vec![
            pane(1, "Shell", NodeKind::Terminal),
            pane(2, "Discussion", NodeKind::Chat),
            pane(3, "Notes", NodeKind::Chat),
        ],
        ..Session::default()
    }
}

fn scene() -> Runtime<State> {
    let mut session = session();
    session.panes[0].kind = NodeKind::Chat;
    let mut state = State::default();
    state.home.set_test_profile(Profile {
        environments: vec![Environment {
            groups: vec![Group {
                sessions: vec![session],
                ..Group::default()
            }],
            ..Environment::default()
        }],
        ..Profile::default()
    });
    state.home.navigate(Page::Session);
    let mut rt = Runtime::new(
        state,
        |s: &State, _| {
            rune::col()
                .w_full()
                .child(panes::strip(&s.home, &s.home.open_tabs(), 224.))
        },
        WINDOW,
        Env {
            system_dark: true,
            scale: 1.,
        },
    );
    rt.set_strict_keys(true);
    rt.frame(0.);
    rt
}

fn selected(rt: &Runtime<State>) -> Vec<bool> {
    (0..3)
        .map(|index| semantics(rt, &format!("pane-{index}"))["se"] == true)
        .collect()
}

#[test]
fn panes_are_a_tablist_that_marks_the_active_pane() {
    let rt = scene();
    let list = semantics(&rt, "session-panes");
    assert_eq!(
        (&list["o"], &list["t"]),
        (&"tablist".into(), &"Open tabs".into())
    );
    assert_eq!(semantics(&rt, "pane-0")["o"], "tab");
    assert_eq!(selected(&rt), [false, true, false]);
}

#[test]
fn keyboard_enters_on_the_active_pane_and_selects_on_enter_only() {
    let mut rt = scene();
    assert_eq!(enter(&mut rt, "pane-").as_deref(), Some("pane-1"));
    key(&mut rt, Key::Left);
    assert_eq!(focused(&rt).as_deref(), Some("pane-0"));
    assert_eq!(selected(&rt), [false, true, false]);
    key(&mut rt, Key::Enter);
    assert_eq!(selected(&rt), [true, false, false]);
    assert_eq!(focused(&rt).as_deref(), Some("pane-0"));
}

fn header(status: &'static str, metrics: Metrics, new_session: bool) -> Runtime<State> {
    SCENE.with(|scene| scene.set((status, metrics, new_session)));
    let scene = |_: &State, _: &mut rune::Cx<State>| {
        let (status, metrics, new_session) = SCENE.with(Cell::get);
        let overflow = Overflow {
            split: None,
            review: false,
            rename: None,
            open: OPEN.with(Cell::get),
            toggle,
            new_session: new_session.then_some(start as fn(&mut State, &mut Tx)),
        };
        let group = Group {
            name: "krad-ade".into(),
            ..Group::default()
        };
        rune::col()
            .w_full()
            .child(view_rich(
                &group,
                &session(),
                status,
                metrics,
                true,
                Some(overflow),
            ))
            .children(overflow.open.then(|| super::menu(overflow)))
    };
    let state = State {
        preview: true,
        ..Default::default()
    };
    let mut rt = Runtime::new(
        state,
        scene,
        WINDOW,
        Env {
            system_dark: true,
            scale: 1.,
        },
    );
    rt.frame(0.);
    rt
}

#[test]
fn tokens_read_compactly() {
    assert_eq!(
        [0, 326, 999, 1_000, 12_400, 12_000, 999_999, 1_200_000, 25_000_000].map(tokens),
        ["0", "326", "999", "1k", "12.4k", "12k", "999.9k", "1.2M", "25M"]
    );
}

#[test]
fn cost_reads_as_dollars_and_cents() {
    assert_eq!(
        [0, 5, 215, 1_000].map(cost),
        ["$0.00", "$0.05", "$2.15", "$10.00"]
    );
}

#[test]
fn readout_joins_tokens_and_cost() {
    let both = Metrics {
        working: true,
        tokens: Some(326),
        window: None,
        cost_cents: Some(215),
    };
    assert_eq!(both.readout().as_deref(), Some("326 · $2.15"));
    let cost_only = Metrics {
        cost_cents: Some(215),
        ..Metrics::default()
    };
    assert_eq!(cost_only.readout().as_deref(), Some("$2.15"));
    assert_eq!(Metrics::default().readout(), None);
}

#[test]
fn live_status_shows_the_readout_instead_of_text() {
    let busy = Metrics {
        working: true,
        tokens: Some(326),
        window: None,
        cost_cents: Some(215),
    };
    let rt = header("Live", busy, true);
    assert!(rt.find(STATUS).is_none());
    assert!(rt.find(ACTIVITY).is_some());
    assert!(rt.find(READOUT).is_some());
    let idle = header("Live", Metrics::default(), true);
    assert!(idle.find(STATUS).is_none());
    assert!(idle.find(ACTIVITY).is_none());
    let read_only = header("Read only", Metrics::default(), true);
    assert!(read_only.find(STATUS).is_some());
}

#[test]
fn overflow_toggles_the_menu_and_navigates() {
    let mut rt = header("Live", Metrics::default(), true);
    assert!(rt.find(MENU).is_none());
    press(&mut rt, OVERFLOW);
    rt.frame(0.);
    assert!(rt.find(MENU).is_some());
    press(&mut rt, "session-menu-settings");
    rt.frame(0.);
    assert_eq!(rt.state.page, Page::Settings);
    assert!(rt.find(MENU).is_none());
}

#[test]
fn new_session_runs_its_action_and_hides_without_one() {
    let mut rt = header("Live", Metrics::default(), true);
    press(&mut rt, OVERFLOW);
    rt.frame(0.);
    press(&mut rt, "session-menu-new");
    assert!(STARTED.with(Cell::get));
    assert!(!OPEN.with(Cell::get));
    let mut bare = header("Live", Metrics::default(), false);
    press(&mut bare, OVERFLOW);
    bare.frame(0.);
    assert!(bare.find("session-menu-new").is_none());
    assert!(bare.find("session-menu-editor").is_some());
}

use super::{fit, Fit, TabWidth, MAX_TAB, MIN_TAB, TAB, TAB_GAP};
use crate::{
    features::session::header::tests::pane,
    runtime::profile::{Environment, Group, Profile, Session},
    shell::{Load, OpenTab},
    test_support::press,
    Page, State,
};
use krad_domain::{NodeKind, SessionId, TerminalId};
use rune::{Env, KeyPlatform, Runtime};

const WIDE: (f32, f32) = (1920., 900.);
const STEP: f64 = 1. / 60.;

fn chats(id: u64, title: &str, terminals: &[u64]) -> Session {
    Session {
        id: Some(SessionId(id)),
        title: title.into(),
        panes: terminals
            .iter()
            .map(|id| pane(*id, &format!("{title} {id}"), NodeKind::Chat))
            .collect(),
        ..Session::default()
    }
}

fn state() -> State {
    let group = |name: &str, sessions| Group {
        name: name.into(),
        root: std::env::temp_dir().join(name),
        sessions,
        ..Group::default()
    };
    let mut state = State::default();
    state.home.profile = Load::Ready(Profile {
        environments: vec![
            Environment {
                id: "local".into(),
                local: true,
                groups: vec![
                    group(
                        "krad",
                        vec![chats(1, "Runtime", &[11, 12]), chats(2, "Transport", &[21])],
                    ),
                    group("atria", vec![chats(3, "Tables", &[31])]),
                ],
                ..Environment::default()
            },
            Environment {
                id: "other".into(),
                groups: vec![group("away", vec![chats(1, "Elsewhere", &[11])])],
                ..Environment::default()
            },
        ],
        ..Profile::default()
    });
    state
}

fn scene(state: State) -> Runtime<State> {
    let mut rt = Runtime::new(
        state,
        crate::view,
        WIDE,
        Env {
            system_dark: true,
            scale: 1.,
        },
    );
    rt.set_key_platform(KeyPlatform::Mac);
    rt.set_strict_keys(true);
    rt.frame(0.);
    rt
}

fn opened() -> Runtime<State> {
    let mut state = state();
    state.home.open_in_group(0, 0);
    state.home.open_in_group(0, 1);
    state.home.open_in_group(1, 0);
    scene(state)
}

fn ids(rt: &Runtime<State>) -> Vec<u64> {
    rt.state
        .home
        .open_tabs()
        .iter()
        .filter_map(OpenTab::id)
        .map(TerminalId::as_u64)
        .collect()
}

fn key(rt: &Runtime<State>, id: u64) -> String {
    rt.state
        .home
        .open_tabs()
        .iter()
        .find(|tab| tab.id() == Some(TerminalId(id)))
        .map_or_else(String::new, OpenTab::key)
}

fn active(rt: &Runtime<State>) -> Option<u64> {
    let home = &rt.state.home;
    home.open_tabs()
        .iter()
        .find(|tab| home.tab_is_active(tab))
        .and_then(OpenTab::id)
        .map(TerminalId::as_u64)
}

fn press_tab(rt: &mut Runtime<State>, id: u64) {
    let key = key(rt, id);
    press(rt, &key);
    rt.settle_all();
    rt.frame(STEP);
}

fn presented(rt: &Runtime<State>) -> Vec<f32> {
    ids(rt)
        .into_iter()
        .filter_map(|id| rt.presented(&key(rt, id)).map(|(bounds, _)| bounds[0]))
        .collect()
}

#[test]
fn every_view_shows_the_same_tabs_in_the_same_order() {
    let mut rt = opened();
    let all = [11, 12, 21, 31];
    assert_eq!(ids(&rt), all);
    for id in [11, 31, 21, 12] {
        press_tab(&mut rt, id);
        assert_eq!(ids(&rt), all, "after choosing {id}");
        assert_eq!(active(&rt), Some(id));
    }
    rt.update(|s, _| s.home.collapsed = true);
    rt.settle_all();
    rt.frame(STEP);
    let places = presented(&rt);
    assert_eq!(places.len(), all.len());
    for page in [Page::Notes, Page::Review, Page::Session, Page::NewChat] {
        rt.update(|s, _| s.home.navigate(page));
        rt.settle_all();
        rt.frame(STEP);
        assert_eq!(ids(&rt), all, "{page:?}");
        assert_eq!(presented(&rt), places, "{page:?}");
    }
    rt.update(|s, _| s.home.navigate(Page::Editor));
    rt.frame(STEP);
    assert_eq!(ids(&rt), all);
    for id in all {
        assert!(rt.find(&key(&rt, id)).is_none(), "{id} in the editor");
    }
}

fn open_tab(rt: &Runtime<State>, id: u64) -> Result<crate::shell::OpenTab, &'static str> {
    rt.state
        .home
        .open_tabs()
        .into_iter()
        .find(|tab| tab.id() == Some(TerminalId(id)))
        .ok_or("the tab is not open")
}

#[test]
fn a_tab_in_the_editor_changes_its_chat_without_leaving_it() -> Result<(), &'static str> {
    let mut rt = opened();
    rt.update(|s, _| s.home.navigate(Page::Editor));
    rt.frame(STEP);
    assert_eq!(active(&rt), Some(31));
    for id in [21, 12, 31] {
        let tab = open_tab(&rt, id)?;
        rt.update(|s, tx| s.home.open_tab(tab, tx));
        rt.frame(STEP);
        assert_eq!(rt.state.home.page, Page::Editor);
        assert_eq!(active(&rt), Some(id));
        assert_eq!(ids(&rt), [11, 12, 21, 31]);
    }
    rt.update(|s, _| s.home.navigate(Page::Session));
    rt.frame(STEP);
    assert_eq!(active(&rt), Some(31));
    Ok(())
}

#[test]
fn a_tab_from_another_view_opens_its_chat() {
    let mut rt = opened();
    rt.update(|s, _| s.home.navigate(Page::Notes));
    rt.frame(STEP);
    assert_eq!(active(&rt), None);
    press_tab(&mut rt, 12);
    assert_eq!(rt.state.home.page, Page::Session);
    assert_eq!(active(&rt), Some(12));
}

#[test]
fn closing_a_tab_moves_to_its_neighbour_even_in_another_session() {
    let mut rt = opened();
    press_tab(&mut rt, 21);
    let close = format!("close-{}", key(&rt, 21));
    press(&mut rt, &close);
    rt.settle_all();
    rt.frame(STEP);
    assert_eq!(ids(&rt), [11, 12, 31]);
    assert_eq!(active(&rt), Some(31));
    let close = format!("close-{}", key(&rt, 11));
    press(&mut rt, &close);
    rt.settle_all();
    rt.frame(STEP);
    assert_eq!(ids(&rt), [12, 31]);
    assert_eq!(active(&rt), Some(31));
    press_tab(&mut rt, 12);
    assert_eq!(ids(&rt), [12, 31]);
    rt.update(|s, _| s.home.open_in_group(0, 1));
    rt.frame(STEP);
    assert_eq!(ids(&rt), [12, 31, 21]);
    for _ in 0..3 {
        rt.update(|s, tx| {
            s.home.close_tabs(false, tx);
        });
        rt.frame(STEP);
    }
    assert_eq!(rt.state.home.page, Page::NewChat);
    assert_eq!(rt.state.home.open_tabs(), []);
}

#[test]
fn closing_tabs_in_the_editor_never_leaves_it() -> Result<(), &'static str> {
    let mut rt = opened();
    rt.update(|s, _| s.home.navigate(Page::Editor));
    rt.frame(STEP);
    for left in [vec![11, 12, 21], vec![11, 12], vec![11], vec![]] {
        let id = active(&rt).unwrap_or_default();
        let tab = open_tab(&rt, id)?;
        rt.update(|s, tx| s.home.close_open_tab(&tab, tx));
        rt.frame(STEP);
        assert_eq!(ids(&rt), left);
        assert_eq!(rt.state.home.page, Page::Editor);
    }
    rt.update(|s, _| s.home.navigate(Page::Session));
    rt.frame(STEP);
    assert_eq!(active(&rt), Some(11));
    Ok(())
}

#[test]
fn tabs_belong_to_their_workspace_and_leave_with_their_session() {
    let mut rt = opened();
    rt.update(|s, _| s.home.select_environment(1));
    rt.frame(STEP);
    rt.update(|s, _| s.home.open_in_group(0, 0));
    rt.frame(STEP);
    assert_eq!(ids(&rt), [11]);
    rt.update(|s, _| s.home.select_environment(0));
    rt.update(|s, _| s.home.open_in_group(0, 0));
    rt.frame(STEP);
    assert_eq!(ids(&rt), [11, 12, 21, 31]);
    rt.update(|s, _| {
        if let Load::Ready(profile) = &mut s.home.profile {
            profile.environments[0].groups[0].sessions.remove(1);
        }
    });
    rt.frame(STEP);
    assert_eq!(ids(&rt), [11, 12, 31]);
}

#[test]
fn fit_shrinks_tabs_before_hiding_any() {
    let preferred = TabWidth::default();
    let all = 6. * TAB + 5. * TAB_GAP;
    assert_eq!(
        fit(6, all, preferred),
        Fit {
            shown: 6,
            width: TAB
        }
    );
    let shrunk = fit(6, all - 60., preferred);
    assert_eq!(shrunk.shown, 6);
    assert!((shrunk.width - (TAB - 10.)).abs() < 0.01);
    let three = 3. * MIN_TAB + 2. * TAB_GAP;
    assert_eq!(fit(6, three, preferred).shown, 3);
    assert_eq!(fit(2, three, preferred).shown, 2);
    assert_eq!(fit(6, MIN_TAB - 1., preferred).shown, 0);
    assert_eq!(fit(0, three, preferred).shown, 0);
}

#[test]
fn tab_width_stays_within_bounds() {
    let mut width = TabWidth::default();
    width.set(0.);
    assert_eq!(fit(1, 1000., width).width, MIN_TAB);
    width.set(10_000.);
    assert_eq!(fit(1, 1000., width).width, MAX_TAB);
}

#[test]
fn a_chat_uncovered_by_its_panel_connects_again() {
    let mut state = state();
    state.home.open_in_group(0, 0);
    state.home.toggle_side_panel(&mut rune::Tx::default());
    let mut rt = Runtime::new(
        state,
        crate::view,
        (780., 700.),
        Env {
            system_dark: true,
            scale: 1.,
        },
    );
    rt.set_strict_keys(true);
    rt.frame(0.);
    rt.frame(STEP);
    assert!(rt.find("session-chat").is_none());
    assert_eq!(rt.state.home.chat_covers, 1);
    assert!(rt.state.home.chat_key().is_none());
    press(&mut rt, "Hide side panel");
    rt.settle_all();
    rt.frame(STEP);
    assert!(rt.find("session-chat").is_some());
    assert_eq!(rt.state.home.chat_covers, 0);
    assert!(rt.state.home.chat_key().is_some());
}

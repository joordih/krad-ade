use super::{CLOSE, OPEN, RESIZE, SIDE_MAX, SIDE_MIN, STEP};
use crate::{
    features::session::{header::tests::session, view, Frame},
    runtime::profile::Group,
    test_support::press,
    test_support::{chosen, enter, focused, key, semantics},
    Page, State, WINDOW,
};
use krad_domain::SessionId;
use rune::{El, Env, Key, Runtime};

const FILES: &str = "Files changed";
const TERMINAL: &str = "Terminal";
const SIDE: &str = "session-side";
const CHAT: &str = "session-chat";
const WIDE: f32 = 1440.;
const SMALLER: f32 = 1100.;
const NARROW: f32 = 800.;
const SIDEBAR: f32 = 240.;
const CHAT_MIN: f32 = 500.;
const DIVIDER: f32 = 8.;
const FRAME: f64 = 1. / 60.;
const DRAG_STEPS: u8 = 6;
const TOLERANCE: f32 = 0.5;

fn render(s: &State, width: f32, docked: bool) -> El {
    let mut session = session();
    session.id = Some(SessionId(7));
    view(
        &s.home.detail,
        &s.home.chat,
        &Group::default(),
        &session,
        || ("Read only", None),
        &Frame {
            width: width - if docked { 240. } else { 0. },
            docked,
            ..Frame::default()
        },
    )
}

#[derive(Clone, Copy)]
enum Window {
    Wide,
    Smaller,
    Narrow,
}

impl From<Window> for Page {
    fn from(window: Window) -> Self {
        match window {
            Window::Wide => Page::Session,
            Window::Smaller => Page::Motion,
            Window::Narrow => Page::Notes,
        }
    }
}

fn window(s: &State) -> Window {
    match s.page {
        Page::Motion => Window::Smaller,
        Page::Notes => Window::Narrow,
        _ => Window::Wide,
    }
}

fn scene(start: Window) -> Runtime<State> {
    let mut rt = Runtime::new(
        State::default(),
        |s: &State, _| match window(s) {
            Window::Wide => render(s, WIDE, true),
            Window::Smaller => render(s, SMALLER, true),
            Window::Narrow => render(s, NARROW, false),
        },
        WINDOW,
        Env {
            system_dark: true,
            scale: 1.,
        },
    );
    rt.set_strict_keys(true);
    resize_window(&mut rt, start);
    settled(&mut rt);
    if !matches!(start, Window::Narrow) {
        press(&mut rt, OPEN);
        settled(&mut rt);
    }
    rt
}

fn settled(rt: &mut Runtime<State>) {
    rt.settle_all();
    rt.frame(FRAME);
}

fn shown(rt: &mut Runtime<State>, key: &str) -> bool {
    settled(rt);
    rt.find(key).is_some()
}

fn width(rt: &Runtime<State>) -> f32 {
    rt.presented(SIDE).map_or(f32::NAN, |(bounds, _)| bounds[2])
}

fn assert_width(rt: &mut Runtime<State>, expected: f32) {
    settled(rt);
    let actual = width(rt);
    assert!(
        (actual - expected).abs() < TOLERANCE,
        "side panel is {actual} wide, expected {expected}"
    );
}

fn drag_divider(rt: &mut Runtime<State>, dx: f32) {
    let found = rt.find(RESIZE);
    assert!(found.is_some(), "Missing {RESIZE}");
    let (x, y) = found.unwrap_or_default();
    rt.pointer_move(x, y);
    rt.pointer_down(x, y);
    rt.frame(FRAME);
    for step in 1..=DRAG_STEPS {
        let at = x + dx * f32::from(step) / f32::from(DRAG_STEPS);
        rt.pointer_move(at, y);
        rt.frame(FRAME);
    }
    rt.pointer_up(x + dx, y);
    rt.frame(FRAME);
}

fn resize_window(rt: &mut Runtime<State>, to: Window) {
    rt.update(|s, _| s.page = to.into());
    rt.frame(FRAME);
}

#[test]
fn empty_context_ring_aligns_with_the_side_panel_button() -> Result<(), String> {
    for size in [Window::Narrow, Window::Wide] {
        let mut rt = scene(size);
        if rt.find(CLOSE).is_some() {
            press(&mut rt, CLOSE);
            settled(&mut rt);
        }
        let center = |key| {
            rt.presented(key)
                .map(|([_, top, _, height], _)| top + height / 2.)
                .ok_or_else(|| format!("missing {key}"))
        };
        let ring = center(crate::features::session::header::ACTIVITY)?;
        let panel = center(OPEN)?;
        assert!(
            (ring - panel).abs() <= TOLERANCE,
            "ring {ring}, panel {panel}"
        );
    }
    Ok(())
}

#[test]
fn keyboard_switches_the_side_panel_and_keeps_its_content_in_step() {
    let mut rt = scene(Window::Wide);
    assert_eq!(chosen(&rt), [true, false]);
    assert!(shown(&mut rt, "changes-content"));
    assert_eq!(enter(&mut rt, FILES).as_deref(), Some(FILES));
    key(&mut rt, Key::Right);
    key(&mut rt, Key::Enter);
    assert!(rt.state.home.detail.terminal_tab());
    assert_eq!(chosen(&rt), [false, true]);
    assert!(shown(&mut rt, "terminal-content"));
    assert!(!shown(&mut rt, "changes-content"));
    assert_eq!(focused(&rt).as_deref(), Some(TERMINAL));
}

#[test]
fn dragging_the_divider_resizes_the_panel_within_its_bounds() {
    let mut rt = scene(Window::Wide);
    assert_width(&mut rt, SIDE_MAX);
    drag_divider(&mut rt, 120.);
    assert_width(&mut rt, SIDE_MAX - 120.);
    drag_divider(&mut rt, -60.);
    assert_width(&mut rt, SIDE_MAX - 60.);
    drag_divider(&mut rt, 1000.);
    assert_width(&mut rt, SIDE_MIN);
    drag_divider(&mut rt, -1000.);
    assert_width(&mut rt, SIDE_MAX);
}

#[test]
fn a_cancelled_drag_puts_the_divider_back() {
    let mut rt = scene(Window::Wide);
    drag_divider(&mut rt, 100.);
    let (x, y) = rt.find(RESIZE).unwrap_or_default();
    rt.pointer_down(x, y);
    rt.frame(FRAME);
    rt.pointer_move(x + 80., y);
    rt.frame(FRAME);
    assert_width(&mut rt, SIDE_MAX - 180.);
    rt.cancel_pointer();
    rt.frame(FRAME);
    assert_width(&mut rt, SIDE_MAX - 100.);
    assert!(rt.state.home.detail.side.drag.is_none());
}

#[test]
fn the_divider_is_a_separator_the_keyboard_moves() {
    let mut rt = scene(Window::Wide);
    let divider = semantics(&rt, RESIZE);
    assert_eq!(divider["o"], "separator");
    assert_eq!(divider["t"], RESIZE);
    assert_eq!(enter(&mut rt, RESIZE).as_deref(), Some(RESIZE));
    key(&mut rt, Key::Right);
    assert_width(&mut rt, SIDE_MAX - STEP);
    key(&mut rt, Key::Right);
    assert_width(&mut rt, SIDE_MAX - 2. * STEP);
    key(&mut rt, Key::Left);
    assert_width(&mut rt, SIDE_MAX - STEP);
    key(&mut rt, Key::End);
    assert_width(&mut rt, SIDE_MIN);
    key(&mut rt, Key::Home);
    assert_width(&mut rt, SIDE_MAX);
    assert_eq!(focused(&rt).as_deref(), Some(RESIZE));
}

#[test]
fn closing_and_reopening_keeps_the_width_and_the_tab() {
    let mut rt = scene(Window::Wide);
    press(&mut rt, TERMINAL);
    drag_divider(&mut rt, 100.);
    press(&mut rt, CLOSE);
    assert!(!shown(&mut rt, SIDE));
    assert!(!shown(&mut rt, RESIZE));
    assert!(shown(&mut rt, CHAT));
    assert_eq!(rt.state.home.chat_covers, 0);
    assert_eq!(focused(&rt).as_deref(), Some(OPEN));
    key(&mut rt, Key::Text(" ".into()));
    assert!(shown(&mut rt, SIDE));
    assert!(shown(&mut rt, "terminal-content"));
    assert_width(&mut rt, SIDE_MAX - 100.);
    assert_eq!(focused(&rt).as_deref(), Some(CLOSE));
}

#[test]
fn the_close_and_open_controls_are_reachable_by_tab() {
    let mut rt = scene(Window::Wide);
    assert_eq!(enter(&mut rt, CLOSE).as_deref(), Some(CLOSE));
    key(&mut rt, Key::Text(" ".into()));
    assert!(!shown(&mut rt, SIDE));
    assert_eq!(focused(&rt).as_deref(), Some(OPEN));
    key(&mut rt, Key::Text(" ".into()));
    assert!(shown(&mut rt, SIDE));
}

#[test]
fn the_chosen_width_survives_a_window_too_small_for_it() {
    let mut rt = scene(Window::Wide);
    drag_divider(&mut rt, 80.);
    assert_width(&mut rt, SIDE_MAX - 80.);
    resize_window(&mut rt, Window::Smaller);
    let room = SMALLER - SIDEBAR - CHAT_MIN - DIVIDER;
    assert_width(&mut rt, room);
    assert!(shown(&mut rt, CHAT));
    resize_window(&mut rt, Window::Wide);
    assert_width(&mut rt, SIDE_MAX - 80.);
}

#[test]
fn a_narrow_window_opens_the_panel_in_place_of_the_chat() {
    let mut rt = scene(Window::Narrow);
    assert!(!shown(&mut rt, SIDE));
    assert!(shown(&mut rt, CHAT));
    press(&mut rt, OPEN);
    assert!(shown(&mut rt, SIDE));
    assert!(!shown(&mut rt, CHAT));
    assert_eq!(rt.state.home.chat_covers, 1);
    assert!(!shown(&mut rt, RESIZE));
    assert_width(&mut rt, WINDOW.0);
    press(&mut rt, TERMINAL);
    assert!(shown(&mut rt, "terminal-content"));
    press(&mut rt, CLOSE);
    assert!(!shown(&mut rt, SIDE));
    assert!(shown(&mut rt, CHAT));
    assert_eq!(rt.state.home.chat_covers, 0);
    assert_eq!(focused(&rt).as_deref(), Some(OPEN));
}

#[test]
fn wide_and_narrow_windows_remember_their_own_panel() {
    let mut rt = scene(Window::Wide);
    press(&mut rt, TERMINAL);
    resize_window(&mut rt, Window::Narrow);
    assert!(!shown(&mut rt, SIDE));
    assert!(shown(&mut rt, CHAT));
    press(&mut rt, OPEN);
    assert!(shown(&mut rt, "terminal-content"));
    resize_window(&mut rt, Window::Wide);
    assert!(shown(&mut rt, SIDE));
    assert!(shown(&mut rt, CHAT));
    press(&mut rt, CLOSE);
    resize_window(&mut rt, Window::Narrow);
    assert!(shown(&mut rt, SIDE));
    assert!(!shown(&mut rt, CHAT));
    resize_window(&mut rt, Window::Wide);
    assert!(!shown(&mut rt, SIDE));
    assert!(shown(&mut rt, OPEN));
}

#[test]
fn the_tab_strip_stays_at_the_top_and_only_the_mounted_pane_is_active() {
    let mut rt = scene(Window::Wide);
    let bounds = |rt: &Runtime<State>, key: &str| rt.presented(key).map_or([0.; 4], |(r, _)| r);
    let top = bounds(&rt, SIDE)[1];
    let tabs = bounds(&rt, FILES);
    assert!(
        (tabs[1] - top - 10.).abs() < TOLERANCE,
        "{tabs:?}, panel top {top}"
    );
    assert_eq!(rt.state.home.changes_views, 1);
    assert_eq!(rt.state.home.terminal_views, 0);
    press(&mut rt, TERMINAL);
    settled(&mut rt);
    assert_eq!(rt.state.home.changes_views, 0);
    assert_eq!(rt.state.home.terminal_views, 1);
    press(&mut rt, CLOSE);
    settled(&mut rt);
    assert_eq!(rt.state.home.changes_views, 0);
    assert_eq!(rt.state.home.terminal_views, 0);
}

#[test]
fn resizing_keeps_the_selected_diff_loaded_in_both_layouts() {
    let mut rt = scene(Window::Wide);
    let path = std::path::Path::new("second.rs");
    let file_diff = |name: &str| {
        format!(
            "diff --git a/{name} b/{name}\n--- a/{name}\n+++ b/{name}\n@@ -1 +1 @@\n-old\n+new\n"
        )
    };
    let files = krad_domain::parse_patch(&(file_diff("first.rs") + &file_diff("second.rs")));
    rt.update(|s, _| s.home.detail.changes.set_patches(Ok(files)));
    settled(&mut rt);
    press(&mut rt, "session-diff-file-1");
    rt.update(|s, _| {
        let detail = krad_domain::parse_patch(&file_diff("second.rs")).remove(0);
        s.home.detail.changes.set_detail(path, Ok(detail));
    });
    settled(&mut rt);
    for compact in [true, false] {
        let distance = SIDE_MAX - SIDE_MIN;
        drag_divider(&mut rt, if compact { distance } else { -distance });
        assert_width(&mut rt, if compact { SIDE_MIN } else { SIDE_MAX });
        assert_eq!(shown(&mut rt, "Browse changed files"), compact);
        assert_eq!(shown(&mut rt, "session-diff-file-1"), !compact);
        assert!(shown(&mut rt, "session-diff-body-second.rs"));
        let changes = &rt.state.home.detail.changes;
        assert_eq!(changes.selected_path(), Some(path));
        assert_eq!(changes.requested_path(), None);
        assert!(changes.fingerprints().is_some());
    }
}

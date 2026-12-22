use super::{problems_label, Problem, UtilityTab};
use crate::{
    test_support::press,
    test_support::{enter, focused, key, semantics},
    State, WINDOW,
};
use krad_domain::ProblemSeverity;
use rune::{el, Env, Key, Runtime};
use std::path::PathBuf;

const TERMINAL: &str = "editor-util-terminal";
const PROBLEMS: &str = "editor-util-problems";
const ACTIVITY: &str = "editor-util-activity";
const TOGGLE: &str = "editor-utilities-toggle";
const LIVE_TERMINAL: &str = "live-pty-terminal";

fn problem(path: Option<&str>, line: Option<usize>) -> Problem {
    Problem {
        severity: ProblemSeverity::Warning,
        message: "unused result".into(),
        path: path.map(PathBuf::from),
        line,
    }
}

fn scene(problems: Vec<Problem>) -> Runtime<State> {
    let mut state = State::default();
    state.home.editor.problems = problems;
    let mut rt = Runtime::new(
        state,
        |s: &State, _| {
            let terminal = el().key(LIVE_TERMINAL).focusable(true).grow(1.);
            let activity = vec!["cargo check finished".to_owned()];
            crate::features::editor::view_full(
                &s.home.editor,
                &s.home.drafts,
                Some(terminal.into()),
                None,
                &activity,
                WINDOW,
                None,
            )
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

fn selected(rt: &Runtime<State>) -> [bool; 3] {
    [TERMINAL, PROBLEMS, ACTIVITY].map(|tab| semantics(rt, tab)["se"] == true)
}

#[test]
fn utility_tabs_are_a_tablist_with_a_labelled_panel() {
    let rt = scene(vec![problem(Some("session.rs"), Some(18))]);
    let list = semantics(&rt, "editor-util-tabs");
    assert_eq!(
        (&list["o"], &list["t"]),
        (&"tablist".into(), &"Utilities".into())
    );
    for tab in [TERMINAL, PROBLEMS, ACTIVITY] {
        assert_eq!(semantics(&rt, tab)["o"], "tab");
    }
    assert_eq!(selected(&rt), [true, false, false]);
    assert_eq!(semantics(&rt, PROBLEMS)["d"], "1 problem");
    assert_eq!(semantics(&rt, "editor-util-body-terminal")["o"], "tabpanel");
    assert!(rt.find(TOGGLE).is_none());
    assert!(rt.find("add-terminal").is_none());
    let tree = rt.find("project-files").unwrap_or_default();
    let terminal = rt.find(TERMINAL).unwrap_or_default();
    assert!(tree.0 < terminal.0 && tree.1 < terminal.1);
}

#[test]
fn the_compact_header_opens_the_terminal_from_activity() {
    let mut state = State::default();
    state.home.editor.set_utility_tab(UtilityTab::Activity);
    let mut rt = Runtime::new(
        state,
        |s, _| {
            super::drawer(
                &s.home.editor,
                None,
                &[],
                240.,
                160.,
                Some(super::open_terminal_button()),
            )
        },
        (240., 160.),
        Env::new(true, 1.),
    );
    rt.set_strict_keys(true);
    rt.frame(0.);
    let (x, y) = rt.find("add-terminal").unwrap_or_default();
    let (tab_x, tab_y) = rt.find(ACTIVITY).unwrap_or_default();
    assert!(x > tab_x && x < 240. && (y - tab_y).abs() < 1.);
    press(&mut rt, "add-terminal");
    assert_eq!(selected(&rt), [true, false, false]);
    assert!(rt.find("editor-util-body-terminal").is_some());
}

#[test]
fn arrows_move_between_tabs_and_enter_or_space_opens_them() {
    let mut rt = scene(Vec::new());
    assert_eq!(enter(&mut rt, TERMINAL).as_deref(), Some(TERMINAL));
    key(&mut rt, Key::Right);
    assert_eq!(focused(&rt).as_deref(), Some(PROBLEMS));
    assert_eq!(rt.state.home.editor.utility_tab, UtilityTab::Terminal);
    key(&mut rt, Key::Enter);
    assert_eq!(rt.state.home.editor.utility_tab, UtilityTab::Problems);
    assert_eq!(selected(&rt), [false, true, false]);
    assert_eq!(focused(&rt).as_deref(), Some(PROBLEMS));
    key(&mut rt, Key::Right);
    key(&mut rt, Key::Text(" ".into()));
    assert_eq!(selected(&rt), [false, false, true]);
    key(&mut rt, Key::Right);
    assert_eq!(focused(&rt).as_deref(), Some(TERMINAL));
    key(&mut rt, Key::Down);
    assert_eq!(focused(&rt).as_deref(), Some(TERMINAL));
}

#[test]
fn arrows_inside_the_terminal_stay_with_the_terminal() {
    let mut rt = scene(Vec::new());
    assert_eq!(
        enter(&mut rt, LIVE_TERMINAL).as_deref(),
        Some(LIVE_TERMINAL)
    );
    for arrow in [Key::Left, Key::Right, Key::Up, Key::Down] {
        key(&mut rt, arrow);
    }
    assert_eq!(focused(&rt).as_deref(), Some(LIVE_TERMINAL));
    assert_eq!(rt.state.home.editor.utility_tab, UtilityTab::Terminal);
}

#[test]
fn hiding_the_panel_keeps_the_file_browser_visible() {
    let mut rt = scene(vec![problem(Some("session.rs"), Some(18))]);
    rt.update(|s, _| s.home.editor.toggle_panel());
    rt.frame(0.);
    assert!(rt.find(LIVE_TERMINAL).is_none());
    assert_eq!(enter(&mut rt, LIVE_TERMINAL), None);
    assert!(rt.find("project-files").is_some());
    assert!(rt.find(PROBLEMS).is_none());
    rt.update(|s, _| s.home.editor.set_utility_tab(UtilityTab::Problems));
    rt.frame(0.);
    assert!(!rt.state.home.editor.panel_hidden);
    assert!(rt.find("editor-problem-0").is_some());
}

#[test]
fn problems_list_moves_with_up_and_down_over_rows_with_a_place() {
    let mut rt = scene(vec![
        problem(Some("session.rs"), Some(18)),
        problem(None, None),
        problem(Some("bus.rs"), None),
    ]);
    press(&mut rt, PROBLEMS);
    assert_eq!(semantics(&rt, "editor-problems-list")["g"], "ul");
    assert_eq!(
        enter(&mut rt, "editor-problem-").as_deref(),
        Some("editor-problem-0")
    );
    key(&mut rt, Key::Down);
    assert_eq!(focused(&rt).as_deref(), Some("editor-problem-2"));
    key(&mut rt, Key::Up);
    assert_eq!(focused(&rt).as_deref(), Some("editor-problem-0"));
}

#[test]
fn activity_replaces_the_terminal_and_keeps_the_file_browser() {
    let mut rt = scene(Vec::new());
    press(&mut rt, ACTIVITY);
    assert!(rt.find("editor-activity-0").is_some());
    assert!(rt.find(LIVE_TERMINAL).is_none());
    assert!(rt.find("project-files").is_some());
}

#[test]
fn problem_count_reads_in_singular_and_plural() {
    assert_eq!(
        [0, 1, 3].map(problems_label),
        ["0 problems", "1 problem", "3 problems"].map(String::from)
    );
}

#[test]
fn a_problem_no_server_can_fix_explains_why_and_returns_to_the_list() {
    let mut rt = scene(vec![problem(Some("session.rs"), Some(18))]);
    press(&mut rt, PROBLEMS);
    assert!(rt.find("editor-problem-fix-0").is_none());
    rt.state.home.editor.ask_fix(0);
    press(&mut rt, PROBLEMS);
    assert!(rt.find("editor-problems-list").is_none());
    assert_eq!(semantics(&rt, "editor-quick-fix")["t"], "Quick fix");
    assert_eq!(semantics(&rt, "editor-quick-fix-status")["o"], "status");
    press(&mut rt, "editor-quick-fix-close");
    assert!(rt.find("editor-quick-fix").is_none());
    assert!(rt.find("editor-problem-0").is_some());
}

#[test]
fn scrolling_thousands_of_diagnostics_mounts_only_visible_rows() {
    let mut state = State::default();
    state.home.editor.problems = (1..=7000)
        .map(|line| problem(Some("bus.rs"), Some(line)))
        .collect();
    state.home.editor.set_utility_tab(UtilityTab::Problems);
    let mut rt = Runtime::new(
        state,
        |s, _| crate::features::editor::view(&s.home.editor, &s.home.drafts),
        WINDOW,
        Env {
            system_dark: true,
            scale: 1.,
        },
    );
    rt.set_strict_keys(true);
    rt.settle_all();
    rt.frame(0.);
    let mounted = |rt: &Runtime<State>| {
        rt.elements()
            .into_iter()
            .filter(|e| {
                e.key
                    .as_deref()
                    .is_some_and(|k| k.starts_with("diagnostic-"))
            })
            .count()
    };
    assert!((1..100).contains(&mounted(&rt)), "mounted {}", mounted(&rt));
    assert!(rt.find("editor-problem-0").is_some());
    let (x, y) = rt.find("editor-problems-list").unwrap_or_default();
    for _ in 0..15 {
        rt.wheel(x, y, -260.);
        rt.frame(0.016);
    }
    rt.settle_all();
    rt.frame(0.016);
    assert!(rt.find("editor-problem-0").is_none());
    assert!((1..100).contains(&mounted(&rt)), "mounted {}", mounted(&rt));
}

use super::{LIST_GAP, ROW, SECTION_GAP};
use crate::{
    runtime::profile::{self, Environment, Group, Profile},
    ui::Load,
    view as app_view, Page, State, WINDOW,
};
use rune::{Env, Key, KeyEvent, Mods, Runtime};
use serde_json::Value;

const TOLERANCE: f32 = 0.1;
const STEP: f64 = 1. / 60.;
const MAX_TABS: usize = 200;
const SPACE: &str = " ";
const ROWS: [&str; 2] = ["rail-session-0-0", "rail-session-0-1"];
const HUGE_GROUPS: usize = 20;
const HUGE_SESSIONS: usize = 500;
const MOUNT_LIMIT: usize = 200;

fn profile() -> Profile {
    Profile {
        environments: vec![Environment {
            name: "Workspace".into(),
            groups: vec![Group {
                id: Some(krad_domain::GroupId(1)),
                name: "krad".into(),
                sessions: ["Split runtime", "Fix reconnect"]
                    .into_iter()
                    .map(|title| profile::Session {
                        title: title.into(),
                        waiting: title == "Fix reconnect",
                        ..Default::default()
                    })
                    .collect(),
                ..Group::default()
            }],
            ..Environment::default()
        }],
        ..Profile::default()
    }
}

fn scene() -> Runtime<State> {
    scene_with(profile(), false)
}

fn huge() -> Profile {
    let groups = (0..HUGE_GROUPS)
        .map(|group| Group {
            name: format!("project {group}"),
            sessions: (0..HUGE_SESSIONS)
                .map(|index| profile::Session {
                    title: format!("Session {index}"),
                    ..Default::default()
                })
                .collect(),
            ..Group::default()
        })
        .chain(std::iter::once(Group {
            name: "quiet".into(),
            ..Group::default()
        }))
        .collect();
    Profile {
        environments: vec![Environment {
            name: "Workspace".into(),
            groups,
            ..Environment::default()
        }],
        ..Profile::default()
    }
}

fn scene_with(profile: Profile, home: bool) -> Runtime<State> {
    let mut state = State::default();
    state.home.profile = Load::Ready(profile);
    if home {
        state.home.page = Page::NewChat;
    }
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
    rt
}

fn rect(rt: &Runtime<State>, key: &str) -> [f32; 4] {
    let rect = rt.presented(key).map(|(rect, _)| rect);
    assert!(rect.is_some(), "Missing {key}");
    rect.unwrap_or_default()
}

fn close(a: f32, b: f32) -> bool {
    (a - b).abs() < TOLERANCE
}

#[test]
fn rail_rows_follow_the_design_rhythm() {
    let rt = scene();
    let home = rect(&rt, "Home");
    let search = rect(&rt, "Search sessions");
    assert!(
        close(home[3], ROW) && close(search[3], ROW),
        "{home:?} {search:?}"
    );
    assert!(
        close(search[1] - home[1], ROW + LIST_GAP),
        "{home:?} {search:?}"
    );
    let last = rt.presented("New session").map_or(search, |(rect, _)| rect);
    let header = rect(&rt, "project-0");
    let first = rect(&rt, "rail-session-0-0");
    assert!(
        close(header[1] - (last[1] + last[3]), SECTION_GAP + LIST_GAP)
            && close(first[1] - header[1], ROW + LIST_GAP),
        "{last:?} {first:?}"
    );
    assert!(close(first[3], ROW), "{first:?}");
    assert!(
        first[0] > home[0] && close(first[0] + first[2], home[0] + home[2]),
        "{home:?} {first:?}"
    );
}

#[test]
fn only_waiting_sessions_show_the_waiting_dot() {
    let rt = scene();
    assert!(rt.find("rail-session-0-0-waiting").is_none());
    let dot = rect(&rt, "rail-session-0-1-waiting");
    let row = rect(&rt, "rail-session-0-1");
    assert!(
        close(dot[2], super::DOT) && close(dot[3], super::DOT),
        "{dot:?}"
    );
    assert!(
        close(dot[1] + dot[3] / 2., row[1] + row[3] / 2.),
        "{dot:?} {row:?}"
    );
}

#[test]
fn notices_match_the_workspace_and_pane_and_prioritize_questions() {
    use krad_domain::{
        AttentionKind, AttentionTarget, EnvironmentName, NodeKind, TerminalId, Timestamp,
    };
    let session = profile::Session {
        panes: [1, 2, 3]
            .map(|id| profile::Pane {
                text_scale: krad_domain::TextScale::default(),
                id: TerminalId(id),
                cloud: false,
                title: String::new(),
                kind: NodeKind::Chat,
                lines: std::sync::Arc::default(),
                file: None,
                transcript: None,
                extension: None,
            })
            .into(),
        ..Default::default()
    };
    let notice = |env: &str, id, kind| krad_protocol::AttentionNotice {
        target: AttentionTarget::new(EnvironmentName::new(env.into()), TerminalId(id)),
        kind,
        at: Timestamp::now(),
        title: String::new(),
    };
    let items = [
        notice("other", 1, AttentionKind::Permission),
        notice("here", 4, AttentionKind::Ask),
        notice("here", 1, AttentionKind::Finished),
        notice("here", 2, AttentionKind::Error),
        notice("here", 3, AttentionKind::Ask),
    ];
    assert!(super::notice_for(&items[..2], "here", &session).is_none());
    for i in 2..items.len() {
        assert_eq!(
            super::notice_for(&items[..=i], "here", &session),
            Some(&items[i])
        );
    }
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

fn current(rt: &Runtime<State>) -> Vec<&'static str> {
    ["Home", ROWS[0], ROWS[1]]
        .into_iter()
        .filter(|key| semantics(rt, key)["cu"] == "page")
        .collect()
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

fn tab_to(rt: &mut Runtime<State>, target: &str) {
    for _ in 0..MAX_TABS {
        if focused(rt).as_deref() == Some(target) {
            return;
        }
        key(rt, Key::Tab);
    }
    assert_eq!(focused(rt).as_deref(), Some(target));
}

#[test]
fn the_open_session_row_is_current_and_names_its_status() {
    let rt = scene();
    assert_eq!(rt.state.home.selected(), Some(1));
    assert_eq!(current(&rt), [ROWS[1]]);
    assert_eq!(semantics(&rt, ROWS[1])["d"], "Waiting for input");
    assert_eq!(semantics(&rt, ROWS[0])["d"], Value::Null);
}

#[test]
fn keyboard_opens_a_rail_session_and_home() {
    let mut rt = scene();
    tab_to(&mut rt, ROWS[0]);
    key(&mut rt, Key::Text(SPACE.into()));
    assert_eq!(rt.state.home.selected(), Some(0));
    assert_eq!(current(&rt), [ROWS[0]]);
    tab_to(&mut rt, "Home");
    key(&mut rt, Key::Text(SPACE.into()));
    assert_eq!(rt.state.home.selected(), None);
    assert_eq!(semantics(&rt, "Home")["cu"], "page");
}

fn rail_rows(rt: &Runtime<State>) -> usize {
    rt.elements()
        .into_iter()
        .filter(|element| {
            element
                .key
                .as_deref()
                .is_some_and(|key| key.starts_with("rail-session-") && !key.ends_with("-waiting"))
        })
        .count()
}

#[test]
fn a_huge_project_builds_only_the_sessions_near_the_viewport() {
    let rt = scene_with(huge(), false);
    let first = rect(&rt, "rail-session-0-0");
    let second = rect(&rt, "rail-session-0-1");
    assert!(
        close(second[1] - first[1], ROW + LIST_GAP),
        "{first:?} {second:?}"
    );
    let last = HUGE_GROUPS - 1;
    let tail = format!("rail-session-{last}-{}", HUGE_SESSIONS - 1);
    assert!(rt.find(&tail).is_none());
    let built = rail_rows(&rt);
    assert!(built > 0 && built < MOUNT_LIMIT, "{built}");
    assert_eq!(current(&rt), [ROWS[0]]);
}

#[test]
fn a_huge_project_keeps_project_headers_on_home() {
    let rt = scene_with(huge(), true);
    assert_eq!(rt.state.home.selected(), None);
    let header = rect(&rt, "project-0");
    let first = rect(&rt, "rail-session-0-0");
    assert!(
        close(first[1] - header[1], ROW + LIST_GAP),
        "{header:?} {first:?}"
    );
    assert!(rt.find(&format!("project-{HUGE_GROUPS}")).is_none());
    assert!(rail_rows(&rt) < MOUNT_LIMIT);
}

#[test]
fn rail_slots_place_headers_sessions_empty_rows_and_gaps() {
    use super::rail::{Rail, Slot};
    let profile = huge();
    let env = &profile.environments[0];
    let rail = Rail::new(env, None, |_| false);
    let per_group = HUGE_SESSIONS + 2;
    assert_eq!(rail.count, per_group * HUGE_GROUPS + 3);
    assert_eq!(rail.slot(0), Some((0, Slot::Project)));
    assert_eq!(rail.slot(1), Some((0, Slot::Session(0))));
    assert_eq!(rail.slot(per_group - 1), Some((0, Slot::Spacer)));
    assert_eq!(rail.slot(per_group), Some((1, Slot::Project)));
    let quiet = per_group * HUGE_GROUPS;
    assert_eq!(rail.slot(quiet + 1), Some((HUGE_GROUPS, Slot::Empty)));
    assert_eq!(rail.key(quiet + 1), format!("project-{HUGE_GROUPS}-empty"));
    assert_eq!(rail.slot(quiet + 2), Some((HUGE_GROUPS, Slot::Spacer)));
}

#[test]
fn subagents_in_worktrees_hang_from_their_lead_and_are_no_project() {
    use super::rail::{Rail, Slot};
    use krad_domain::{GroupId, SessionId, WorkerNest};
    let group = |id: u64, sessions: &[u64]| Group {
        id: Some(GroupId(id)),
        sessions: sessions
            .iter()
            .map(|id| profile::Session {
                id: Some(SessionId(*id)),
                ..Default::default()
            })
            .collect(),
        ..Group::default()
    };
    let env = Environment {
        groups: vec![
            group(1, &[1, 2]),
            group(2, &[3]),
            group(3, &[4]),
            group(4, &[]),
            group(5, &[5]),
        ],
        ..Environment::default()
    };
    let nest = WorkerNest {
        leads: [(3, 1), (4, 3)]
            .map(|(worker, lead)| (SessionId(worker), SessionId(lead)))
            .into(),
        groups: [2, 3, 4].map(GroupId).into(),
    };
    let rail = Rail::new(&env, Some(&nest), |_| false);
    let keys: Vec<_> = (0..rail.count).map(|row| rail.key(row)).collect();
    assert_eq!(
        keys,
        [
            "project-0-header",
            "project-0-session-0",
            "project-1-session-0",
            "project-2-session-0",
            "project-0-session-1",
            "project-0-gap",
            "project-4-header",
            "project-4-session-0",
            "project-4-gap",
        ]
    );
    assert_eq!(rail.slot(6), Some((4, Slot::Project)));
}

#[test]
fn folding_a_project_hides_its_sessions_and_keeps_its_count_and_status() {
    let mut rt = scene();
    crate::test_support::press(&mut rt, "project-0-fold");
    rt.frame(STEP);
    assert!(rt.find(ROWS[0]).is_none() && rt.find(ROWS[1]).is_none());
    assert!(rt.find("project-0-waiting").is_some());
    assert_eq!(semantics(&rt, "project-0")["d"], "Waiting for input");
    assert_eq!(rt.state.home.selected(), Some(1));

    rt.update(|s, _| s.home.open_in_group(0, 0));
    rt.frame(STEP);
    assert_eq!(current(&rt), [ROWS[0]]);
    assert!(rt.find("project-0-waiting").is_none());
}

#[test]
fn the_arrow_of_a_project_belongs_to_its_button() {
    let mut rt = scene();
    let header = rect(&rt, "project-0");
    let arrow = rect(&rt, "project-0-fold");
    assert!(
        arrow[0] >= header[0] && arrow[0] + arrow[2] <= header[0] + header[2],
        "{header:?} {arrow:?}"
    );
    assert_eq!(semantics(&rt, "project-0")["x"], true);
    crate::test_support::press(&mut rt, "project-0");
    rt.frame(STEP);
    assert_eq!(semantics(&rt, "project-0")["x"], false);
}

#[test]
fn pressing_the_open_project_folds_it_and_pressing_again_unfolds_it() {
    let mut rt = scene();
    crate::test_support::press(&mut rt, "project-0");
    rt.frame(STEP);
    assert!(rt.find(ROWS[0]).is_none());
    crate::test_support::press(&mut rt, "project-0");
    rt.frame(STEP);
    assert!(rt.find(ROWS[0]).is_some());
}

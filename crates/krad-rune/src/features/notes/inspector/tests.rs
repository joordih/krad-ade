use super::{Inspector, Model, BACKLINKS, GRAPH, OUTLINE, TABS};
use crate::{
    test_support::{enter, focused, key, semantics},
    State, WINDOW,
};
use krad_domain::{EnvironmentData, EnvironmentName, Note};
use rune::{Env, Key, Runtime};

const MAX_TABS: usize = 50;

fn scene(inspector: Inspector) -> Runtime<State> {
    let mut model = Model::from_notes(vec![
        (
            "a.md".into(),
            Note::parse("# Center\n## One\n## Two\n[[b]] [[c]]"),
        ),
        ("b.md".into(), Note::parse("# Bee\n[[a]]")),
        ("c.md".into(), Note::parse("# Sea\n[[a]]")),
    ]);
    model.inspector = inspector;
    mount(model)
}

fn mount(model: Model) -> Runtime<State> {
    let mut env = EnvironmentData::empty(EnvironmentName::new("local".into()));
    env.add_group(std::env::temp_dir(), None);
    let mut state = State::default();
    state.home.set_notes(model, env);
    let mut rt = Runtime::new(
        state,
        crate::view,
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

fn mode(rt: &mut Runtime<State>) -> Option<Inspector> {
    rt.state.home.notes_mut().map(|model| model.inspector)
}

fn chosen(rt: &Runtime<State>) -> [bool; 3] {
    [BACKLINKS, OUTLINE, GRAPH].map(|name| semantics(rt, name)["se"] == true)
}

#[test]
fn inspector_tabs_are_a_tablist_that_marks_the_open_view() {
    let rt = scene(Inspector::Backlinks);
    let list = semantics(&rt, "inspector-tabs");
    assert_eq!((&list["o"], &list["t"]), (&"tablist".into(), &TABS.into()));
    assert_eq!(semantics(&rt, OUTLINE)["o"], "tab");
    assert_eq!(chosen(&rt), [true, false, false]);
}

#[test]
fn arrows_move_between_inspector_tabs_and_enter_opens_one() {
    let mut rt = scene(Inspector::Backlinks);
    assert_eq!(enter(&mut rt, BACKLINKS).as_deref(), Some(BACKLINKS));
    key(&mut rt, Key::Right);
    assert_eq!(focused(&rt).as_deref(), Some(OUTLINE));
    assert_eq!(mode(&mut rt), Some(Inspector::Backlinks));
    key(&mut rt, Key::Enter);
    assert_eq!(mode(&mut rt), Some(Inspector::Outline));
    assert_eq!(chosen(&rt), [false, true, false]);
    assert_eq!(focused(&rt).as_deref(), Some(OUTLINE));
    key(&mut rt, Key::Right);
    key(&mut rt, Key::Text(" ".into()));
    assert_eq!(mode(&mut rt), Some(Inspector::Graph));
    assert_eq!(chosen(&rt), [false, false, true]);
}

#[test]
fn tab_returns_to_the_selected_inspector_tab() {
    let mut rt = scene(Inspector::Graph);
    let names = [BACKLINKS, OUTLINE, GRAPH];
    let landed = (0..MAX_TABS).find_map(|_| {
        let current = focused(&rt).filter(|current| names.contains(&current.as_str()));
        key(&mut rt, Key::Tab);
        current
    });
    assert_eq!(landed.as_deref(), Some(GRAPH));
}

fn walk(inspector: Inspector, prefix: &str, step: Key) -> Vec<String> {
    let mut rt = scene(inspector);
    let mut seen = Vec::new();
    let Some(start) = enter(&mut rt, prefix) else {
        return seen;
    };
    seen.push(start);
    key(&mut rt, step);
    seen.extend(focused(&rt));
    seen
}

#[test]
fn arrows_walk_backlinks_outline_and_graph_notes() {
    for (inspector, prefix, step) in [
        (Inspector::Backlinks, "backlink-", Key::Down),
        (Inspector::Outline, "outline-", Key::Down),
        (Inspector::Graph, "graph-note-", Key::Right),
    ] {
        let seen = walk(inspector, prefix, step);
        assert_eq!(seen.len(), 2, "{inspector:?}: {seen:?}");
        assert!(seen.iter().all(|key| key.starts_with(prefix)), "{seen:?}");
        assert_ne!(seen[0], seen[1], "{inspector:?}");
    }
}

#[test]
fn only_visible_inspector_content_is_prepared_and_saves_invalidate_connections() {
    let mut rt = scene(Inspector::Outline);
    let toggle = "Toggle note inspector";
    let Some(notes) = rt.state.home.notes() else {
        unreachable!()
    };
    assert!(notes.backlinks.get().is_none());
    assert!(notes.connections.get().is_none());
    let width = notes.minimum_width();
    crate::test_support::press(&mut rt, GRAPH);
    assert!(rt.find("graph-note-1").is_some());
    crate::test_support::press(&mut rt, toggle);
    assert_eq!(semantics(&rt, toggle)["x"], false);
    assert!(rt.find("notes-inspector").is_none());
    rt.update(|s, _| {
        if let Some(model) = s.home.notes_mut() {
            assert!(model.minimum_width() < width);
            model.select(1);
            assert!(model.connections.get().is_some());
            assert!(model.graph.get().is_none());
            model.reload_saved(
                &std::path::Path::new(krad_domain::VAULT_DIR).join("a.md"),
                "# Center",
            );
        }
    });
    rt.frame(0.);
    let Some(notes) = rt.state.home.notes() else {
        unreachable!()
    };
    assert!(notes.connections.get().is_none());
    assert!(notes.graph.get().is_none());
    assert!(notes.backlinks.get().is_none());
    rt.set_key_platform(rune::KeyPlatform::Mac);
    rt.update(|s, tx| {
        let shortcut = rune::KeyEvent {
            key: Key::Command('b'),
            mods: rune::Mods {
                cmd: true,
                alt: true,
                ..Default::default()
            },
        };
        assert!(crate::on_key(s, &shortcut, tx));
    });
    rt.frame(0.);
    assert_eq!(semantics(&rt, toggle)["x"], true);
    assert_eq!(mode(&mut rt), Some(Inspector::Graph));
    assert!(rt.find("graph-note-0").is_some());
    assert!(rt.find("graph-note-2").is_some());
    rt.update(|s, _| {
        if let Some(notes) = s.home.notes_mut() {
            notes.reload_saved(
                &std::path::Path::new(krad_domain::VAULT_DIR).join("c.md"),
                "# Sea",
            );
        }
    });
    rt.frame(0.);
    assert!(rt.find("graph-note-2").is_none());
}

#[test]
fn large_vault_only_mounts_visible_notes_and_reveals_a_distant_selection() {
    const COUNT: usize = 7_077;
    let mut model = Model::from_notes(
        (0..COUNT)
            .map(|i| (format!("folder/{i:04}.md"), Note::parse("# Note")))
            .collect(),
    );
    model.inspector = Inspector::Outline;
    let mut rt = mount(model);
    assert!(rt.find("folder/0000.md").is_some());
    assert!(rt.find("folder/7076.md").is_none());
    crate::test_support::press(&mut rt, "folder");
    assert!(rt.find("folder/0000.md").is_none());
    rt.update(|s, tx| {
        if let Some(notes) = s.home.notes_mut() {
            notes.select(COUNT - 1);
            notes.reveal(tx);
        }
    });
    for _ in 0..4 {
        rt.frame(0.1);
    }
    assert!(rt.find("folder/7076.md").is_some());
    assert!(rt.find("folder/0000.md").is_none());
}

#[test]
fn opening_a_linked_vault_and_switching_to_graph() {
    const COUNT: usize = 2_000;
    let model = Model::from_notes(
        (0..COUNT)
            .map(|i| {
                let next = (i + 1) % COUNT;
                (
                    format!("notes/{i:04}.md"),
                    Note::parse(&format!("# Note {i}\n[[{next:04}]]")),
                )
            })
            .collect(),
    );
    let mut rt = mount(model);
    assert!(rt.find("backlink-1999-1-0").is_some());
    crate::test_support::press(&mut rt, GRAPH);
    assert!(rt.find("graph-note-1").is_some());
    assert!(rt.find("graph-note-1998").is_some());
}

#[test]
fn a_link_target_with_thousands_of_neighbours_mounts_only_visible_rows() {
    let mut notes = vec![("a.md".into(), Note::parse("# Main"))];
    notes.extend((1..=2000).map(|i| (format!("b{i:04}.md"), Note::parse("# Another note\n[[a]]"))));
    let mut rt = mount(Model::from_notes(notes));
    assert!(rt.find("backlink-1-1-0").is_some());
    assert!(rt.find("backlink-2000-1-1999").is_none());
    let (x, y) = rt.find("backlink-1-1-0").unwrap_or_default();
    for _ in 0..10 {
        rt.wheel(x, y, -400.);
        rt.frame(0.1);
    }
    assert!(rt.find("backlink-1-1-0").is_none());
    crate::test_support::press(&mut rt, GRAPH);
    assert!(rt.find("graph-note-8").is_some());
    assert!(rt.find("graph-note-2000").is_none());
    crate::test_support::press(&mut rt, "graph-note-8");
    assert_eq!(
        rt.state
            .home
            .notes()
            .and_then(|model| model.selected)
            .map(|loc| loc.note),
        Some(8)
    );
}

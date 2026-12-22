use super::*;
use crate::{test_support::press, WINDOW};
use inspector::graph::{Hop, Node};
use krad_domain::{new_uuid, EnvironmentData, EnvironmentName};
use rune::{Env, Key, KeyEvent, Runtime};
use std::time::{Duration, Instant};

#[test]
fn selection_uses_vault_links_and_reveals_nested_notes() {
    let mut model = Model {
        vault: VaultIndex::new([
            ("a.md".into(), Note::parse("# Start\n[[folder/b]]")),
            (
                "folder/b.md".into(),
                Note::parse("# Destination\n## Details"),
            ),
        ])
        .into(),
        collapsed: HashSet::from(["folder".into()]),
        ..Model::default()
    };
    model.select(1);
    assert!(model.collapsed.is_empty());
    assert_eq!(model.backlinks()[0].from, "a.md");
    assert_eq!(model.graph().direct_notes(), [0]);
    assert_eq!(model.headings[1].text, "Details");
    model.select(0);
    assert_eq!(model.graph().direct_notes(), [1]);
    assert_eq!(model.backlinks(), [] as [Backlink; 0]);
}

#[test]
fn provenance_and_neighbor_edges_capture_metadata_and_triangles() {
    let model = Model::from_notes(vec![
        (
            "a.md".into(),
            Note::parse(
                "---\ngenerated_by: Claude Code\nmodel: claude-opus-4-6\nsources: [src/a.rs, src/b.rs]\ngenerated_at: 100\n---\n# Alpha\n[[b]] [[c]]",
            ),
        ),
        ("b.md".into(), Note::parse("# Beta\n[[c]]")),
        ("c.md".into(), Note::parse("# Gamma\n[[a]]")),
    ]);
    assert_eq!(
        model.provenance.generated_by.as_deref(),
        Some("Claude Code")
    );
    assert_eq!(
        model
            .provenance
            .model
            .as_ref()
            .map(krad_domain::ModelId::as_str),
        Some("claude-opus-4-6")
    );
    assert_eq!(model.provenance.sources, ["src/a.rs", "src/b.rs"]);
    let segments = provenance_segments(&model.provenance, UNIX_EPOCH + Duration::from_secs(7300));
    assert_eq!(
        segments,
        [
            "Written by Claude Code · claude-opus-4-6",
            "from 2 sources",
            "generated 2h ago",
        ]
    );
    assert_eq!(model.graph().direct_notes(), [1, 2]);
    assert_eq!(model.graph().edges, [(0, 1), (0, 2), (1, 2)]);
}

#[test]
fn graph_places_the_most_connected_neighbours_first() {
    let mut model = Model::from_notes(vec![
        (
            "center.md".into(),
            Note::parse("# Center\n[[leaf]] [[hub]]"),
        ),
        ("hub.md".into(), Note::parse("# Hub\n[[x]] [[y]]")),
        ("leaf.md".into(), Note::parse("# Leaf")),
        ("x.md".into(), Note::parse("# X")),
        ("y.md".into(), Note::parse("# Y\n[[center]]")),
    ]);
    assert_eq!(model.graph().direct_notes(), [1, 4, 2]);
    assert_eq!(
        model.graph().nodes,
        [direct(1), direct(4), direct(2), through(3, 1)]
    );
    assert_eq!(
        model.graph().edges,
        [(0, 1), (0, 2), (0, 3), (1, 2), (1, 4)]
    );
    model.select(2);
    assert_eq!(model.graph().direct_notes(), [0]);
}

fn direct(note: usize) -> Node {
    Node {
        note,
        hop: Hop::Direct,
    }
}

fn through(note: usize, parent: usize) -> Node {
    Node {
        note,
        hop: Hop::Through(parent),
    }
}

#[test]
fn graph_reaches_two_hops_through_the_highest_ranked_neighbour() {
    let model = Model::from_notes(vec![
        (
            "a-center.md".into(),
            Note::parse("# Center\n[[b-hub]] [[c-side]]"),
        ),
        (
            "b-hub.md".into(),
            Note::parse("# Hub\n[[d-far]] [[e-shared]] [[f-loop]]"),
        ),
        ("c-side.md".into(), Note::parse("# Side\n[[e-shared]]")),
        ("d-far.md".into(), Note::parse("# Far")),
        ("e-shared.md".into(), Note::parse("# Shared\n[[d-far]]")),
        ("f-loop.md".into(), Note::parse("# Loop\n[[c-side]]")),
        ("g-back.md".into(), Note::parse("# Back\n[[c-side]]")),
        ("h-alone.md".into(), Note::parse("# Alone")),
    ]);
    assert_eq!(model.graph().direct_notes(), [1, 2]);
    assert_eq!(
        model.graph().nodes,
        [
            direct(1),
            direct(2),
            through(4, 1),
            through(3, 1),
            through(5, 1),
            through(6, 2),
        ]
    );
    assert_eq!(
        model.graph().edges,
        [
            (0, 1),
            (0, 2),
            (1, 3),
            (1, 4),
            (1, 5),
            (2, 3),
            (2, 5),
            (2, 6),
            (3, 4)
        ]
    );
    assert_eq!(model.graph().overflow, []);
}

#[test]
fn graph_keeps_outer_slots_for_two_hops_and_lists_the_overflow() {
    let mut notes = vec![(
        "center.md".to_owned(),
        Note::parse("# Center\n[[d1]] [[d2]] [[d3]] [[d4]] [[d5]] [[d6]]"),
    )];
    notes.push((
        "d1.md".to_owned(),
        Note::parse("# D1\n[[x1]] [[x2]] [[x3]]"),
    ));
    for name in ["d2", "d3", "d4", "d5", "d6", "x1", "x2", "x3"] {
        notes.push((format!("{name}.md"), Note::parse(&format!("# {name}"))));
    }
    let model = Model::from_notes(notes);
    assert_eq!(model.graph().direct_notes(), [1, 2, 3, 4, 5, 6]);
    assert_eq!(
        model.graph().nodes,
        [
            direct(1),
            direct(2),
            direct(3),
            direct(4),
            direct(5),
            through(7, 1),
            through(8, 1),
        ]
    );
    assert_eq!(
        model.graph().edges,
        [(0, 1), (0, 2), (0, 3), (0, 4), (0, 5), (1, 6), (1, 7)]
    );
    assert_eq!(model.graph().overflow, [direct(6), through(9, 1)]);
}

struct Project(std::path::PathBuf);

impl Drop for Project {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn wait_for(rt: &mut Runtime<State>, key: &str) {
    let deadline = Instant::now() + Duration::from_secs(5);
    while rt.find(key).is_none() {
        assert!(Instant::now() < deadline, "Missing {key}");
        rt.update(|s, tx| {
            s.home.poll(tx);
        });
        rt.frame(0.01);
        std::thread::sleep(Duration::from_millis(5));
    }
}

#[test]
fn inspector_and_mode_switches_keep_identity_and_drafts() -> Result<(), Box<dyn std::error::Error>>
{
    use std::fmt::Write;
    let project = Project(std::env::temp_dir().join(format!("krad-note-tabs-{}", new_uuid())));
    let dir = project.0.join(VAULT_DIR);
    fs::create_dir_all(&dir)?;
    let mut body = String::from("# Guide\n");
    for i in 1..20 {
        writeln!(&mut body, "## Heading {i}")?;
    }
    let file = dir.join("guide.md");
    fs::write(&file, &body)?;
    fs::write(dir.join("other.md"), "# More\n[[Guide]]")?;
    let model = load(&project.0)?;
    assert_eq!(model.backlinks().len(), 1);
    assert_eq!(model.headings.len(), 20);
    let mut env = EnvironmentData::empty(EnvironmentName::new("local".into()));
    env.add_group(project.0.clone(), None);
    let mut state = State::default();
    state.home.bridge = crate::runtime::bridge::Bridge::for_project(env.clone())?;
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
    rt.enable_key_warnings();
    rt.update(|s, tx| {
        s.home.poll(tx);
    });
    rt.frame(0.);
    assert!(rt.find("note-highlight").is_some());
    for (name, mode) in [
        ("Outline", Inspector::Outline),
        ("Graph", Inspector::Graph),
        ("Backlinks", Inspector::Backlinks),
    ] {
        press(&mut rt, name);
        assert_eq!(rt.state.home.notes_mut().map(|m| m.inspector), Some(mode));
        assert_eq!(rt.key_warnings(), Some([].as_slice()));
        assert!(rt.find("note-inspector").is_some());
    }
    wait_for(&mut rt, "Edit");
    press(&mut rt, "Edit");
    let source = format!("source-{VAULT_DIR}/guide.md");
    wait_for(&mut rt, &source);
    press(&mut rt, &source);
    rt.key(KeyEvent {
        key: Key::Text("typed".into()),
        mods: rune::Mods::default(),
    });
    rt.frame(0.01);
    press(&mut rt, "Toggle note inspector");
    assert!(rt.find("notes-inspector").is_none());
    assert!(rt.find(&source).is_some());
    press(&mut rt, "Toggle note inspector");
    assert!(rt.find("notes-inspector").is_some());
    press(&mut rt, "Read");
    assert!(rt.find(&source).is_none());
    assert_eq!(fs::read_to_string(&file)?, body);
    press(&mut rt, "Edit");
    assert!(rt.find(&source).is_some());
    rt.update(|s, tx| {
        assert!(s.home.key(
            &KeyEvent {
                key: Key::Command('s'),
                mods: rune::Mods {
                    cmd: true,
                    ..Default::default()
                }
            },
            tx
        ));
    });
    wait_for(&mut rt, "Edit");
    assert_eq!(rt.state.home.notes_mut().map(|m| m.editing), Some(false));
    assert!(fs::read_to_string(&file)?.contains("typed"));
    Ok(())
}

#[test]
fn discarding_a_draft_returns_to_read_mode_and_syncs_on_navigation(
) -> Result<(), Box<dyn std::error::Error>> {
    let project = Project(std::env::temp_dir().join(format!("krad-note-discard-{}", new_uuid())));
    let dir = project.0.join(VAULT_DIR);
    fs::create_dir_all(&dir)?;
    fs::write(dir.join("alpha.md"), "# Alpha\n")?;
    fs::write(dir.join("beta.md"), "# Beta\n")?;
    let model = load(&project.0)?;
    let mut env = EnvironmentData::empty(EnvironmentName::new("local".into()));
    env.add_group(project.0.clone(), None);
    let mut state = State::default();
    state.home.bridge = crate::runtime::bridge::Bridge::for_project(env.clone())?;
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
    wait_for(&mut rt, "Edit");
    press(&mut rt, "Edit");
    let source = format!("source-{VAULT_DIR}/alpha.md");
    wait_for(&mut rt, &source);
    press(&mut rt, "Discard");
    assert!(rt.find(&source).is_none());
    assert!(rt.find("Edit").is_some());
    press(&mut rt, "beta.md");
    assert_eq!(rt.state.home.notes_mut().map(|m| m.editing), Some(false));
    assert!(rt.find("Edit").is_some());
    Ok(())
}

#[test]
fn graph_nodes_two_hops_away_and_overflow_rows_open_their_notes(
) -> Result<(), Box<dyn std::error::Error>> {
    let project = Project(std::env::temp_dir().join(format!("krad-note-graph-{}", new_uuid())));
    let dir = project.0.join(VAULT_DIR);
    fs::create_dir_all(&dir)?;
    fs::write(
        dir.join("center.md"),
        "# Center\n[[d1]] [[d2]] [[d3]] [[d4]] [[d5]] [[d6]]",
    )?;
    fs::write(dir.join("d1.md"), "# D1\n[[x1]] [[x2]] [[x3]]")?;
    for name in ["d2", "d3", "d4", "d5", "d6", "x1", "x2", "x3"] {
        fs::write(dir.join(format!("{name}.md")), format!("# {name}"))?;
    }
    let mut model = load(&project.0)?;
    let position = |model: &Model, path: &str| {
        model
            .vault
            .notes()
            .iter()
            .position(|note| note.path == path)
            .unwrap_or_default()
    };
    let center = position(&model, "center.md");
    let near = position(&model, "x1.md");
    let hidden = model.graph().overflow.last().map(|node| node.note);
    model.select(center);
    model.inspector = Inspector::Graph;
    let mut env = EnvironmentData::empty(EnvironmentName::new("local".into()));
    env.add_group(project.0.clone(), None);
    let mut state = State::default();
    state.home.bridge = crate::runtime::bridge::Bridge::for_project(env.clone())?;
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
    let selected = |rt: &mut Runtime<State>| {
        rt.state
            .home
            .notes_mut()
            .and_then(|model| model.selected)
            .map(|location| location.note)
    };
    let opened = rt
        .state
        .home
        .notes_mut()
        .map(|model| model.graph().nodes.iter().any(|node| node.note == near));
    assert_eq!(opened, Some(true));
    press(&mut rt, &format!("graph-note-{near}"));
    assert_eq!(selected(&mut rt), Some(near));
    press(&mut rt, "center.md");
    assert_eq!(selected(&mut rt), Some(center));
    let hidden = hidden.ok_or("Missing overflow")?;
    press(&mut rt, &format!("graph-note-{hidden}"));
    assert_eq!(selected(&mut rt), Some(hidden));
    Ok(())
}

#[test]
fn navigation_shortcuts_retrace_the_active_vault() {
    let mut model = Model::from_notes(vec![
        ("a.md".into(), Note::parse("# Alpha")),
        ("b.md".into(), Note::parse("# Beta")),
    ]);
    model.select(0);
    model.select(1);
    let mut state = State::default();
    state.home.set_notes(
        model,
        EnvironmentData::empty(EnvironmentName::new("local".into())),
    );
    let mut rt = Runtime::new(
        state,
        crate::view,
        WINDOW,
        Env {
            system_dark: true,
            scale: 1.,
        },
    );
    rt.set_key_platform(rune::KeyPlatform::Mac);
    rt.update(|s, tx| {
        for (c, shift, expected) in [('-', false, 0), ('_', true, 1)] {
            let event = KeyEvent {
                key: Key::Command(c),
                mods: rune::Mods {
                    ctrl: true,
                    shift,
                    ..rune::Mods::NONE
                },
            };
            assert!(crate::on_key(s, &event, tx));
            assert_eq!(
                s.home.notes().and_then(|n| n.selected).map(|p| p.note),
                Some(expected)
            );
        }
    });
}
mod sources;

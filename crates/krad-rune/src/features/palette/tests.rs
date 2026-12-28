use super::*;
fn entries(env: Option<&Environment>, query: &str) -> Vec<Entry> {
    let mut model = Model::default();
    model.query.replace_text(query);
    model.items(env)
}

use crate::runtime::profile::Pane;
use files::tests::{wait_for, Project};
use rune::Mods;

fn sample_env() -> Environment {
    Environment {
        name: "krad-ade".to_owned(),
        groups: vec![
            Group {
                name: "krad-ade".to_owned(),
                sessions: vec![
                    Session {
                        title: "Split runtime from UI".to_owned(),
                        detail: "backpressure".to_owned(),
                        panes: vec![Pane {
                            text_scale: krad_domain::TextScale::default(),
                            id: krad_domain::TerminalId(1),
                            cloud: false,
                            title: "bus worker".to_owned(),
                            kind: krad_domain::NodeKind::Chat,
                            lines: std::sync::Arc::default(),
                            file: None,
                            transcript: None,
                            extension: None,
                        }],
                        ..Session::default()
                    },
                    Session {
                        title: "Fix SSH reconnect".to_owned(),
                        ..Session::default()
                    },
                ],
                ..Group::default()
            },
            Group {
                name: "atria".to_owned(),
                sessions: vec![Session {
                    title: "Table renderer".to_owned(),
                    ..Session::default()
                }],
                ..Group::default()
            },
        ],
        ..Environment::default()
    }
}

#[test]
fn entries_group_real_sessions_before_views_and_filter_by_query() {
    let env = sample_env();
    let all = entries(Some(&env), "");
    assert_eq!(all.len(), 12);
    assert!(!all
        .iter()
        .any(|entry| matches!(entry.title.as_str(), "Kraddies" | "Automations")));
    assert_eq!(
        entries(Some(&env), "check for updates")[0].action,
        Action::Run(Outcome::CheckUpdates)
    );
    assert_eq!(all[0].group, "Sessions");
    assert_eq!(all[0].badge.as_deref(), Some("K"));
    assert_eq!(
        all[0].action,
        Action::Run(Outcome::OpenSession {
            group: 0,
            session: 0
        })
    );
    assert_eq!(all[2].badge.as_deref(), Some("A"));
    assert_eq!(
        all[2].action,
        Action::Run(Outcome::OpenSession {
            group: 1,
            session: 0
        })
    );
    assert_eq!(all[3].group, "Views");
    assert_eq!(all[3].action, Action::Run(Outcome::NewChat));
    assert_eq!(all[3].shortcut, "⌘N");

    let by_pane = entries(Some(&env), "BUS WORKER");
    assert_eq!(by_pane.len(), 1);
    assert_eq!(by_pane[0].title, "Split runtime from UI");

    let by_view = entries(Some(&env), "settings");
    assert_eq!(by_view.len(), 1);
    assert_eq!(
        by_view[0].action,
        Action::Run(Outcome::Navigate(Page::Settings))
    );
}

#[test]
fn keyboard_navigation_wraps_selects_and_closes() {
    let env = sample_env();
    let mut model = Model {
        open: true,
        ..Model::default()
    };
    let key = |k| KeyEvent {
        key: k,
        mods: Mods::default(),
    };
    assert_eq!(model.key(&key(Key::Down), Some(&env)), KeyAction::Handled);
    assert_eq!(model.selected, 1);
    assert_eq!(model.key(&key(Key::Up), Some(&env)), KeyAction::Handled);
    assert_eq!(model.selected, 0);
    assert_eq!(model.key(&key(Key::Up), Some(&env)), KeyAction::Handled);
    assert_eq!(model.selected, entries(Some(&env), "").len() - 1);
    assert_eq!(
        model.key(&key(Key::Enter), Some(&env)),
        KeyAction::Select(Outcome::Refresh)
    );
    assert!(!model.open);
    assert_eq!(model.key(&key(Key::Down), Some(&env)), KeyAction::Ignored);

    model.open = true;
    assert_eq!(model.key(&key(Key::Escape), Some(&env)), KeyAction::Handled);
    assert!(!model.open);
}

fn local_env(root: &Path) -> Environment {
    Environment {
        name: "krad-ade".to_owned(),
        local: true,
        groups: vec![Group {
            name: "krad-ade".to_owned(),
            root: root.to_path_buf(),
            ..Group::default()
        }],
        ..Environment::default()
    }
}

#[test]
fn scope_uses_the_active_project_and_ignores_disconnected_hosts() {
    let first = std::env::temp_dir().join("palette-first");
    let second = std::env::temp_dir().join("palette-second");
    let mut env = local_env(&first);
    env.groups.push(Group {
        root: second.clone(),
        ..Group::default()
    });
    env.groups.push(Group {
        root: PathBuf::from("relative"),
        ..Group::default()
    });
    let mut state = State::default();
    let mut search = |env: Environment| {
        state
            .home
            .set_test_profile(crate::runtime::profile::Profile {
                environments: vec![env],
                ..Default::default()
            });
        state.home.project_files().map(|(p, _)| p.root)
    };
    assert_eq!(search(env.clone()), Some(first));
    env.groups.remove(0);
    assert_eq!(search(env.clone()), Some(second));
    env.local = false;
    assert_eq!(search(env.clone()), None);
    env.local = true;
    env.groups.remove(0);
    assert_eq!(search(env), None);
}

#[test]
fn enter_on_a_file_hit_hands_the_file_over_instead_of_an_outcome() -> std::io::Result<()> {
    let project = Project::new("keys", &["src/main.rs", "README.md"])?;
    let mut model = Model {
        open: true,
        ..Model::default()
    };
    model.files.track(Some(project.scope()));
    model.query = TextEdit::new("main.rs");
    model.reset_selection();
    wait_for(&mut model.files);
    let items = model.items(None);
    assert_eq!(items.len(), 1);
    assert_eq!(items[0].group, files::GROUP);
    assert_eq!(items[0].title, "main.rs");
    let enter = KeyEvent {
        key: Key::Enter,
        mods: rune::Mods::default(),
    };
    assert_eq!(model.key(&enter, None), KeyAction::Handled);
    assert!(!model.open);
    assert_eq!(
        model.take_opening(),
        Some(FileTarget {
            project: project.scope().0,
            relative: PathBuf::from("src").join("main.rs"),
        })
    );
    assert_eq!(model.take_opening(), None);
    Ok(())
}

fn file_handlers() -> Handlers {
    Handlers {
        select: |s, _, _| s.palette.close(),
        close: |s, tx| s.palette.cancel(tx),
        hover: |s, index, over| s.palette.set_hover(index, over),
        edit: |s| &mut s.palette.query,
        change: |s| s.palette.reset_selection(),
        key: |s, event, _| s.palette.key(event, None) != KeyAction::Ignored,
    }
}

fn render_files(s: &State, cx: &mut rune::Cx<State>) -> El {
    let (w, h) = cx.window_size();
    view(&s.palette, s.home.environment(), w, h, file_handlers())
}

fn files_runtime() -> rune::Runtime<State> {
    let mut rt = rune::Runtime::new(
        State::default(),
        render_files,
        (1440., 900.),
        rune::Env {
            system_dark: true,
            scale: 1.,
        },
    );
    rt.set_strict_keys(true);
    rt.update(|s, tx| {
        let root =
            std::env::temp_dir().join(format!("krad-rune-palette-render-{}", std::process::id()));
        s.home.set_test_profile(crate::runtime::profile::Profile {
            environments: vec![local_env(&root)],
            ..Default::default()
        });
        s.palette.open(tx);
    });
    rt.frame(0.);
    assert!(!rt.state.palette.files.indexing());
    rt
}

fn type_query(rt: &mut rune::Runtime<State>, text: &str) {
    rt.key(KeyEvent {
        key: Key::Text(text.into()),
        mods: rune::Mods::default(),
    });
    rt.frame(1. / 60.);
    let start = std::time::Instant::now();
    while rt.state.palette.files.indexing() {
        assert!(start.elapsed() < std::time::Duration::from_secs(5));
        rt.update(|s, tx| {
            s.palette.poll_files(&s.home, tx);
        });
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    rt.frame(2. / 60.);
}

#[test]
fn typing_enter_and_pressing_a_row_open_real_project_files_in_the_editor() -> std::io::Result<()> {
    let project = Project::new("render", &["src/main.rs", "src/lib.rs", "Cargo.toml"])?;
    let mut rt = files_runtime();
    type_query(&mut rt, "lib.rs");
    assert_eq!(rt.state.palette.query.text, "lib.rs");
    assert!(rt.find("palette-group-Files").is_some());
    rt.key(KeyEvent {
        key: Key::Enter,
        mods: rune::Mods::default(),
    });
    rt.frame(2. / 60.);
    assert!(!rt.state.palette.open);
    assert_eq!(rt.state.home.editor.project_root(), project.0.as_path());
    assert_eq!(
        rt.state.home.editor.selected_path(),
        Some(PathBuf::from("src").join("lib.rs").as_path())
    );

    rt.update(|s, tx| s.palette.open(tx));
    rt.frame(3. / 60.);
    assert!(!rt.state.palette.files.indexing());
    type_query(&mut rt, "cargo");
    let index = rt
        .state
        .palette
        .items(None)
        .iter()
        .position(|entry| entry.group == files::GROUP);
    assert!(index.is_some(), "the file hit is listed");
    crate::test_support::press(
        &mut rt,
        &format!("palette-item-{}", index.unwrap_or_default()),
    );
    assert!(!rt.state.palette.open);
    assert_eq!(
        rt.state.home.editor.selected_path(),
        Some(Path::new("Cargo.toml"))
    );
    Ok(())
}

fn render_palette(_: &State, cx: &mut rune::Cx<State>) -> El {
    let env = sample_env();
    let handlers = Handlers {
        select: |s, _, _| {
            s.home.start_chat.intent = Some(crate::features::chat::start::Intent::Variants);
        },
        close: |s, _| {
            s.home.start_chat.intent = Some(crate::features::chat::start::Intent::Palette);
        },
        hover: |s, index, over| s.palette.set_hover(index, over),
        edit: |s| &mut s.home.start_chat.draft,
        change: |_| {},
        key: |_, _, _| false,
    };
    let model = Model {
        open: true,
        ..Model::default()
    };
    let (w, h) = cx.window_size();
    view(&model, Some(&env), w, h, handlers)
}

#[test]
fn palette_view_renders_and_invokes_handlers() {
    let mut rt = rune::Runtime::new(
        State::default(),
        render_palette,
        (1440., 900.),
        rune::Env {
            system_dark: true,
            scale: 1.,
        },
    );
    rt.set_strict_keys(true);
    rt.frame(0.);
    assert!(rt.find("palette-item-0").is_some());
    assert!(rt.find("palette-selection").is_some());
    crate::test_support::press(&mut rt, "palette-item-0");
    assert_eq!(
        rt.state.home.start_chat.take_intent(),
        Some(crate::features::chat::start::Intent::Variants)
    );
    rt.pointer_down(20., 20.);
    rt.pointer_up(20., 20.);
    rt.frame(1. / 60.);
    assert_eq!(
        rt.state.home.start_chat.take_intent(),
        Some(crate::features::chat::start::Intent::Palette)
    );
    let mut model = Model::default();
    rt.update(|_, tx| model.open(tx));
    assert!(model.open);
    model.set_hover(2, true);
    assert_eq!(model.hover, Some(2));
    assert_eq!(model.selected, 0);
    model.reset_selection();
    assert_eq!(model.hover, None);
    assert_eq!(model.selected, 0);
}

#[test]
fn refining_and_replacing_a_session_query_agrees_with_a_fresh_search() {
    let mut env = sample_env();
    env.groups[0].sessions.extend((0..10).map(|i| Session {
        title: format!("Otra sesión {i}"),
        ..Session::default()
    }));
    let mut model = Model::default();
    for query in [
        "kra",
        "krad",
        "bus",
        "bus w",
        "bus worker",
        "worker",
        "atria",
        "at",
        "ss",
        "ssh",
        "ssh!",
        "ssh!!",
        "sesión 8",
        "SESIÓN",
        "",
    ] {
        model.query.replace_text(query);
        model.reset_selection();
        assert_eq!(
            model.items(Some(&env)),
            entries(Some(&env), query),
            "{query}"
        );
    }
    model.query.replace_text("worker");
    model.reset_selection();
    assert_eq!(
        model
            .items(Some(&env))
            .iter()
            .filter(|e| e.group == "Sessions")
            .count(),
        1
    );
    env.groups[0].sessions.remove(0);
    model.invalidate_sessions();
    assert!(model
        .items(Some(&env))
        .iter()
        .all(|e| e.group != "Sessions"));
}

#[test]
fn stale_file_hits_cannot_open_another_workspace_with_the_same_root() -> std::io::Result<()> {
    let project = Project::new("stale-hit", &["lib.rs"])?;
    let mut state = State::default();
    let mut env = local_env(&project.0);
    env.id = "before".into();
    state
        .home
        .set_test_profile(crate::runtime::profile::Profile {
            environments: vec![env.clone()],
            ..Default::default()
        });
    state.palette.open = true;
    state.palette.query.replace_text("lib.rs");
    assert!(state.palette.sync_files(&state.home));
    state.palette.reset_selection();
    wait_for(&mut state.palette.files);
    let Some(Action::Open(hit)) = state.palette.files.entries().next().map(|e| e.action) else {
        return Err(std::io::Error::other("Missing file result"));
    };
    env.id = "after".into();
    state
        .home
        .set_test_profile(crate::runtime::profile::Profile {
            environments: vec![env],
            ..Default::default()
        });
    assert!(state.palette.sync_files(&state.home));
    assert_eq!(state.palette.files.entries().count(), 0);
    open_file(&mut state, hit);
    assert!(state.home.editor.project_root().as_os_str().is_empty());
    assert!(state.home.editor.selected_path().is_none());
    Ok(())
}

#[test]
fn palette_opens_a_matching_note_at_the_virtual_paragraph() -> std::io::Result<()> {
    let project = Project::new("notes", &["docs/notes/first.md", "docs/notes/sub/other.md"])?;
    let path = project.0.join("docs/notes/sub/other.md");
    std::fs::write(
        &path,
        format!("# Other\n\n{}héllo Søknad\n", "Paragraph\n\n".repeat(500)),
    )?;
    let mut state = State::default();
    state
        .home
        .set_test_profile(crate::runtime::profile::Profile {
            environments: vec![local_env(&project.0)],
            ..Default::default()
        });
    state.home.navigate(Page::NewChat);
    let mut rt = rune::Runtime::new(state, crate::view, crate::WINDOW, rune::Env::new(true, 1.));
    rt.set_strict_keys(true);
    rt.set_system_reduced_motion(true);
    rt.update(crate::shell::commands::open_palette);
    rt.frame(0.);
    type_query(&mut rt, "s");
    rt.update(|s, tx| {
        assert!(!s.palette.wants_notes(tx));
    });
    type_query(&mut rt, "ØKNAD");
    let start = std::time::Instant::now();
    while rt.state.palette.notes.entries().is_empty() {
        rt.update(|s, tx| {
            crate::poll(s, 0., tx);
        });
        rt.frame(0.01);
        assert!(start.elapsed() < std::time::Duration::from_secs(8));
        std::thread::sleep(std::time::Duration::from_millis(6));
    }
    let entries = rt.state.palette.notes.entries();
    assert_eq!(entries.len(), 1);
    let hit = &entries[0];
    assert_eq!(&hit.title[hit.marks[0].clone()], "Søknad");
    assert!(rt.find("palette-group-In notes").is_some());
    rt.key(KeyEvent {
        key: Key::Enter,
        mods: Mods::NONE,
    });
    rt.frame(0.01);
    rt.settle_all();
    rt.frame(0.01);
    assert!(!rt.state.palette.open);
    assert!(rt.find("vault-tree").is_some());
    assert!(rt.find("note-block-500").is_some());
    assert!(rt.find("note-block-0").is_none());
    crate::test_support::press(&mut rt, "Previous note");
    assert!(rt.find("note-block-500").is_none());
    crate::test_support::press(&mut rt, "Next note");
    rt.settle_all();
    rt.frame(0.01);
    assert!(rt.find("note-block-500").is_some());
    Ok(())
}

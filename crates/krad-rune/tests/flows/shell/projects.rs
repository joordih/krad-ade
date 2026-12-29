use super::*;

#[test]
fn edit_and_save_a_vault_note_and_a_file_through_the_local_runtime(
) -> Result<(), Box<dyn std::error::Error>> {
    use krad_domain::{new_uuid, EnvironmentData, EnvironmentName, VAULT_DIR};
    use std::fs;
    struct Temp(std::path::PathBuf);
    impl Drop for Temp {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }
    let dir = Temp(std::env::temp_dir().join(format!("rune-note-{}", new_uuid())));
    let root = dir.0.clone();
    fs::create_dir_all(root.join(VAULT_DIR))?;
    let relative = std::path::Path::new(VAULT_DIR).join("test.md");
    let file = root.join(&relative);
    fs::write(&file, "# Test\n")?;
    let mut env = EnvironmentData::empty(EnvironmentName::new("workspace".into()));
    env.add_group(root.clone(), None);
    let mut state = State::default();
    state.home.bridge = crate::runtime::bridge::Bridge::for_project(env)?;
    state.home.profile = Load::Ready(Profile {
        environments: vec![Environment {
            id: "workspace".into(),
            name: "Tests".into(),
            local: true,
            groups: vec![Group {
                root,
                ..Group::default()
            }],
            ..Environment::default()
        }],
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
    press(&mut rt, "Change view");
    press(&mut rt, "view-Notes");
    wait_for(&mut rt, "Edit");
    press(&mut rt, "Edit");
    let source = format!("source-{}", relative.display());
    wait_for(&mut rt, &source);
    press(&mut rt, &source);
    rt.key(KeyEvent {
        key: Key::Text("edited".into()),
        mods: rune::Mods::default(),
    });
    rt.frame(0.01);
    assert_eq!(fs::read_to_string(&file)?, "# Test\n");
    press(&mut rt, "Save");
    wait_for(&mut rt, "Edit");
    assert!(fs::read_to_string(&file)?.contains("edited"));
    assert!(rt.find(&source).is_none());
    let plain = dir.0.join("file.txt");
    fs::write(&plain, "original")?;
    let command = |key| KeyEvent {
        key: Key::Command(key),
        mods: rune::Mods {
            cmd: true,
            ..Default::default()
        },
    };
    rt.update(|s, tx| {
        assert!(s.home.key(&command('e'), tx));
    });
    wait_for(&mut rt, "editor-node-1");
    press(&mut rt, "editor-node-1");
    assert_eq!(
        rt.state.home.editor.selected_path(),
        Some(std::path::Path::new("file.txt"))
    );
    wait_for(&mut rt, "source-file.txt");
    press(&mut rt, "source-file.txt");
    rt.key(KeyEvent {
        key: Key::Text("changed".into()),
        mods: rune::Mods::default(),
    });
    rt.frame(0.01);
    rt.update(|s, tx| {
        assert!(s.home.key(&command('s'), tx));
    });
    let start = std::time::Instant::now();
    while rt.find("Save").is_some() || !fs::read_to_string(&plain)?.contains("changed") {
        assert!(start.elapsed() < std::time::Duration::from_secs(3));
        rt.frame(0.01);
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    assert!(rt.find("source-file.txt").is_some());
    assert!(fs::read_to_string(&plain)?.contains("changed"));
    assert!(fs::read_to_string(&file)?.contains("edited"));
    Ok(())
}

#[test]
fn unavailable_project_keeps_the_unsent_new_chat_draft() -> Result<(), Box<dyn std::error::Error>> {
    use krad_domain::{new_uuid, EnvironmentData, EnvironmentName};
    let root = std::env::temp_dir().join(format!("missing-{}", new_uuid()));
    let mut env = EnvironmentData::empty(EnvironmentName::new("workspace".into()));
    env.add_group(root.clone(), None);
    let mut state = State::default();
    state.home.bridge = crate::runtime::bridge::Bridge::for_project(env)?;
    state.home.profile = Load::Ready(Profile {
        environments: vec![Environment {
            id: "workspace".into(),
            name: "Tests".into(),
            local: true,
            groups: vec![
                Group {
                    root,
                    name: "Missing".into(),
                    ..Group::default()
                },
                Group {
                    root: std::env::temp_dir(),
                    name: "Other".into(),
                    ..Group::default()
                },
            ],
            ..Environment::default()
        }],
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
    wait_for(&mut rt, "New chat");
    press(&mut rt, "New chat");
    press(&mut rt, "Review my diff");
    let draft = rt.state.home.start_chat.draft.text.clone();
    assert!(draft.starts_with("Review"));
    press(&mut rt, "Choose permission");
    assert!(rt.find("start-chat-picker").is_some());
    rt.key(KeyEvent {
        key: Key::Enter,
        mods: rune::Mods::default(),
    });
    rt.frame(0.);
    assert!(rt.find("start-chat-picker").is_none());
    assert!(!rt.state.home.creation.pending());
    assert!(rt.state.home.creation.problem().is_none());
    assert_eq!(rt.state.home.start_chat.draft.text, draft);
    press(&mut rt, "Send");
    assert!(rt.state.home.creation.pending());
    wait_for(&mut rt, "Cancel");
    assert!(rt.state.home.creation.problem().is_some());
    assert_eq!(rt.state.home.start_chat.draft.text, draft);
    assert_eq!(rt.state.home.page, Page::NewChat);
    press(&mut rt, "Cancel");
    press(&mut rt, "project-1");
    press(&mut rt, "New chat");
    assert_eq!(rt.state.home.start_chat.draft.text, "");
    press(&mut rt, "Cancel");
    press(&mut rt, "project-0");
    press(&mut rt, "New chat");
    assert_eq!(rt.state.home.start_chat.draft.text, draft);
    Ok(())
}

#[test]
fn notes_graph_navigates_real_links_and_keeps_overflow_reachable(
) -> Result<(), Box<dyn std::error::Error>> {
    use krad_domain::{new_uuid, VAULT_DIR};
    use std::fmt::Write;
    use std::fs;
    let root = std::env::temp_dir().join(format!("rune-graph-{}", new_uuid()));
    let dir = root.join(VAULT_DIR);
    fs::create_dir_all(&dir)?;
    let mut links = String::new();
    for i in 1..=9 {
        let name = format!("file{i}");
        writeln!(&mut links, "[[{name}]]")?;
        fs::write(dir.join(format!("{name}.md")), name)?;
    }
    fs::write(dir.join("a.md"), links)?;
    let notes = live_notes::load(&root)?;
    fs::remove_dir_all(&root)?;
    let mut state = State::default();
    state.home.page = Page::Notes;
    state.home.profile = Load::Ready(Profile {
        environments: vec![Environment {
            local: true,
            groups: vec![Group {
                root,
                ..Group::default()
            }],
            ..Environment::default()
        }],
        ..Profile::default()
    });
    state.home.notes = Load::Ready(notes);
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
    press(&mut rt, "Graph");
    assert!(rt.find("graph-note-1").is_some());
    press(&mut rt, "graph-note-9");
    assert_eq!(
        rt.state.home.notes_mut().and_then(|m| m.selected_path()),
        Some(std::path::Path::new(VAULT_DIR).join("file9.md"))
    );
    assert!(rt.find("graph-note-0").is_some());
    Ok(())
}

#[test]
fn leaving_notes_cancels_the_reader_but_preserves_a_loaded_vault() {
    let mut rt = sessions_scene(WINDOW.0);
    rt.update(|s, tx| {
        let home = &mut s.home;
        let (sender, receiver) = std::sync::mpsc::channel();
        home.notes = Load::Pending(receiver);
        home.page = Page::Notes;
        let owner = std::sync::Arc::downgrade(&home.notes_owner);
        home.navigate(Page::Session);
        home.poll(tx);
        assert!(matches!(home.notes, Load::Idle));
        assert!(owner.upgrade().is_none());
        assert!(
            live_notes::load_visible(std::path::Path::new("unused"), &owner)
                .is_err_and(|e| e == "Notes closed")
        );
        assert!(sender.send(Ok(live_notes::Model::default())).is_err());
        home.notes = Load::Ready(live_notes::Model::default());
        home.poll(tx);
        assert!(home.notes().is_some());
        let next = std::sync::Arc::downgrade(&home.notes_owner);
        home.select_group(0);
        assert!(next.upgrade().is_none());
        assert!(home.notes().is_none());
    });
}

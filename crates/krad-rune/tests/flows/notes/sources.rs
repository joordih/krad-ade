use super::*;

fn scene() -> Result<(Runtime<State>, Project), Box<dyn std::error::Error>> {
    let project = Project(std::env::temp_dir().join(format!("krad-note-sources-{}", new_uuid())));
    let dir = project.0.join(VAULT_DIR);
    fs::create_dir_all(&dir)?;
    fs::write(project.0.join("example.rs"), "let a = 1;\n".repeat(300))?;
    fs::write(
        dir.join("guide.md"),
        format!(
            "---\nsources: [example.rs:230, {VAULT_DIR}/other.md, ../outside.rs]\n---\n# Guide\n"
        ),
    )?;
    fs::write(dir.join("other.md"), "# More")?;
    let mut env = EnvironmentData::empty(EnvironmentName::new("local".into()));
    env.add_group(project.0.clone(), None);
    let mut state = State::default();
    let mut notes = load(&project.0)?;
    notes.inspector = Inspector::Outline;
    state.home.set_notes(notes, env);
    state
        .home
        .drafts
        .scope(Some(("local".into(), project.0.clone())), true);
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
    rt.set_strict_keys(true);
    rt.set_system_reduced_motion(true);
    rt.frame(0.);
    Ok((rt, project))
}

fn back(rt: &mut Runtime<State>) {
    rt.update(|s, tx| {
        assert!(crate::on_key(
            s,
            &KeyEvent {
                key: Key::Command('-'),
                mods: rune::Mods {
                    ctrl: true,
                    ..rune::Mods::NONE
                }
            },
            tx
        ));
    });
    rt.frame(0.);
}

#[test]
fn vault_sources_use_note_history_and_external_paths_are_inert(
) -> Result<(), Box<dyn std::error::Error>> {
    let (mut rt, _project) = scene()?;
    let path = |rt: &Runtime<State>| rt.state.home.notes().and_then(Model::selected_path);
    let original = path(&rt);
    press(&mut rt, "note-source-2");
    assert_eq!(path(&rt), original);
    assert!(rt.find("open-files").is_none());
    press(&mut rt, "note-source-1");
    assert_eq!(path(&rt), Some(Path::new(VAULT_DIR).join("other.md")));
    assert!(rt.find("open-files").is_none());
    back(&mut rt);
    assert_eq!(path(&rt), original);
    Ok(())
}

#[test]
fn editor_source_and_both_return_actions_preserve_note_draft(
) -> Result<(), Box<dyn std::error::Error>> {
    let (mut rt, project) = scene()?;
    let note = Path::new(VAULT_DIR).join("guide.md");
    let file = project.0.join(&note);
    let original = fs::read(&file)?;
    press(&mut rt, "Edit");
    let key = format!("source-{VAULT_DIR}/guide.md");
    let deadline = Instant::now() + Duration::from_secs(5);
    while rt.find(&key).is_none() {
        assert!(Instant::now() < deadline);
        rt.update(|s, tx| {
            s.home.drafts.poll(tx, |_, _| {});
        });
        rt.frame(0.016);
        std::thread::sleep(Duration::from_millis(5));
    }
    press(&mut rt, &key);
    rt.key(KeyEvent {
        key: Key::Text("pending".into()),
        mods: rune::Mods::NONE,
    });
    rt.frame(0.016);
    for keyboard in [false, true] {
        press(&mut rt, "note-source-0");
        assert_eq!(
            rt.state.home.editor.selected_path(),
            Some(Path::new("example.rs"))
        );
        while rt.find("editor-code-area").is_none() {
            assert!(Instant::now() < deadline);
            rt.update(|s, tx| {
                s.home.editor.poll(&project.0, tx);
            });
            rt.frame(0.016);
            std::thread::sleep(Duration::from_millis(5));
        }
        for _ in 0..15 {
            rt.frame(0.016);
        }
        assert!(rt.find("source/229").is_some());
        if keyboard {
            back(&mut rt);
        } else {
            press(&mut rt, "Back to note");
        }
        assert!(rt.find(&key).is_some());
        assert!(rt.find("note-source-0").is_some());
        let (draft, _) = rt.state.home.drafts.cursor(&note).ok_or("missing draft")?;
        assert!(draft.text.contains("pending"));
    }
    assert_eq!(fs::read(file)?, original);
    Ok(())
}

#[test]
fn returning_from_a_distant_source_reveals_it_without_mounting_the_full_list(
) -> Result<(), Box<dyn std::error::Error>> {
    let (mut rt, _project) = scene()?;
    rt.update(|s, tx| {
        if let Some(notes) = s.home.notes_mut() {
            notes.provenance.sources = (0..7000).map(|i| format!("example.rs:{}", i + 1)).collect();
            notes.reveal_source(199, tx);
        }
    });
    for _ in 0..5 {
        rt.frame(0.1);
    }
    let check = |rt: &Runtime<State>| {
        assert!(rt.find("note-source-199").is_some());
        assert!(rt.find("note-source-0").is_none());
        assert!(rt.find("note-source-6999").is_none());
        let count = rt
            .elements()
            .iter()
            .filter(|e| {
                e.key
                    .as_deref()
                    .is_some_and(|k| k.starts_with("note-source-"))
            })
            .count();
        assert!((1..200).contains(&count), "{count}");
    };
    check(&rt);
    press(&mut rt, "note-source-199");
    press(&mut rt, "Back to note");
    for _ in 0..5 {
        rt.frame(0.1);
    }
    check(&rt);
    Ok(())
}

#[test]
fn a_save_conflict_survives_following_a_source_and_returning(
) -> Result<(), Box<dyn std::error::Error>> {
    let (mut rt, project) = scene()?;
    let mut env = EnvironmentData::empty(EnvironmentName::new("local".into()));
    env.add_group(project.0.clone(), None);
    rt.state.home.bridge = crate::runtime::bridge::Bridge::for_project(env)?;
    let deadline = Instant::now() + Duration::from_secs(5);
    while !rt.state.home.bridge.connected() {
        rt.update(|s, tx| {
            s.home.poll(tx);
        });
        rt.frame(0.016);
        assert!(Instant::now() < deadline);
        std::thread::sleep(Duration::from_millis(5));
    }
    let note = Path::new(VAULT_DIR).join("guide.md");
    let file = project.0.join(&note);
    let key = format!("source-{}", note.display());
    press(&mut rt, "Edit");
    wait_for(&mut rt, &key);
    press(&mut rt, &key);
    rt.key(KeyEvent {
        key: Key::Text("keep my draft".into()),
        mods: rune::Mods::NONE,
    });
    rt.frame(0.016);
    let external = "# Edited elsewhere\n";
    fs::write(&file, external)?;
    press(&mut rt, "Save");
    let error = format!("draft-save-error-{}", note.display());
    wait_for(&mut rt, &error);
    press(&mut rt, "note-source-0");
    press(&mut rt, "Back to note");
    let message = rt
        .elements()
        .into_iter()
        .find(|e| e.key.as_deref() == Some(&error))
        .and_then(|e| e.text)
        .ok_or("missing save error")?;
    assert!(message.contains("changed on disk"), "{message}");
    let (draft, _) = rt.state.home.drafts.cursor(&note).ok_or("missing draft")?;
    assert!(draft.text.contains("keep my draft"));
    assert_eq!(fs::read_to_string(file)?, external);
    Ok(())
}

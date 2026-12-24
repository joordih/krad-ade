use super::*;
use crate::test_support::press;
use krad_lsp::lsp_types::{Position, Range, TextEdit};
use rune::{Env, KeyEvent, Runtime};

fn fixture() -> (State, Key) {
    let mut state = State::default();
    let key = Key {
        host: krad_domain::Host::Local,
        environment: "local".into(),
        root: PathBuf::from("/project"),
        relative: "README.md".into(),
    };
    state
        .home
        .drafts
        .scope(Some((key.environment.clone(), key.root.clone())), true);
    state
        .home
        .drafts
        .open
        .insert(key.clone(), Load::Ready(Buffer::new(String::new())));
    (state, key)
}

#[test]
fn multiline_edits_survive_failed_save_and_workspace_switch() {
    let (mut state, key) = fixture();
    let (sink, changes) = channel();
    state.home.drafts.bind_editor(Some(sink));
    let mut rt = Runtime::new(
        state,
        |s, _| {
            let drafts = &s.home.drafts;
            let file = Path::new("README.md");
            col()
                .w_full()
                .h_full()
                .child(drafts.button(file))
                .child(drafts.editor(file).unwrap_or_else(rune::el))
        },
        (720., 530.),
        Env {
            scale: 1.,
            system_dark: true,
        },
    );
    rt.frame(0.);
    press(&mut rt, "source-README.md");
    for key in [
        rune::Key::Text("One".into()),
        rune::Key::Enter,
        rune::Key::Text("Two".into()),
    ] {
        rt.key(KeyEvent {
            key,
            mods: rune::Mods::default(),
        });
        rt.frame(0.);
    }
    rt.state.home.drafts.poll(&mut Tx::default(), |_, _| {});
    assert!(matches!(changes.try_recv(), Ok(DraftChange::Edited {text, ..}) if text == "One\nTwo"));
    press(&mut rt, "Save");
    let drafts = &mut rt.state.home.drafts;
    let current = drafts.project.clone();
    drafts.scope(Some(("other".into(), key.root.clone())), true);
    assert!(drafts.editor(&key.relative).is_none());
    drafts.scope(current, false);
    assert!(
        matches!(drafts.open.get(&key),Some(Load::Ready(buffer)) if buffer.edit.text=="One\nTwo" && matches!(buffer.saving,Load::Failed(_)))
    );
    assert!(!drafts.save(&key.relative, &rt.state.home.bridge));
}

#[test]
fn only_a_successful_reply_updates_the_preview() -> Result<(), String> {
    let (mut state, key) = fixture();
    let drafts = &mut state.home.drafts;
    let (reply, receiver) = channel();
    let mut buffer = Buffer::new("hello\r\n".into());
    buffer.edit.replace_text("Hello\nWorld\n");
    buffer.saving = Load::Pending(receiver);
    drafts.open.insert(key.clone(), Load::Ready(buffer));
    let mut preview = String::new();
    let mut refresh = |path: &Path, text: &str| {
        assert_eq!(path, key.relative);
        preview.push_str(text);
    };
    assert!(!drafts.poll(&mut Tx::default(), &mut refresh));
    reply.send(Ok(())).map_err(|error| error.to_string())?;
    assert!(drafts.poll(&mut Tx::default(), &mut refresh));
    assert_eq!(preview, "Hello\r\nWorld\r\n");
    assert!(drafts.open.is_empty());
    Ok(())
}

#[test]
fn each_change_is_shared_once_with_its_project_and_dropping_ends_it() {
    let (mut state, key) = fixture();
    let drafts = &mut state.home.drafts;
    let (sink, changes) = channel();
    drafts.bind_editor(Some(sink));
    let type_text = |drafts: &mut Model, text: &str| {
        if let Some(Load::Ready(buffer)) = drafts.open.get_mut(&key) {
            buffer.touched = true;
            buffer.edit.replace_text(text);
        }
        drafts.poll(&mut Tx::default(), |_, _| {});
    };
    type_text(drafts, "one");
    type_text(drafts, "one");
    type_text(drafts, "two");
    drafts.discard(&key);
    let revision = DraftRevision::default().next();
    let edited = |revision, text: &str| DraftChange::Edited {
        root: key.root.clone(),
        relative: key.relative.clone(),
        revision,
        text: text.into(),
    };
    assert_eq!(
        changes.try_iter().collect::<Vec<_>>(),
        [
            edited(revision, "one"),
            edited(revision.next(), "two"),
            DraftChange::Dropped {
                root: key.root.clone(),
                relative: key.relative.clone(),
            },
        ]
    );
}

#[test]
fn rebinding_replays_only_the_active_workspace_and_follows_new_edits() {
    let (mut state, key) = fixture();
    let drafts = &mut state.home.drafts;
    let (sink, first) = channel();
    drafts.bind_editor(Some(sink));
    let type_text = |drafts: &mut Model, text: &str| {
        if let Some(Load::Ready(buffer)) = drafts.open.get_mut(&key) {
            buffer.edit.replace_text(text);
            buffer.touched = true;
        }
        drafts.poll(&mut Tx::default(), |_, _| {});
    };
    type_text(drafts, "retained");
    let initial = first.try_recv().ok();
    assert!(initial.is_some());
    drafts.scope(Some(("another".into(), key.root.clone())), true);
    let (sink, other) = channel();
    drafts.bind_editor(Some(sink));
    assert!(other.try_recv().is_err());
    drafts.scope(Some((key.environment.clone(), key.root.clone())), true);
    let (sink, reopened) = channel();
    drafts.bind_editor(Some(sink));
    assert_eq!(reopened.try_recv().ok(), initial);
    type_text(drafts, "updated");
    assert!(matches!(reopened.try_recv(), Ok(DraftChange::Edited {text, ..}) if text == "updated"));
    assert!(first.try_recv().is_err());
    assert!(other.try_recv().is_err());
}

#[test]
fn late_save_does_not_replace_another_workspaces_draft() -> Result<(), String> {
    let (mut state, key) = fixture();
    let drafts = &mut state.home.drafts;
    let (reply, result) = channel();
    let mut pending = Buffer::new("first workspace".into());
    pending.saving = Load::Pending(result);
    drafts.open.insert(key.clone(), Load::Ready(pending));
    let other = Key {
        environment: "other".into(),
        ..key.clone()
    };
    drafts.scope(Some((other.environment.clone(), other.root.clone())), true);
    drafts.open.insert(
        other.clone(),
        Load::Ready(Buffer::new("second workspace".into())),
    );
    let (sink, events) = channel();
    drafts.bind_editor(Some(sink));
    reply.send(Ok(())).map_err(|error| error.to_string())?;
    let mut reloaded = false;
    assert!(drafts.poll(&mut Tx::default(), |_, _| reloaded = true));
    assert!(!reloaded);
    assert!(events.try_recv().is_err());
    assert!(!drafts.open.contains_key(&key));
    assert!(
        matches!(drafts.open.get(&other), Some(Load::Ready(buffer)) if buffer.text() == "second workspace")
    );
    Ok(())
}

#[test]
fn navigation_preserves_unicode_cursor_columns_and_draft_text() -> Result<(), &'static str> {
    use krad_domain::{NavigationStep, SessionId};
    let (mut state, key) = fixture();
    let home = &mut state.home;
    let text = "aé🦀Z\n".repeat(24);
    let mut buffer = Buffer::new("original".into());
    buffer.edit.replace_text(&text);
    home.drafts.open.insert(key.clone(), Load::Ready(buffer));
    let mut tx = Tx::default();
    home.editor
        .open_project_file(&key.root, key.relative.clone(), &home.drafts);
    let session = Some(SessionId(1));
    for (line, column) in [(0, 3), (10, 2), (22, 1)] {
        assert!(home
            .drafts
            .move_cursor(&key.relative, line, column, &mut tx));
        home.editor
            .track_location(&key.root, session, &mut home.drafts, &mut tx);
    }
    home.editor
        .navigate_history(NavigationStep::Back, &home.drafts);
    home.editor
        .track_location(&key.root, session, &mut home.drafts, &mut tx);
    assert!(!home.editor.can_navigate(NavigationStep::Back));
    let (edit, _) = home.drafts.cursor(&key.relative).ok_or("lost draft")?;
    assert_eq!(edit.focus, edit.line_range(10).start + "aé".len());
    home.editor
        .navigate_history(NavigationStep::Forward, &home.drafts);
    home.editor
        .track_location(&key.root, session, &mut home.drafts, &mut tx);
    let (edit, _) = home.drafts.cursor(&key.relative).ok_or("lost draft")?;
    assert_eq!(edit.focus, edit.line_range(22).start + 1);
    assert_eq!(edit.text, text);
    Ok(())
}

#[test]
fn same_path_on_another_host_cannot_reuse_the_local_draft() -> Result<(), Box<dyn std::error::Error>>
{
    let (mut state, key) = fixture();
    let drafts = &mut state.home.drafts;
    assert!(drafts.has_draft(&key.relative));
    let remote = crate::runtime::bridge::files::Project {
        environment: key.environment.clone(),
        root: key.root.clone(),
        host: krad_domain::Host::Ssh {
            destination: "example.invalid".parse()?,
        },
    };
    drafts.remote_scope(&remote, &krad_host::HostLink::Local);
    assert!(!drafts.has_draft(&key.relative));
    assert!(!drafts.can_edit(&key.relative));
    drafts.scope(Some((key.environment, key.root)), true);
    assert!(drafts.has_draft(&key.relative));
    Ok(())
}

#[test]
fn find_in_file_selects_unsaved_unicode_matches_without_editing() -> Result<(), &'static str> {
    let (mut state, key) = fixture();
    let mut buffer = Buffer::new("disk".into());
    let text = "écriture 🦀\n🦀 second 🦀";
    buffer.edit.replace_text(text);
    state
        .home
        .drafts
        .open
        .insert(key.clone(), Load::Ready(buffer));
    state
        .home
        .editor
        .open_project_file(&key.root, key.relative.clone(), &state.home.drafts);
    let mut rt = Runtime::new(
        state,
        |s, _| crate::features::editor::view(&s.home.editor, &s.home.drafts),
        (1120., 670.),
        Env::new(true, 1.),
    );
    rt.frame(0.);
    press(&mut rt, "Find in file");
    for key in [rune::Key::Text("🦀".into()), rune::Key::Enter] {
        rt.key(KeyEvent {
            key,
            mods: rune::Mods::default(),
        });
        rt.frame(0.);
    }
    let edit = |rt: &Runtime<State>| {
        rt.state
            .home
            .drafts
            .cursor(&key.relative)
            .map(|(e, _)| (e.selected().to_owned(), e.focus))
    };
    assert_eq!(edit(&rt), Some(("🦀".into(), "écriture 🦀".len())));
    rt.frame(0.6);
    rt.settle_all();
    assert_eq!(rt.state.home.editor.find_status(), "1 / 3");
    for shift in [false, true] {
        rt.key(KeyEvent {
            key: rune::Key::Enter,
            mods: rune::Mods {
                shift,
                ..rune::Mods::default()
            },
        });
        rt.frame(0.);
        assert_eq!(
            rt.state.home.editor.find_status(),
            if shift { "1 / 3" } else { "2 / 3" }
        );
    }
    press(&mut rt, "Previous match");
    assert_eq!(rt.state.home.editor.find_status(), "3 / 3");
    assert_eq!(edit(&rt), Some(("🦀".into(), text.len())));
    press(&mut rt, "Next match");
    assert_eq!(edit(&rt), Some(("🦀".into(), "écriture 🦀".len())));
    rt.update(|s, tx| {
        s.home.navigate(crate::Page::Editor);
        assert!(s.home.key(
            &KeyEvent {
                key: rune::Key::Escape,
                mods: rune::Mods::default(),
            },
            tx
        ));
    });
    rt.frame(0.);
    assert!(rt.find("file-find").is_none());
    let (edit, _) = rt
        .state
        .home
        .drafts
        .cursor(&key.relative)
        .ok_or("missing draft")?;
    assert_eq!(edit.text, text);
    assert_eq!(edit.selected(), "🦀");
    Ok(())
}

fn fix_for(key: &Key, base: &str, edits: Vec<TextEdit>) -> QuickFix {
    QuickFix {
        title: "Fix".into(),
        root: key.root.clone(),
        relative: key.relative.clone(),
        line: Some(1),
        base: crate::features::editor::Stamp::from(base),
        edits,
    }
}

#[test]
fn a_fixed_file_stays_open_after_saving() -> Result<(), String> {
    let (mut state, key) = fixture();
    let drafts = &mut state.home.drafts;
    drafts
        .open
        .insert(key.clone(), Load::Ready(Buffer::new("one\n".into())));
    let fix = fix_for(
        &key,
        "one\n",
        vec![TextEdit {
            range: Range::new(Position::new(0, 0), Position::new(0, 3)),
            new_text: "two".into(),
        }],
    );
    assert_eq!(drafts.apply_fix(&fix), Ok(()));
    let (reply, receiver) = channel();
    let Some(Load::Ready(buffer)) = drafts.open.get_mut(&key) else {
        return Err("missing buffer".into());
    };
    buffer.sent = buffer.text();
    buffer.saving = Load::Pending(receiver);
    buffer.edit.replace_text("three\n");
    reply.send(Ok(())).map_err(|error| error.to_string())?;
    drafts.poll(&mut Tx::default(), |_, _| {});
    assert!(
        matches!(drafts.open.get(&key), Some(Load::Ready(buffer)) if buffer.edit.text == "three\n")
    );
    assert!(drafts.has_draft(&key.relative));
    Ok(())
}

#[test]
fn keys_wait_while_a_note_is_being_saved() {
    let (mut state, key) = fixture();
    let drafts = &mut state.home.drafts;
    let (_, receiver) = channel();
    let mut buffer = Buffer::new("one\n".into());
    buffer.saving = Load::Pending(receiver);
    drafts.open.insert(key.clone(), Load::Ready(buffer));
    let event = KeyEvent {
        key: rune::Key::Tab,
        mods: rune::Mods::default(),
    };
    assert!(!drafts.write_key(&key.relative, &event));
    assert!(
        matches!(drafts.open.get(&key), Some(Load::Ready(buffer)) if buffer.edit.text == "one\n")
    );
}

#[test]
fn a_reread_file_is_shared_as_saved() -> Result<(), String> {
    let (mut state, key) = fixture();
    let drafts = &mut state.home.drafts;
    drafts
        .open
        .insert(key.clone(), Load::Ready(Buffer::new("one\n".into())));
    drafts.documents.insert(key.clone());
    let (sink, changes) = channel();
    drafts.bind_editor(Some(sink));
    let (reply, receiver) = channel();
    let Some(Load::Ready(buffer)) = drafts.open.get_mut(&key) else {
        return Err("missing buffer".into());
    };
    buffer.fresh = Load::Pending(receiver);
    reply
        .send(Ok("two\n".into()))
        .map_err(|error| error.to_string())?;
    drafts.poll(&mut Tx::default(), |_, _| {});
    assert_eq!(
        changes.try_recv().ok(),
        Some(DraftChange::Saved {
            root: key.root.clone(),
            relative: key.relative.clone(),
            text: "two\n".into(),
        })
    );
    assert!(
        matches!(drafts.open.get(&key), Some(Load::Ready(buffer)) if buffer.edit.text == "two\n")
    );
    Ok(())
}

#[test]
fn saving_forgets_a_pending_reread() {
    let (mut state, key) = fixture();
    state.home.drafts.documents.insert(key.clone());
    let (_, receiver) = channel();
    if let Some(Load::Ready(buffer)) = state.home.drafts.open.get_mut(&key) {
        buffer.edit.replace_text("changed\n");
        buffer.fresh = Load::Pending(receiver);
    }
    assert!(state.home.drafts.save(&key.relative, &state.home.bridge));
    assert!(
        matches!(state.home.drafts.open.get(&key), Some(Load::Ready(buffer)) if matches!(buffer.fresh, Load::Idle))
    );
}

use super::*;

fn chord(key: rune::Key, mods: rune::Mods) -> rune::KeyEvent {
    rune::KeyEvent { key, mods }
}

fn command(c: char, mods: rune::Mods) -> rune::KeyEvent {
    chord(rune::Key::Command(c), mods)
}

const CMD: rune::Mods = rune::Mods {
    cmd: true,
    shift: false,
    alt: false,
    ctrl: false,
    logo: false,
};
const CTRL: rune::Mods = rune::Mods {
    cmd: false,
    ctrl: true,
    ..CMD
};
const ALT: rune::Mods = rune::Mods {
    cmd: false,
    alt: true,
    ..CMD
};

fn editor_with_tabs(paths: &[&str]) -> State {
    let mut state = State::default();
    state.home.navigate(crate::Page::Editor);
    let root = PathBuf::from("/workspace/krad-ade");
    state.home.drafts.scope(Some(("local".into(), root)), true);
    let crate::shell::Model { editor, drafts, .. } = &mut state.home;
    for path in paths {
        editor.open_file(PathBuf::from(path), drafts);
    }
    state
}

fn shortcut_runtime(state: State) -> Runtime<State> {
    let mut rt = Runtime::new(
        state,
        |s, _| {
            let terminal = col()
                .key("editor-session-terminal")
                .child(el().key("terminal-probe").focusable(true).size(10., 10.));
            view_full(
                &s.home.editor,
                &s.home.drafts,
                Some(terminal.into()),
                None,
                &[],
                crate::WINDOW,
                None,
            )
        },
        (1440., 900.),
        Env {
            system_dark: true,
            scale: 1.,
        },
    );
    rt.set_key_platform(rune::KeyPlatform::Mac);
    rt.set_strict_keys(true);
    rt.frame(0.);
    rt
}

fn send(rt: &mut Runtime<State>, event: &rune::KeyEvent) -> bool {
    let mut handled = false;
    rt.update(|s, tx| handled = crate::shell::commands::key(s, event, tx));
    rt.frame(0.01);
    handled
}

#[test]
fn mac_tab_shortcuts_switch_and_close_files_and_keep_their_drafts() {
    let mut rt = shortcut_runtime(editor_with_tabs(&["a.rs", "b.rs", "c.rs"]));
    rt.update(|s, _| s.home.drafts.edit(Path::new("a.rs")));
    assert!(send(&mut rt, &command('1', CMD)));
    assert_eq!(
        rt.state.home.editor.selected_path(),
        Some(Path::new("a.rs"))
    );
    assert!(send(&mut rt, &command('1', CMD)));
    assert_eq!(rt.state.home.editor.selected, Some(0));
    assert!(!send(&mut rt, &command('9', CMD)));
    assert!(send(&mut rt, &command('w', CMD)));
    assert_eq!(rt.state.home.editor.tabs.len(), 2);
    assert_eq!(
        rt.state.home.editor.selected_path(),
        Some(Path::new("b.rs"))
    );
    assert!(tabs::has_draft(&rt.state.home.drafts, Path::new("a.rs")));
    rt.update(|s, _| {
        let crate::shell::Model { editor, drafts, .. } = &mut s.home;
        editor.open_file(PathBuf::from("a.rs"), drafts);
    });
    assert!(tabs::has_draft(&rt.state.home.drafts, Path::new("a.rs")));
    assert_eq!(
        rt.state.home.editor.selected_path(),
        Some(Path::new("a.rs"))
    );
}

#[test]
fn tab_shortcuts_leave_other_chords_and_closed_editors_alone() {
    let mut rt = shortcut_runtime(editor_with_tabs(&["a.rs", "b.rs"]));
    let shifted = rune::Mods { shift: true, ..CMD };
    for event in [
        command('w', shifted),
        command(
            'w',
            rune::Mods {
                alt: true,
                ..shifted
            },
        ),
        command('2', shifted),
        chord(rune::Key::Text("1".into()), ALT),
        chord(rune::Key::Text("w".into()), rune::Mods::default()),
    ] {
        assert!(!send(&mut rt, &event));
    }
    assert_eq!(rt.state.home.editor.tabs.len(), 2);
    rt.update(|s, _| {
        s.home.editor.close_tab(1);
        s.home.editor.close_tab(0);
    });
    assert!(!send(&mut rt, &command('w', CMD)));
}

#[test]
fn tab_shortcuts_stay_out_of_the_palette_and_other_pages() {
    let mut rt = shortcut_runtime(editor_with_tabs(&["a.rs", "b.rs"]));
    rt.update(|s, tx| s.palette.open(tx));
    rt.frame(0.01);
    send(&mut rt, &command('w', CMD));
    assert_eq!(rt.state.home.editor.tabs.len(), 2);
    rt.update(|s, _| {
        s.palette.close();
        s.home.navigate(crate::Page::Notes);
    });
    rt.frame(0.01);
    assert!(!send(&mut rt, &command('1', CMD)));
    assert_eq!(rt.state.home.editor.tabs.len(), 2);
    assert_eq!(rt.state.home.editor.selected, Some(1));
}

#[test]
fn other_platforms_switch_with_alt_digits_and_leave_ctrl_w_to_the_terminal() {
    let mut rt = shortcut_runtime(editor_with_tabs(&["a.rs", "b.rs"]));
    rt.set_key_platform(rune::KeyPlatform::Linux);
    assert!(!send(&mut rt, &command('1', CTRL)));
    assert!(send(&mut rt, &chord(rune::Key::Text("1".into()), ALT)));
    assert_eq!(
        rt.state.home.editor.selected_path(),
        Some(Path::new("a.rs"))
    );
    rt.update(|_, tx| tx.focus("terminal-probe", false));
    rt.frame(0.01);
    assert!(!send(&mut rt, &command('w', CTRL)));
    assert_eq!(rt.state.home.editor.tabs.len(), 2);
    rt.update(|_, tx| tx.blur());
    rt.frame(0.01);
    assert!(send(&mut rt, &command('w', CTRL)));
    assert_eq!(
        rt.state.home.editor.selected_path(),
        Some(Path::new("b.rs"))
    );
}

#[test]
fn close_all_tabs_keeps_editor_drafts_and_clears_the_preview() {
    for (platform, mods) in [
        (rune::KeyPlatform::Mac, rune::Mods { alt: true, ..CMD }),
        (
            rune::KeyPlatform::Linux,
            rune::Mods {
                alt: true,
                shift: true,
                ..CTRL
            },
        ),
    ] {
        let mut rt = shortcut_runtime(editor_with_tabs(&["a.rs", "b.rs"]));
        rt.set_key_platform(platform);
        rt.update(|s, _| s.home.drafts.edit(Path::new("a.rs")));
        assert!(send(&mut rt, &command('w', mods)));
        assert!(rt.state.home.editor.tabs.is_empty());
        assert!(rt.state.home.editor.selected_path().is_none());
        assert!(matches!(rt.state.home.editor.source, Load::Idle));
        assert!(tabs::has_draft(&rt.state.home.drafts, Path::new("a.rs")));
    }
}

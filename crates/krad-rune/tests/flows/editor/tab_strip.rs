use super::*;
use crate::test_support::{enter, focused, key, semantics};
use rune::Key;

fn strip() -> Runtime<State> {
    let mut state = State::default();
    let m = &mut state.home.editor;
    m.tabs = (0..MAX_TABS).map(|i| tab(&format!("item{i}.rs"))).collect();
    m.selected = Some(1);
    m.tabs[1].preview = true;
    let mut rt = runtime(state);
    rt.set_system_reduced_motion(true);
    rt.settle_all();
    rt
}

fn visible(rt: &Runtime<State>, index: usize) -> bool {
    let rect = |name: &str| {
        rt.elements()
            .into_iter()
            .find(|e| e.key.as_deref() == Some(name))
            .map(|e| e.rect)
    };
    let Some([x, _, width, _]) = rect("file-tabs") else {
        return false;
    };
    let Some([left, _, size, _]) = rect(&format!("editor-tab-slot-{index}")) else {
        return false;
    };
    left >= x && left + size <= x + width
}

#[test]
fn shortcuts_reveal_the_whole_selected_file_tab() {
    let mut rt = strip();
    assert!(!visible(&rt, MAX_TABS - 1));
    for index in [MAX_TABS - 1, 0] {
        rt.update(move |s, tx| {
            assert!(s.home.editor.show_tab_at(index));
            s.home.editor.poll(Path::new(""), tx);
        });
        rt.frame(0.);
        rt.settle_all();
        assert!(visible(&rt, index), "tab {index} clipped");
    }
}

#[test]
fn keyboard_reveals_preview_without_reading_and_space_pins_it() {
    let mut rt = strip();
    enter(&mut rt, "editor-tab-");
    key(&mut rt, Key::End);
    rt.settle_all();
    assert!(visible(&rt, MAX_TABS - 1));
    assert!(!visible(&rt, 1));
    assert!(matches!(rt.state.home.editor.source, Load::Idle));
    rt.update(|s, tx| {
        assert!(s.home.editor.show_tab_at(1));
        s.home.editor.poll(Path::new(""), tx);
    });
    rt.frame(0.);
    rt.settle_all();
    assert!(visible(&rt, 1));
    key(&mut rt, Key::Home);
    key(&mut rt, Key::Right);
    key(&mut rt, Key::Text(" ".into()));
    assert_eq!(semantics(&rt, "editor-tab-1")["t"], "item1.rs");
    assert!(!rt.state.home.editor.tabs[1].preview);
    assert!(matches!(rt.state.home.editor.source, Load::Idle));
}

#[test]
fn file_tabs_move_focus_without_opening_and_keep_close_reachable() {
    let mut rt = strip();
    assert_eq!(semantics(&rt, "file-tabs")["o"], "tablist");
    assert_eq!(semantics(&rt, "editor-tab-1")["t"], "item1.rs, preview");
    assert_eq!(
        enter(&mut rt, "editor-tab-").as_deref(),
        Some("editor-tab-1")
    );
    key(&mut rt, Key::Left);
    assert_eq!(focused(&rt).as_deref(), Some("editor-tab-0"));
    key(&mut rt, Key::Left);
    rt.settle_all();
    assert_eq!(focused(&rt), Some(format!("editor-tab-{}", MAX_TABS - 1)));
    assert!(visible(&rt, MAX_TABS - 1));
    assert_eq!(rt.state.home.editor.selected, Some(1));
    key(&mut rt, Key::Right);
    key(&mut rt, Key::Enter);
    assert_eq!(rt.state.home.editor.selected, Some(0));
    assert_eq!(semantics(&rt, "editor-tab-0")["se"], true);
    key(&mut rt, Key::Tab);
    assert_eq!(focused(&rt).as_deref(), Some("editor-tab-close-0"));
    key(&mut rt, Key::Text(" ".into()));
    assert_eq!(rt.state.home.editor.tabs.len(), MAX_TABS - 1);
    assert_eq!(focused(&rt).as_deref(), Some("editor-tab-0"));
}

#[test]
fn returning_to_a_project_refreshes_the_preview_from_disk() -> io::Result<()> {
    let root = temp_dir("resume-preview")?;
    let result = (|| {
        let mut state = State::default();
        let m = &mut state.home.editor;
        m.root.clone_from(&root);
        m.tabs = vec![tab("left.rs"), tab("active.txt")];
        m.tabs[1].preview = true;
        m.selected = Some(1);
        m.utility_tab = UtilityTab::Problems;
        m.panel_hidden = true;
        m.reload_saved(Path::new("active.txt"), "old");
        let files = std::mem::take(m)
            .into_open_files(&root)
            .ok_or_else(|| io::Error::other("Missing open files"))?;
        fs::write(root.join("active.txt"), "fresh")?;
        m.restore_files(&root, files);
        assert!(matches!(m.source, Load::Idle));
        let mut rt = runtime(state);
        settle(&mut rt, &root)?;
        let m = &rt.state.home.editor;
        assert!(matches!(&m.source, Load::Ready(lines) if lines[0].text == "fresh"));
        assert!(m.tabs[1].preview);
        assert!(m.panel_hidden);
        assert!(matches!(m.utility_tab, UtilityTab::Problems));
        Ok(())
    })();
    fs::remove_dir_all(root)?;
    result
}

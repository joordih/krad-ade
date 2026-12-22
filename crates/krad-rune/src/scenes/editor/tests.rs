use crate::{
    test_support::{press, scene},
    Page,
};
#[test]
fn collapsing_a_directory_keeps_the_file_open() {
    let mut rt = scene(Page::Editor);
    press(&mut rt, "tree-5");
    assert_eq!(rt.state.editor.tab, 2);
    press(&mut rt, "tree-1");
    assert!(rt.find("tree-5").is_none());
    assert_eq!(rt.state.editor.tab, 2);
    press(&mut rt, "diagnostic");
    assert!(rt.state.editor.diagnostic);
    press(&mut rt, "quick-fix");
    assert!(!rt.state.editor.diagnostic);
    press(&mut rt, "utilities");
    assert!(rt.state.editor.collapsed);
}

use super::*;
use crate::{
    features::editor::{self as live_editor, highlight::highlight_lines, tabs::Tab, UtilityTab},
    test_support::press,
    ui::Load,
    State, WINDOW,
};
use rune::{Env, Runtime};

fn scene(root: &Path) -> Result<Runtime<State>, String> {
    let mut state = State::default();
    state
        .home
        .drafts
        .scope(Some(("local".into(), root.into())), true);
    let editor = &mut state.home.editor;
    editor.root = root.into();
    editor.tabs = vec![Tab {
        path: MAIN.into(),
        preview: false,
    }];
    editor.selected = Some(0);
    editor.source = Load::Ready(highlight_lines(Path::new(MAIN), SOURCE).into());
    editor.panel_hidden = true;
    let plan = rust_plan(root)?;
    let servers = &mut editor.language;
    let start = starting(servers, &plan);
    deliver(
        servers,
        &plan,
        start,
        Event::Diagnostics {
            path: MAIN.into(),
            diagnostics: vec![mismatched()],
        },
    );
    assert!(servers.receive());
    editor.problems = servers.problems();
    let mut rt = Runtime::new(
        state,
        |s, _| live_editor::view(&s.home.editor, &s.home.drafts),
        WINDOW,
        Env {
            system_dark: true,
            scale: 1.,
        },
    );
    rt.set_strict_keys(true);
    rt.frame(0.);
    Ok(rt)
}

#[test]
fn inline_fix_opens_problems_and_uses_the_diagnostic_on_that_line() -> Result<(), String> {
    let folder = Folder::create().map_err(|e| e.to_string())?;
    let mut rt = scene(&folder.0)?;
    press(&mut rt, "editor-lens-fix-0");
    for _ in 0..50 {
        rt.frame(1. / 60.);
    }
    let editor = &rt.state.home.editor;
    assert!(editor.shows_utility(UtilityTab::Problems));
    assert_eq!(
        editor.language.fixing().map(|f| &f.problem),
        Some(&problem())
    );
    assert!(rt.find("editor-quick-fix").is_some());
    press(&mut rt, "editor-quick-fix-close");
    assert!(rt.find("editor-problem-0").is_some());
    Ok(())
}

#[test]
fn choosing_a_fix_reports_success_only_after_the_draft_is_checked() -> Result<(), String> {
    for contents in [SOURCE, "let a = another;\n"] {
        let folder = Folder::create().map_err(|e| e.to_string())?;
        let root = &folder.0;
        fs::create_dir_all(root.join("src")).map_err(|e| e.to_string())?;
        fs::write(root.join(MAIN), contents).map_err(|e| e.to_string())?;
        let mut rt = scene(root)?;
        press(&mut rt, "editor-lens-fix-0");
        let plan = rust_plan(root)?;
        rt.update(|s, _| {
            let servers = &mut s.home.editor.language;
            asking(root, servers, &plan);
            assert!(servers.offered(FixAsk(2), Ok(vec![offer("Change to c")])));
        });
        rt.frame(0.);
        for _ in 0..50 {
            rt.frame(1. / 60.);
        }
        press(&mut rt, "editor-quick-fix-0");
        let home = &mut rt.state.home;
        assert!(matches!(
            state(&home.editor.language),
            Some(FixState::Opening(_))
        ));
        wait_for_file(&mut home.drafts);
        assert!(home.editor.finish_fix(&mut home.drafts));
        let result = state(&home.editor.language);
        if contents == SOURCE {
            assert!(matches!(result, Some(FixState::Applied(_))));
        } else {
            assert_eq!(result, Some(&FixState::Refused(FixRefused::Stale)));
        }
        let (edit, _) = home
            .drafts
            .cursor(Path::new(MAIN))
            .ok_or("missing buffer")?;
        assert_eq!(edit.text, if contents == SOURCE { FIXED } else { contents });
        assert_eq!(
            fs::read_to_string(root.join(MAIN)).map_err(|e| e.to_string())?,
            contents
        );
    }
    Ok(())
}

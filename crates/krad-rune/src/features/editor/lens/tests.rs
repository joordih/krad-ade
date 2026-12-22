use super::{
    super::{highlight::highlight_lines, tabs::Tab, Problem},
    ask::ask_key,
};
use crate::{ui::Load, State, WINDOW};
use krad_domain::ProblemSeverity;
use rune::{Env, Runtime};
use std::path::{Path, PathBuf};

const KEPT: &str = "Keep this line";

fn warning(line: usize) -> Problem {
    Problem {
        severity: ProblemSeverity::Warning,
        message: "unused result of `try_send` that must be used".into(),
        path: Some(PathBuf::from("bus.rs")),
        line: Some(line),
    }
}

#[test]
fn the_reference_names_the_file_line_and_diagnostic() {
    assert_eq!(
        warning(22).reference(),
        "bus.rs:22 · warning: unused result of `try_send` that must be used"
    );
    let loose = Problem {
        severity: ProblemSeverity::Error,
        message: "broken".into(),
        path: None,
        line: None,
    };
    assert_eq!(loose.reference(), "error: broken");
}

#[test]
fn read_only_editor_offers_no_agent_and_keeps_the_draft() {
    let mut state = State::default();
    state.home.chat.restore_draft(KEPT.into());
    let editor = &mut state.home.editor;
    editor.tabs = vec![Tab {
        path: PathBuf::from("bus.rs"),
        preview: false,
    }];
    editor.selected = Some(0);
    editor.source = Load::Ready(highlight_lines(
        Path::new("bus.rs"),
        "fn a() {\n    b();\n}\n",
    ));
    editor.problems = vec![warning(2)];
    let mut rt = Runtime::new(
        state,
        |s, _| crate::features::editor::view(&s.home.editor, &s.home.drafts),
        WINDOW,
        Env {
            system_dark: true,
            scale: 1.,
        },
    );
    rt.frame(0.);
    assert!(rt.find("editor-lens-1").is_some());
    assert!(!rt.state.home.can_ask_agent());
    assert!(rt.find(&ask_key(1)).is_none());
    rt.update(|s, tx| {
        assert!(!s.home.ask_agent(&warning(2).reference(), tx));
        assert_eq!(tx.focused(), None);
    });
    assert_eq!(rt.state.home.chat.draft_text(), KEPT);
}

#[test]
fn minimap_ranges_exclude_other_files_and_stop_at_the_last_visible_line() {
    let mut model = super::Model::default();
    model.tabs.push(Tab {
        path: "bus.rs".into(),
        preview: false,
    });
    model.selected = Some(0);
    model.problems = vec![
        Problem {
            path: None,
            line: None,
            ..warning(1)
        },
        Problem {
            path: Some("a.rs".into()),
            ..warning(1)
        },
        warning(2),
        Problem {
            severity: ProblemSeverity::Error,
            ..warning(4)
        },
        warning(4),
        Problem {
            path: Some("c.rs".into()),
            ..warning(2)
        },
    ];
    let problems = model.selected_problems();
    assert_eq!(problems.len(), 3);
    assert!(model.worst_problem(problems, 0..1).is_none());
    assert_eq!(model.worst_problem(problems, 1..3), Some(&warning(2)));
    assert_eq!(
        model.worst_problem(problems, 1..4).map(|p| p.severity),
        Some(ProblemSeverity::Error)
    );
    assert!(model.worst_problem(problems, 4..5).is_none());
    assert_eq!(model.problem_at(3), Some(&problems[1]));
}

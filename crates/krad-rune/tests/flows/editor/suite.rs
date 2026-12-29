mod panels;
mod shortcuts;
use super::*;
use crate::{features::drafts, test_support::press, ui::widgets::label, State};
use files::read_on;
use krad_host::HostLink;
use rune::{el, Env, Runtime};
use std::{fs, io, sync::Arc, time::Duration};

fn tab(path: &str) -> Tab {
    Tab {
        path: PathBuf::from(path),
        preview: false,
    }
}

pub(super) fn runtime(state: State) -> Runtime<State> {
    let mut rt = Runtime::new(
        state,
        |s, _| view(&s.home.editor, &s.home.drafts),
        (1440., 900.),
        Env {
            system_dark: true,
            scale: 1.,
        },
    );
    rt.set_strict_keys(true);
    rt.frame(0.);
    rt
}

pub(super) fn settle(rt: &mut Runtime<State>, root: &Path) -> io::Result<()> {
    for _ in 0..300 {
        let root = root.to_path_buf();
        rt.update(move |s, tx| {
            s.home.editor.poll(&root, tx);
        });
        rt.frame(1. / 60.);
        let editor = &rt.state.home.editor;
        let busy = matches!(editor.listing, Load::Pending(_))
            || matches!(editor.source, Load::Pending(_))
            || !editor.reveal.folders.is_empty()
            || editor.reveal.target.is_some();
        if !busy {
            return Ok(());
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    Err(io::Error::other("Editor did not settle"))
}

pub(super) fn temp_dir(tag: &str) -> io::Result<PathBuf> {
    let dir = std::env::temp_dir().join(format!("krad-live-editor-{tag}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir)?;
    Ok(dir)
}

#[test]
fn editor_reads_only_visible_regular_files_and_rejects_escape() -> io::Result<()> {
    let root = temp_dir("files")?;
    let result = (|| -> io::Result<()> {
        fs::write(root.join("a.txt"), "one\ntwo")?;
        fs::write(root.join(".hidden"), "hidden")?;
        fs::write(root.join("binary"), [0])?;
        fs::create_dir(root.join("folder"))?;
        #[cfg(unix)]
        {
            std::os::unix::fs::symlink("..", root.join("escape"))?;
            assert!(list(&root, Path::new("escape"), 1).is_err());
        }
        let nodes = list(&root, Path::new(""), 0)?;
        assert_eq!(nodes.len(), 3);
        assert_eq!(nodes[0].path, Path::new("folder"));
        let lines =
            read_on(&HostLink::Local, &root, Path::new("a.txt")).map_err(io::Error::other)?;
        let text: Vec<&str> = lines.iter().map(|line| line.text.as_str()).collect();
        assert_eq!(text, ["one", "two"]);
        for path in ["..", "folder", "binary"] {
            assert!(read_on(&HostLink::Local, &root, Path::new(path)).is_err());
        }
        Ok(())
    })();
    fs::remove_dir_all(root)?;
    result
}

#[test]
fn editor_previews_files_pins_them_and_switches_tabs() -> io::Result<()> {
    let mut state = State::default();
    let m = &mut state.home.editor;
    m.root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    m.tree = list(&m.root, Path::new(""), 0)?;
    let mut rt = runtime(state);
    let node = |rt: &Runtime<State>, file: &str| {
        rt.state
            .home
            .editor
            .tree
            .iter()
            .position(|node| node.path == Path::new(file))
            .ok_or_else(|| io::Error::other("Missing test fixture"))
    };
    let cargo = node(&rt, "Cargo.toml")?;
    let folder = node(&rt, "src")?;
    assert!(rt.find(&format!("editor-icon-{cargo}")).is_some());
    assert!(rt.find(&format!("editor-icon-{folder}")).is_some());
    press(&mut rt, &format!("editor-node-{cargo}"));
    assert_eq!(rt.state.home.editor.tabs.len(), 1);
    assert!(rt.state.home.editor.tabs[0].preview);
    press(&mut rt, &format!("editor-node-{cargo}"));
    assert!(!rt.state.home.editor.tabs[0].preview);
    let Load::Pending(receiver) = &rt.state.home.editor.source else {
        return Err(io::Error::other("File was not requested"));
    };
    let lines = receiver
        .recv_timeout(Duration::from_secs(3))
        .map_err(io::Error::other)?
        .map_err(io::Error::other)?;
    assert_eq!(
        lines.first().map(|line| line.text.as_str()),
        Some("[package]")
    );
    rt.update(move |s, _| s.home.editor.source = Load::Ready(lines));
    rt.frame(0.);
    assert!(rt.find("source").is_some());
    assert!(rt.find("editor-minimap").is_some());
    assert!(rt.find("editor-tab-pill").is_some());
    assert!(rt.find("editor-crumb-0").is_none());
    rt.update(|s, _| {
        let drafts = drafts::Model::default();
        s.home
            .editor
            .preview_file(PathBuf::from("README.md"), &drafts);
    });
    assert_eq!(rt.state.home.editor.tabs.len(), 2);
    press(&mut rt, "editor-tab-0");
    assert_eq!(
        rt.state.home.editor.selected_path(),
        Some(Path::new("Cargo.toml"))
    );
    press(&mut rt, "editor-tab-close-0");
    assert_eq!(
        rt.state.home.editor.selected_path(),
        Some(Path::new("README.md"))
    );
    Ok(())
}

#[test]
fn preview_tab_is_replaced_unless_it_holds_a_draft() {
    let mut state = State::default();
    let root = PathBuf::from("/workspace/krad-ade");
    state.home.drafts.scope(Some(("local".into(), root)), true);
    let State { home, .. } = &mut state;
    home.editor
        .preview_file(PathBuf::from("a.rs"), &home.drafts);
    home.editor
        .preview_file(PathBuf::from("b.rs"), &home.drafts);
    let paths = |m: &Model| -> Vec<PathBuf> { m.tabs.iter().map(|t| t.path.clone()).collect() };
    assert_eq!(paths(&home.editor), [PathBuf::from("b.rs")]);
    home.drafts.edit(Path::new("b.rs"));
    assert!(!home.editor.has_viewer(&home.drafts));
    home.editor.close_viewer(&home.drafts);
    assert_eq!(paths(&home.editor), [PathBuf::from("b.rs")]);
    home.editor
        .preview_file(PathBuf::from("c.rs"), &home.drafts);
    assert_eq!(
        paths(&home.editor),
        [PathBuf::from("b.rs"), PathBuf::from("c.rs")]
    );
    assert!(!home.editor.tabs[0].preview);
    assert!(home.editor.tabs[1].preview);
    home.editor.open_file(PathBuf::from("c.rs"), &home.drafts);
    assert!(!home.editor.tabs[1].preview);
}

#[test]
fn full_tab_bar_never_evicts_a_drafted_file() {
    let mut state = State::default();
    let root = PathBuf::from("/workspace/krad-ade");
    state.home.drafts.scope(Some(("local".into(), root)), true);
    let State { home, .. } = &mut state;
    home.drafts.edit(Path::new("file_0.rs"));
    for i in 0..=MAX_TABS {
        home.editor
            .open_file(PathBuf::from(format!("file_{i}.rs")), &home.drafts);
    }
    assert_eq!(home.editor.tabs.len(), MAX_TABS);
    assert_eq!(home.editor.tabs[0].path, PathBuf::from("file_0.rs"));
    assert_eq!(home.editor.tabs[1].path, PathBuf::from("file_2.rs"));
    assert_eq!(
        home.editor.selected_path(),
        Some(Path::new(&format!("file_{MAX_TABS}.rs")))
    );
}

#[test]
fn problem_opens_its_file_reveals_it_and_scrolls_to_the_line() -> io::Result<()> {
    let root = temp_dir("reveal")?;
    let result = (|| -> io::Result<()> {
        fs::create_dir_all(root.join("crates/bus/src"))?;
        let body = (1..=200)
            .map(|n| format!("let line_{n} = {n};"))
            .collect::<Vec<_>>()
            .join("\n");
        fs::write(root.join("crates/bus/src/lib.rs"), body)?;
        fs::write(root.join("top.rs"), "fn main() {}\n")?;
        let mut state = State::default();
        state.home.editor.problems = vec![
            Problem {
                severity: ProblemSeverity::Warning,
                message: "unused result".into(),
                path: Some(PathBuf::from("crates/bus/src/lib.rs")),
                line: Some(150),
            },
            Problem {
                severity: ProblemSeverity::Info,
                message: "consider a constant".into(),
                path: Some(PathBuf::from("crates/bus/src/lib.rs")),
                line: Some(150),
            },
        ];
        state.home.editor.utility_tab = UtilityTab::Problems;
        let mut rt = runtime(state);
        settle(&mut rt, &root)?;
        assert_eq!(rt.state.home.editor.tree.len(), 2);
        press(&mut rt, "editor-problem-0");
        settle(&mut rt, &root)?;
        let tree: Vec<&Path> = rt
            .state
            .home
            .editor
            .tree
            .iter()
            .map(|node| node.path.as_path())
            .collect();
        assert_eq!(
            tree,
            [
                Path::new("crates"),
                Path::new("crates/bus"),
                Path::new("crates/bus/src"),
                Path::new("crates/bus/src/lib.rs"),
                Path::new("top.rs"),
            ]
        );
        assert_eq!(
            rt.state.home.editor.selected_path(),
            Some(Path::new("crates/bus/src/lib.rs"))
        );
        assert!(!rt.state.home.editor.tabs[0].preview);
        assert!(rt.state.home.editor.line.is_none());
        for _ in 0..60 {
            rt.frame(1. / 60.);
        }
        assert!(rt.find("editor-lens-149").is_some());
        assert!(rt.find("editor-minimap").is_some());
        assert_eq!(
            rt.state.home.editor.problem_at(149).map(|p| p.severity),
            Some(ProblemSeverity::Warning)
        );
        press(&mut rt, "editor-crumb-0");
        settle(&mut rt, &root)?;
        press(&mut rt, "editor-node-0");
        assert_eq!(rt.state.home.editor.tree.len(), 2);
        press(&mut rt, "editor-crumb-1");
        settle(&mut rt, &root)?;
        assert_eq!(rt.state.home.editor.tree.len(), 4);
        Ok(())
    })();
    fs::remove_dir_all(root)?;
    result
}

#[test]
fn problem_lens_and_minimap_follow_editor_settings() {
    let mut m = Model {
        tabs: vec![tab("bus.rs")],
        selected: Some(0),
        source: Load::Ready(highlight_lines(Path::new("bus.rs"), "a\nb\nc\n").into()),
        problems: vec![
            Problem {
                severity: ProblemSeverity::Info,
                message: "info".into(),
                path: Some(PathBuf::from("bus.rs")),
                line: Some(1),
            },
            Problem {
                severity: ProblemSeverity::Error,
                message: "error".into(),
                path: Some(PathBuf::from("bus.rs")),
                line: Some(3),
            },
            Problem {
                severity: ProblemSeverity::Error,
                message: "elsewhere".into(),
                path: Some(PathBuf::from("other.rs")),
                line: Some(2),
            },
        ],
        ..Model::default()
    };
    assert!(m.problem_at(0).is_none());
    assert!(m.problem_at(1).is_none());
    assert_eq!(m.problem_at(2).map(|p| p.message.as_str()), Some("error"));
    m.problem_lens = ProblemLens::All;
    assert_eq!(m.problem_at(0).map(|p| p.message.as_str()), Some("info"));
    m.problem_lens = ProblemLens::Off;
    assert!(m.worst_problem(m.selected_problems(), 0..3).is_none());
    m.minimap = Minimap::Hidden;
    let mut state = State::default();
    *state.home.editor = m;
    let rt = runtime(state);
    assert!(rt.find("source").is_some());
    assert!(rt.find("editor-minimap").is_none());
}

#[test]
fn saved_preview_only_replaces_the_active_relative_path() {
    let mut m = Model {
        tabs: vec![tab("src/index.rs")],
        selected: Some(0),
        ..Model::default()
    };
    m.reload_saved(Path::new("other/index.rs"), "unrelated edit");
    assert!(matches!(m.source, Load::Idle));
    m.reload_saved(Path::new("src/index.rs"), "new\n\tcontent");
    let text: Vec<&str> = match &m.source {
        Load::Ready(lines) => lines.iter().map(|line| line.text.as_str()).collect(),
        _ => Vec::new(),
    };
    assert_eq!(text, ["new", "    content"]);
}

#[test]
fn syntax_highlighter_colors_tokens_and_handles_utf8() {
    let code = concat!(
        "const CAPACITY: usize = 256;\n",
        "pub fn publish(name: &str) -> EventBus {\n",
        "    let msg = \"héllo \\\"🚀\\\"\"; // café\n",
        "    /* block\n",
        "       comment */ call_me(42)\n",
        "}\n",
    );
    let lines = highlight_lines(Path::new("src/bus.rs"), code);
    assert_eq!(lines.len(), 6);
    for line in &lines {
        for &(start, end, _) in &line.spans {
            assert!(start < end);
            assert!(line.text.is_char_boundary(start));
            assert!(line.text.is_char_boundary(end));
        }
    }
    let tones = |row_idx: usize| -> Vec<(&str, u32)> {
        let line = &lines[row_idx];
        line.spans
            .iter()
            .map(|&(s, e, tone)| (&line.text[s..e], tone))
            .collect()
    };
    assert_eq!(
        tones(0),
        [
            ("const", highlight::KEYWORD),
            ("CAPACITY", highlight::CONSTANT),
            ("usize", highlight::TYPE),
            ("256", highlight::NUMBER),
        ]
    );
    assert_eq!(
        tones(1),
        [
            ("pub", highlight::KEYWORD),
            ("fn", highlight::KEYWORD),
            ("publish", highlight::FUNCTION),
            ("str", highlight::TYPE),
            ("EventBus", highlight::TYPE),
        ]
    );
    assert!(tones(2).contains(&("\"héllo \\\"🚀\\\"\"", highlight::STRING)));
    assert!(tones(2).contains(&("// café", highlight::COMMENT)));
    assert!(tones(4).contains(&("call_me", highlight::FUNCTION)));
    assert!(tones(4).contains(&("42", highlight::NUMBER)));
}

#[test]
fn tabs_support_twelve_files_and_close_updates_selection() {
    let mut m = Model::default();
    let drafts = drafts::Model::default();
    for i in 0..14 {
        m.open_file(PathBuf::from(format!("file_{i}.rs")), &drafts);
    }
    assert_eq!(m.tabs.len(), MAX_TABS);
    assert_eq!(m.tabs[0].path, PathBuf::from("file_2.rs"));
    assert_eq!(m.selected, Some(MAX_TABS - 1));
    m.select(5);
    m.close_tab(2);
    assert_eq!(m.selected, Some(4));
    assert_eq!(m.selected_path(), Some(Path::new("file_7.rs")));
    m.close_tab(4);
    assert_eq!(m.selected, Some(4));
    assert_eq!(m.selected_path(), Some(Path::new("file_8.rs")));
    while !m.tabs.is_empty() {
        m.close_tab(0);
    }
    assert_eq!(m.selected, None);
    assert!(matches!(m.source, Load::Idle));
}

#[test]
fn project_search_is_explicit_virtual_and_opens_the_matching_line() -> io::Result<()> {
    let root = temp_dir("project-search")?;
    let result = (|| -> io::Result<()> {
        fs::create_dir(root.join("src"))?;
        fs::write(
            root.join("src/lib.rs"),
            "other\n".repeat(149) + &"Needle\n".repeat(600),
        )?;
        let mut rt = runtime(State::default());
        settle(&mut rt, &root)?;
        press(&mut rt, "Find in files");
        let key = |rt: &mut Runtime<State>, key| {
            rt.key(rune::KeyEvent {
                key,
                mods: rune::Mods::default(),
            });
            rt.frame(0.);
        };
        key(&mut rt, rune::Key::Text("needle".into()));
        settle(&mut rt, &root)?;
        assert!(rt.find("editor-match-0").is_none());
        key(&mut rt, rune::Key::Enter);
        for _ in 0..200 {
            settle(&mut rt, &root)?;
            if rt.find("editor-match-0").is_some() {
                break;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        assert!(rt.find("editor-match-499").is_none());
        key(&mut rt, rune::Key::Up);
        rt.settle_all();
        assert!(rt.find("editor-match-499").is_some());
        assert!(rt.find("editor-match-0").is_none());
        key(&mut rt, rune::Key::Enter);
        assert_eq!(rt.state.home.editor.line, Some(649));
        assert!(rt.state.home.editor.opened_match(649));
        settle(&mut rt, &root)?;
        key(&mut rt, rune::Key::Down);
        rt.settle_all();
        assert!(rt.find("editor-match-0").is_some());
        press(&mut rt, "editor-match-0");
        assert_eq!(rt.state.home.editor.line, Some(150));
        assert!(!rt.state.home.editor.opened_match(649));
        assert!(rt.state.home.editor.opened_match(150));
        settle(&mut rt, &root)?;
        assert_eq!(
            rt.state.home.editor.selected_path(),
            Some(Path::new("src/lib.rs"))
        );
        press(&mut rt, "editor-search-input");
        key(&mut rt, rune::Key::Text("x".into()));
        assert!(rt.find("editor-match-0").is_none());
        key(&mut rt, rune::Key::Enter);
        press(&mut rt, "Back to files");
        settle(&mut rt, &root)?;
        assert!(rt.find("editor-search-input").is_none());
        press(&mut rt, "Find in files");
        key(&mut rt, rune::Key::Escape);
        assert!(rt.find("editor-search-input").is_none());
        assert!(rt.find("Find in files").is_some());
        Ok(())
    })();
    fs::remove_dir_all(root)?;
    result
}

mod tab_strip;
mod writing;

#[test]
fn disconnected_editor_never_falls_back_to_the_same_local_path(
) -> Result<(), Box<dyn std::error::Error>> {
    let dir = crate::features::palette::TestProject::new("remote-editor", &["local.rs"])?;
    let relative = Path::new("local.rs");
    let remote = |destination: &str| -> Result<_, krad_domain::SshDestinationError> {
        Ok(krad_host::HostLink::new(
            &krad_domain::Host::Ssh {
                destination: destination.parse()?,
            },
            &krad_host::HostContext::default(),
        ))
    };
    let first = remote("first.invalid")?;
    let second = remote("second.invalid")?;
    assert!(!first.is_ready());
    assert!(files::list_on(&first, &dir.0, Path::new(""), 0).is_err());
    assert!(files::read_on(&first, &dir.0, relative).is_err());
    let mut editor = Model::default();
    editor.set_remote(Some(&first));
    editor.root = dir.0.clone();
    editor.tabs.push(tab("remote.rs"));
    editor.selected = Some(0);
    editor.set_remote(Some(&first));
    assert_eq!(editor.selected_path(), Some(Path::new("remote.rs")));
    editor.set_remote(Some(&second));
    assert!(editor.selected_path().is_none());
    assert!(editor.project_root().as_os_str().is_empty());
    editor.set_remote(None);
    assert!(files::read_on(&editor.link(), &dir.0, relative).is_ok());
    Ok(())
}

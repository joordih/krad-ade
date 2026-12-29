use super::*;

#[test]
fn utilities_drawer_and_embedded_chat_work_in_view_full() {
    let mut state = State::default();
    let m = &mut state.home.editor;
    m.root = PathBuf::from("/workspace/krad-ade");
    m.git_branch = Some("runtime-split".into());
    m.git_totals = LineCount {
        added: 412,
        removed: 188,
    };
    m.git_statuses = HashMap::from([
        (PathBuf::from("bus.rs"), PatchStatus::Added),
        (PathBuf::from("session.rs"), PatchStatus::Modified),
        (PathBuf::from("old.rs"), PatchStatus::Deleted),
    ]);
    m.tree = vec![
        Node {
            path: PathBuf::from("src"),
            kind: Kind::Closed,
            depth: 0,
        },
        Node {
            path: PathBuf::from("bus.rs"),
            kind: Kind::File,
            depth: 0,
        },
    ];
    m.tabs = vec![tab("bus.rs")];
    m.selected = Some(0);
    m.source = Load::Ready(highlight_lines(Path::new("bus.rs"), "pub fn main() {}\n").into());
    m.chat_subtitle = Some("Claude Code · Opus".into());
    m.problems = vec![Problem {
        severity: ProblemSeverity::Warning,
        message: "unused result".into(),
        path: Some(PathBuf::from("session.rs")),
        line: Some(18),
    }];

    let mut rt = Runtime::new(
        state,
        |s, _| {
            let term = el().key("live-pty-terminal").grow(1.);
            let chat = label("Live chat stream", 13., 0xfa_fa_fa).key("live-chat-el");
            let activity = vec!["cargo check finished".to_owned()];
            view_full(
                &s.home.editor,
                &s.home.drafts,
                Some(term.into()),
                Some(chat),
                &activity,
                (1440., 900.),
                None,
            )
        },
        (1440., 900.),
        Env {
            system_dark: true,
            scale: 1.,
        },
    );
    rt.set_strict_keys(true);
    rt.frame(0.);

    assert!(rt.find("editor-git-totals").is_some());
    assert!(rt.find("live-pty-terminal").is_some());
    assert!(rt.find("live-chat-el").is_some());
    assert!(rt.find("editor-chat").is_some());

    assert!(rt.find("editor-utilities-toggle").is_none());
    for (key, panel, dx, dy, axis) in [
        ("Resize project files", "project-files", 40., 0., 2),
        ("Resize editor chat", "editor-chat", -40., 0., 2),
        ("Resize terminal", "editor-utilities", 0., -40., 3),
    ] {
        let span = |rt: &Runtime<State>| rt.presented(panel).map_or(f32::NAN, |(b, _)| b[axis]);
        let before = span(&rt);
        let (x, y) = rt.find(key).unwrap_or_default();
        rt.pointer_move(x, y);
        rt.pointer_down(x, y);
        rt.frame(0.);
        rt.pointer_move(x + dx, y + dy);
        rt.frame(0.);
        rt.pointer_up(x + dx, y + dy);
        rt.frame(0.);
        assert!(
            (span(&rt) - before - 40.).abs() < 1.,
            "{key}: {before} to {}",
            span(&rt)
        );
    }

    press(&mut rt, "editor-util-problems");
    assert!(rt.find("live-pty-terminal").is_none());
    assert!(rt.find("project-files").is_some());
    assert_eq!(rt.state.home.editor.utility_tab, UtilityTab::Problems);
    assert!(rt.find("editor-problem-0").is_some());

    press(&mut rt, "editor-problem-0");
    assert_eq!(
        rt.state.home.editor.selected_path(),
        Some(Path::new("session.rs"))
    );

    press(&mut rt, "editor-util-activity");
    assert_eq!(rt.state.home.editor.utility_tab, UtilityTab::Activity);
    assert!(rt.find("editor-activity-0").is_some());
}

#[test]
fn normal_view_has_no_sample_chat_or_terminal_and_keeps_the_draft_in_read_only() {
    let mut state = State::default();
    let root = PathBuf::from("/workspace/krad-ade");
    state.home.editor.root.clone_from(&root);
    state.home.editor.tabs = vec![Tab {
        path: PathBuf::from("Cargo.toml"),
        preview: true,
    }];
    state.home.editor.selected = Some(0);
    state.home.editor.source = Load::Ready(
        highlight_lines(Path::new("Cargo.toml"), "[package]\nname = \"krad\"\n").into(),
    );
    state
        .home
        .drafts
        .scope(Some(("local".into(), root.clone())), true);
    state.home.drafts.edit(Path::new("Cargo.toml"));
    state.home.drafts.scope(Some(("local".into(), root)), false);

    let mut rt = runtime(state);

    assert!(rt.find("editor-chat").is_none());
    assert!(rt.find("editor-util-body-terminal").is_some());
    assert!(rt.find("editor-tab-dirty-0").is_some());
    assert!(rt.find("editor-draft-frame").is_some());
    press(&mut rt, "editor-tab-close-0");
    assert!(rt.state.home.editor.tabs.is_empty());
    assert!(rt
        .state
        .home
        .drafts
        .editor(Path::new("Cargo.toml"))
        .is_some());
    rt.update(|s, _| {
        let State { home, .. } = s;
        home.editor
            .preview_file(PathBuf::from("Cargo.toml"), &home.drafts);
    });
    rt.frame(0.);
    assert!(rt.find("editor-draft-frame").is_some());
}

#[test]
fn read_git_head_resolves_branch_and_worktree() -> io::Result<()> {
    let root = temp_dir("git-head")?;
    let result = (|| -> io::Result<()> {
        let regular = root.join("regular");
        fs::create_dir_all(regular.join(".git"))?;
        fs::write(regular.join(".git/HEAD"), "ref: refs/heads/runtime-split\n")?;
        assert_eq!(read_git_head(&regular).as_deref(), Some("runtime-split"));

        let worktree = root.join("worktree");
        let gitdir = root.join("actual-gitdir");
        fs::create_dir_all(&worktree)?;
        fs::create_dir_all(&gitdir)?;
        fs::write(
            worktree.join(".git"),
            format!("gitdir: {}\n", gitdir.display()),
        )?;
        fs::write(gitdir.join("HEAD"), "ref: refs/heads/feature/editor\n")?;
        assert_eq!(read_git_head(&worktree).as_deref(), Some("feature/editor"));

        fs::write(gitdir.join("HEAD"), "deadbeef1234567890abcdef\n")?;
        assert_eq!(read_git_head(&worktree).as_deref(), Some("deadbeef"));
        Ok(())
    })();
    fs::remove_dir_all(root)?;
    result
}

const REPO: &str = "/work/krad";

fn change(path: &str, kind: krad_domain::ChangeKind) -> krad_domain::FileChange {
    krad_domain::FileChange {
        path: PathBuf::from(path),
        kind,
        origin: None,
    }
}

fn project_git() -> Arc<krad_domain::GroupGit> {
    use krad_domain::ChangeKind::{Deleted, Modified, Untracked};
    let count = |added, removed| LineCount { added, removed };
    Arc::new(krad_domain::GroupGit {
        repo_root: PathBuf::from(REPO),
        status: krad_domain::GitStatus {
            branch: Some("main".into()),
            changes: vec![
                change("app/src/lib.rs", Modified),
                change("app/new.rs", Untracked),
                change("docs/old.md", Deleted),
            ],
            ..krad_domain::GitStatus::default()
        },
        lines: HashMap::from([
            (PathBuf::from("app/src/lib.rs"), count(3, 1)),
            (PathBuf::from("docs/old.md"), count(0, 9)),
        ]),
        worktrees: Vec::new(),
        refs: krad_domain::Refs::default(),
    })
}

#[test]
fn project_git_fills_the_branch_totals_and_statuses_of_its_folder() {
    let mut model = Model::default();
    let git = project_git();
    assert!(model.show_git(Path::new(REPO), Some(&git)));
    assert_eq!(model.git_branch.as_deref(), Some("main"));
    assert_eq!(
        model.git_totals,
        LineCount {
            added: 3,
            removed: 10
        }
    );
    assert_eq!(model.git_statuses.len(), 3);
    assert!(!model.show_git(Path::new(REPO), Some(&git)));
    let folder = Path::new(REPO).join("app");
    assert!(model.show_git(&folder, Some(&git)));
    assert_eq!(
        model.git_totals,
        LineCount {
            added: 3,
            removed: 1
        }
    );
    assert_eq!(
        model.git_statuses,
        HashMap::from([
            (PathBuf::from("src/lib.rs"), PatchStatus::Modified),
            (PathBuf::from("new.rs"), PatchStatus::Added),
        ])
    );
}

#[test]
fn without_a_read_the_editor_shows_no_git_marks() {
    let mut model = Model::default();
    assert!(!model.show_git(Path::new(REPO), None));
    model.show_git(Path::new(REPO), Some(&project_git()));
    assert!(model.show_git(Path::new(REPO), None));
    assert_eq!(model.git_branch, None);
    assert_eq!(model.git_totals, LineCount::default());
    assert!(model.git_statuses.is_empty());
    assert!(model.show_git(Path::new("/elsewhere"), Some(&project_git())));
    assert_eq!(model.git_branch.as_deref(), Some("main"));
    assert!(model.git_statuses.is_empty());
}

#[test]
fn the_header_shows_project_totals_and_the_tree_marks_changed_files() -> io::Result<()> {
    let root = temp_dir("git")?;
    let result = (|| -> io::Result<()> {
        fs::create_dir_all(root.join("app/src"))?;
        fs::write(root.join("app/new.rs"), "")?;
        let mut rt = runtime(State::default());
        settle(&mut rt, &root)?;
        assert!(rt.find("editor-git-totals").is_none());
        let git = Arc::new(krad_domain::GroupGit {
            repo_root: root.clone(),
            ..(*project_git()).clone()
        });
        let shown = root.clone();
        rt.update(move |s, _| {
            s.home.editor.show_git(&shown, Some(&git));
        });
        rt.frame(1. / 60.);
        assert!(rt.find("editor-git-totals").is_some());
        assert_eq!(
            rt.state
                .home
                .editor
                .git_statuses
                .get(Path::new("app/new.rs")),
            Some(&PatchStatus::Added)
        );
        Ok(())
    })();
    let _ = fs::remove_dir_all(&root);
    result
}

#[test]
fn gutter_fits_the_last_line_at_each_font_size() -> Result<(), &'static str> {
    for scale in [1., 2.] {
        for count in [9_999, 10_000, 100_000] {
            let mut rt = Runtime::new(
                (State::default(), count),
                |(s, count), _| {
                    let m = &s.home.editor;
                    let width = code::gutter_width(m, *count);
                    rune::row().child(el().key("margin").size(width, 1.)).child(
                        rune::text(count.to_string())
                            .key("sample")
                            .font(m.code_style()),
                    )
                },
                (720., 400.),
                Env {
                    system_dark: true,
                    scale,
                },
            );
            rt.add_static_font(include_bytes!(
                "../../../../../assets/fonts/IBMPlexMono-Regular.ttf"
            ));
            rt.set_font_families("IBM Plex Mono", "IBM Plex Mono");
            for size in [8, 13, 26, 32] {
                rt.update(|(s, _), _| {
                    s.home.editor.font_size = Some(krad_domain::FontSize::new(size));
                });
                rt.frame(0.);
                let ([_, _, margin, _], _) = rt.presented("margin").ok_or("missing margin")?;
                let ([_, _, width, _], _) = rt.presented("sample").ok_or("missing number")?;
                assert!(
                    margin >= 56. && margin >= width + 25.5,
                    "{scale}x {size}pt {count}: {margin} for {width}"
                );
            }
        }
    }
    Ok(())
}

#[test]
fn preview_selection_excludes_the_gutter() -> Result<(), &'static str> {
    let mut state = State::default();
    let m = &mut state.home.editor;
    m.tabs = vec![tab("sample.rs")];
    m.selected = Some(0);
    m.source = Load::Ready(
        highlight::highlight_lines(std::path::Path::new("sample.rs"), "alpha\nbeta").into(),
    );
    let mut rt = runtime(state);
    rt.frame(0.);
    let ([x, y, _, _], _) = rt.presented("source").ok_or("missing source")?;
    let height = rt.state.home.editor.line_height();
    rt.pointer_down(x + 56.1, y + height * 0.5);
    rt.pointer_move(x + 160., y + height * 1.5);
    rt.pointer_up(x + 160., y + height * 1.5);
    rt.frame(0.02);
    assert_eq!(rt.selected_text().as_deref(), Some("alpha\nbeta"));
    Ok(())
}

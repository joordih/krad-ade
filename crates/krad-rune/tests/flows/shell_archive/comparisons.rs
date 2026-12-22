use super::*;
use krad_domain::{review::CommitSha, FileView};
use std::process::Command;

fn wait_for_diff(rt: &mut Runtime<State>) {
    let start = Instant::now();
    while rt.find("session-pinned-lines").is_none() {
        rt.update(|s, tx| {
            s.home.poll_detail(tx);
        });
        rt.frame(FRAME);
        assert!(
            start.elapsed() < Duration::from_secs(5),
            "missing comparison"
        );
        std::thread::sleep(Duration::from_millis(5));
    }
}

#[test]
fn same_file_in_working_tree_and_commit_opens_distinct_diffs() -> Result {
    let project = crate::features::palette::TestProject::new("archive-comparison", &["main.rs"])?;
    let git = |args: &[&str]| -> std::io::Result<String> {
        let out = Command::new("git")
            .current_dir(&project.0)
            .args(args)
            .output()?;
        assert!(out.status.success(), "{args:?}");
        Ok(String::from_utf8_lossy(&out.stdout).trim().to_owned())
    };
    git(&["init", "-q"])?;
    git(&["add", "main.rs"])?;
    git(&[
        "-c",
        "user.name=Rune",
        "-c",
        "user.email=rune@example.invalid",
        "-c",
        "commit.gpgsign=false",
        "commit",
        "-qm",
        "initial",
    ])?;
    let revision = CommitSha(git(&["rev-parse", "HEAD"])?);
    let mut env = workspace();
    env.groups[0].root = project.0.clone();
    let session = &mut env.archive.sessions[0];
    session.chats.clear();
    for view in [FileView::Changes, FileView::Commit(revision)] {
        let mut file = pinned("main.rs");
        file.view = view;
        session.files.push(file);
    }
    std::fs::write(project.0.join("main.rs"), "fn start() {}\n")?;
    let mut rt = scene(env.clone(), Bridge::for_project(env)?);
    wait(&mut rt);
    open(&mut rt);
    key(&mut rt, Key::Enter);
    wait(&mut rt);
    assert_eq!(rt.state.home.archive.error(), None);
    wait_for_diff(&mut rt);
    assert!(rt.find("session-diff-line-1").is_some());
    assert!(rt.find("Edit").is_none());
    crate::test_support::press_tab(&mut rt, 1);
    wait_for_diff(&mut rt);
    assert!(rt.find("session-diff-line-0").is_some());
    assert!(rt.find("session-diff-line-1").is_none());
    assert!(rt.find("pinned-revision").is_some());
    assert_eq!(git(&["status", "--short"])?, "M main.rs");
    Ok(())
}

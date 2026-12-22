use super::*;
use crate::session_changes::{session_diff, snapshot_tree};
use std::process::Command;

type TestResult = Result<(), Box<dyn std::error::Error>>;

fn git(dir: &Path, args: &[&str]) -> TestResult {
    let status = Command::new("git")
        .args(["-c", "user.name=t", "-c", "user.email=t@t", "-C"])
        .arg(dir)
        .args(args)
        .status()?;
    if status.success() {
        Ok(())
    } else {
        Err(format!("git {args:?} failed").into())
    }
}

fn fresh_repo(name: &str) -> Result<PathBuf, Box<dyn std::error::Error>> {
    let dir = std::env::temp_dir().join(format!("krad-repo-{name}-{}", std::process::id()));
    if dir.exists() {
        std::fs::remove_dir_all(&dir)?;
    }
    std::fs::create_dir_all(&dir)?;
    git(&dir, &["init", "--quiet"])?;
    Ok(dir)
}

fn statuses(index: &SessionIndex) -> Vec<(String, PatchStatus)> {
    index
        .files
        .iter()
        .map(|file| (file.path.to_string_lossy().into_owned(), file.status))
        .collect()
}

#[test]
fn the_index_lists_session_changes_and_each_file_matches_the_full_diff() -> TestResult {
    let dir = fresh_repo("session-index")?;
    std::fs::write(dir.join("kept.txt"), "one\ntwo\n")?;
    std::fs::write(dir.join("gone.txt"), "bye\n")?;
    std::fs::write(dir.join(".gitignore"), "build/\n")?;
    git(&dir, &["add", "."])?;
    git(&dir, &["commit", "--quiet", "-m", "start"])?;
    std::fs::write(dir.join("scratch.txt"), "draft\n")?;
    std::fs::write(dir.join("idle.txt"), "same\n")?;
    let host = HostLink::Local;
    let baseline = snapshot_tree(&host, &dir)?;
    std::fs::write(dir.join("kept.txt"), "one\nTWO\nthree\n")?;
    std::fs::remove_file(dir.join("gone.txt"))?;
    std::fs::write(dir.join("scratch.txt"), "draft\nmore\n")?;
    std::fs::write(dir.join("fresh file.txt"), "a\nb")?;
    std::fs::create_dir_all(dir.join("build"))?;
    std::fs::write(dir.join("build/out.txt"), "ignored\n")?;
    let index_file = dir.join(".git/index");
    let index_before = std::fs::read(&index_file)?;

    let index = session_index(&host, &dir, Some(&baseline))?;

    assert_eq!(
        statuses(&index),
        [
            ("fresh file.txt".to_owned(), PatchStatus::Added),
            ("gone.txt".to_owned(), PatchStatus::Deleted),
            ("kept.txt".to_owned(), PatchStatus::Modified),
            ("scratch.txt".to_owned(), PatchStatus::Modified),
        ]
    );
    assert!(index.files.iter().all(|file| file.hunks().is_empty()));
    assert_eq!(
        index.total,
        LineCount {
            added: 5,
            removed: 2
        }
    );
    let full = session_diff(&host, &dir, &baseline)?;
    for listed in &index.files {
        let one = session_file(&host, &index, &listed.path)?;
        let expected = full
            .files
            .iter()
            .find(|file| file.path == listed.path)
            .ok_or("missing from the full diff")?;
        assert_eq!(one.status, expected.status);
        assert_eq!(one.hunks(), expected.hunks());
        assert_eq!(one.line_count(), expected.line_count());
        assert_eq!(one.new_id, expected.new_id);
    }
    assert_eq!(std::fs::read(&index_file)?, index_before);
    assert!(std::fs::read_dir(dir.join(".git"))?
        .filter_map(Result::ok)
        .all(|entry| !entry.file_name().to_string_lossy().contains("krad-session")));
    std::fs::remove_dir_all(&dir)?;
    Ok(())
}

#[test]
fn without_a_baseline_the_index_holds_the_working_changes() -> TestResult {
    let dir = fresh_repo("session-index-working")?;
    let host = HostLink::Local;
    std::fs::write(dir.join("first.txt"), "x\n")?;
    let unborn = session_index(&host, &dir, None)?;
    assert_eq!(
        statuses(&unborn),
        [("first.txt".to_owned(), PatchStatus::Added)]
    );
    git(&dir, &["add", "."])?;
    git(&dir, &["commit", "--quiet", "-m", "start"])?;
    std::fs::write(dir.join("first.txt"), "y\n")?;
    let index = session_index(&host, &dir, None)?;
    assert_eq!(
        statuses(&index),
        [("first.txt".to_owned(), PatchStatus::Modified)]
    );
    assert_eq!(
        index.total,
        LineCount {
            added: 1,
            removed: 1
        }
    );
    let file = session_file(&host, &index, Path::new("first.txt"))?;
    assert_eq!(file.hunks().len(), 1);
    std::fs::remove_dir_all(&dir)?;
    Ok(())
}

#[test]
fn a_file_outside_the_repository_is_refused() -> TestResult {
    let dir = fresh_repo("session-index-outside")?;
    let host = HostLink::Local;
    let index = session_index(&host, &dir, None)?;
    for path in ["../secret", "/etc/hosts", ""] {
        assert!(matches!(
            session_file(&host, &index, Path::new(path)),
            Err(RepoError::OutsideRepository(_))
        ));
    }
    std::fs::remove_dir_all(&dir)?;
    Ok(())
}

#[test]
fn paths_only_defers_contents_and_survives_moving_the_list() -> TestResult {
    let dir = fresh_repo("lazy-session-index")?;
    let host = HostLink::Local;
    let first = Path::new("one.txt");
    let other = Path::new("two.txt");
    std::fs::write(dir.join(first), "initial\n")?;
    git(&dir, &["add", "."])?;
    git(&dir, &["commit", "--quiet", "-m", "init"])?;
    std::fs::write(dir.join(first), "changed\n")?;
    std::fs::write(dir.join(other), "new\n")?;
    let mut index = SessionIndex::paths_only(&host, &dir, None)?;
    let files = std::mem::take(&mut index.files);
    assert_eq!(files.len(), 2);
    assert_eq!(index.total, LineCount::default());
    assert!(files.iter().all(|f| f.hunks().is_empty()));
    std::fs::write(dir.join(other), "read\non\ndemand\n")?;
    assert_eq!(session_file(&host, &index, first)?.line_count().removed, 1);
    assert_eq!(session_file(&host, &index, other)?.line_count().added, 3);
    std::fs::remove_dir_all(dir)?;
    Ok(())
}

#[test]
fn pinned_comparisons_select_one_literal_file_in_a_subfolder() -> TestResult {
    let dir = fresh_repo("pinned-comparison")?;
    let root = dir.join("src");
    std::fs::create_dir(&root)?;
    let path = Path::new("[a].rs");
    let file = root.join(path);
    let host = HostLink::Local;
    std::fs::write(&file, "first\n")?;
    std::fs::write(root.join("a.rs"), "other\n")?;
    let read = |commit| pinned_patch(&host, &root, path, commit);
    assert_eq!(read(None)?.ok_or("untracked")?.line_count().added, 1);
    git(&dir, &["add", "."])?;
    git(&dir, &["commit", "--quiet", "-m", "first"])?;
    assert_eq!(read(None)?, None);
    let head = Command::new("git")
        .arg("-C")
        .arg(&dir)
        .args(["rev-parse", "HEAD"])
        .output()?;
    let id = String::from_utf8(head.stdout)?
        .trim()
        .parse::<GitObjectId>()?;
    std::fs::write(&file, "second\nthird\n")?;
    let changed = read(None)?.ok_or("working tree")?;
    assert_eq!(
        changed.line_count(),
        LineCount {
            added: 2,
            removed: 1
        }
    );
    let first = read(Some(&id))?.ok_or("commit")?;
    assert_eq!(
        first.line_count(),
        LineCount {
            added: 1,
            removed: 0
        }
    );
    assert_eq!(first.path, path);
    assert!(pinned_patch(&host, &root, Path::new("../a.rs"), None).is_err());
    std::fs::remove_dir_all(dir)?;
    Ok(())
}

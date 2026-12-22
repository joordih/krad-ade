use super::*;
use krad_domain::{ChangedLines, DiffSummary};

fn wait_for_file(flow: &mut Flow, file: &str) -> TestResult {
    let deadline = Instant::now() + WAIT;
    loop {
        flow.rt.update(|s, tx| {
            s.home.variants.poll_diff(tx);
        });
        flow.step()?;
        if flow.rt.find("session-diff-line-0").is_some() {
            let changes = &flow
                .model()
                .diff
                .as_ref()
                .ok_or("no diff")?
                .comparison
                .changes;
            assert_eq!(changes.count(), Some(2));
            assert_eq!(changes.selected_path(), Some(Path::new(file)));
            return Ok(());
        }
        if Instant::now() > deadline {
            return Err("file was not loaded".into());
        }
        std::thread::sleep(POLL);
    }
}

#[test]
fn variant_files_include_commits_and_working_changes_and_open_the_requested_path() -> TestResult {
    let scratch = Scratch::new("comparison")?;
    let mut data = repository(&scratch)?;
    let root = scratch.worktree(2);
    let extra = "another.txt";
    std::fs::write(root.join(extra), "committed")?;
    git(&root, &["add", extra])?;
    git(&root, &["commit", "-qm", "branch change"])?;
    let attempt = data
        .variant_runs
        .run_mut(VariantRunId(1))
        .and_then(|run| run.variant_mut(VariantId(2)))
        .ok_or("no attempt")?;
    attempt.diff = Some(DiffSummary::new(vec![ChangedLines {
        path: TRACKED.into(),
        added: 1,
        removed: 1,
    }]));
    std::fs::create_dir_all(scratch.profile())?;
    let mut flow = Flow::start(
        RuntimeState {
            environments: vec![data],
            ..RuntimeState::default()
        },
        &scratch.profile(),
    )?;
    press(&mut flow.rt, "variant-file-B-0");
    let model = &mut flow.rt.state.home.variants;
    let target = model.take_open().ok_or("no request")?;
    assert_eq!(target.root, root);
    SHOWN.with_borrow(|env| -> TestResult {
        assert!(!model.enter_worktree(env.as_ref().ok_or("no environment")?, &target));
        Ok(())
    })?;
    wait_for_file(&mut flow, TRACKED)?;
    press(&mut flow.rt, "session-diff-file-0");
    wait_for_file(&mut flow, extra)?;
    press(&mut flow.rt, "variant-back");
    assert!(flow.model().diff.is_none());
    assert!(flow.rt.find("diff-B").is_some());
    assert_eq!(read(&root.join(TRACKED))?, WINNER_TEXT);
    Ok(())
}

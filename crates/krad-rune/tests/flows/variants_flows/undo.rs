use super::*;

fn apply(flow: &mut Flow, scratch: &Scratch) -> TestResult {
    press(&mut flow.rt, "keep-B");
    press(&mut flow.rt, "confirm-pick");
    flow.until(|m| m.busy.is_none())?;
    assert_eq!(read(&scratch.base().join(TRACKED))?, WINNER_TEXT);
    assert!(flow.rt.find("undo").is_some());
    Ok(())
}

#[test]
fn undo_after_reopening_restores_all_attempts_and_persists_the_reversal() -> TestResult {
    let scratch = Scratch::new("reopen-undo")?;
    save_winner(&scratch)?;
    undo_winner(&scratch)?;
    pick_again(&scratch)
}
fn save_winner(scratch: &Scratch) -> TestResult {
    let mut flow = begin(scratch)?;
    apply(&mut flow, scratch)?;
    press(&mut flow.rt, "cleanup");
    press(&mut flow.rt, "cancel-cleanup");
    assert_eq!(flow.saved()?.groups.len(), 5);
    Ok(())
}
fn undo_winner(scratch: &Scratch) -> TestResult {
    let restored = open_layout_in(&scratch.profile()).layout.state;
    let mut flow = Flow::start(restored, &scratch.profile())?;
    press(&mut flow.rt, "undo");
    flow.until(|m| m.busy.is_none())?;
    assert_eq!(read(&scratch.base().join(TRACKED))?, FIRST_TEXT);
    let run = flow.mirrored().ok_or("lost the run")?;
    assert!(run.decision.is_none() && run.recovery.is_none());
    assert!(run
        .variants
        .iter()
        .all(|v| v.status == VariantStatus::Finished));
    for id in 1..=ATTEMPTS {
        let text = if VariantId(id) == WINNER {
            WINNER_TEXT
        } else {
            LOSER_TEXT
        };
        assert_eq!(read(&scratch.worktree(id).join(TRACKED))?, text);
        assert!(flow.rt.find(&format!("attempt-{id}")).is_some());
    }
    flow.client.handle().settle().wait_timeout(WAIT)?;
    Ok(())
}
fn pick_again(scratch: &Scratch) -> TestResult {
    let state = open_layout_in(&scratch.profile()).layout.state;
    let mut reopened = Flow::start(state, &scratch.profile())?;
    assert!(reopened.mirrored().is_some_and(|r| r.decision.is_none()));
    press(&mut reopened.rt, "keep-A");
    press(&mut reopened.rt, "confirm-pick");
    reopened.until(|m| m.busy.is_none())?;
    assert_eq!(read(&scratch.base().join(TRACKED))?, LOSER_TEXT);
    Ok(())
}

#[test]
fn later_edits_block_undo_without_discarding_the_recovery() -> TestResult {
    let scratch = Scratch::new("dirty-undo")?;
    let mut flow = begin(&scratch)?;
    apply(&mut flow, &scratch)?;
    let file = scratch.base().join(TRACKED);
    std::fs::write(&file, STRAY_TEXT)?;
    press(&mut flow.rt, "undo");
    flow.until(|m| m.busy.is_none())?;
    assert!(flow.rt.find("toast-failed").is_some());
    assert_eq!(read(&file)?, STRAY_TEXT);
    assert!(flow
        .mirrored()
        .is_some_and(|r| r.decision.is_some() && r.recovery.is_some()));
    press(&mut flow.rt, "dismiss-notice");
    std::fs::write(&file, WINNER_TEXT)?;
    press(&mut flow.rt, "undo");
    flow.until(|m| m.busy.is_none())?;
    assert_eq!(read(&file)?, FIRST_TEXT);
    Ok(())
}

#[test]
fn missing_attempt_blocks_undo_until_the_folder_returns() -> TestResult {
    let scratch = Scratch::new("missing-undo")?;
    let mut flow = begin(&scratch)?;
    apply(&mut flow, &scratch)?;
    let attempt = scratch.worktree(1);
    let moved = attempt.with_extension("moved");
    std::fs::rename(&attempt, &moved)?;
    press(&mut flow.rt, "undo");
    flow.until(|m| m.busy.is_none())?;
    assert!(flow.rt.find("toast-failed").is_some());
    assert_eq!(read(&scratch.base().join(TRACKED))?, WINNER_TEXT);
    assert!(flow.mirrored().is_some_and(|r| r.recovery.is_some()));
    std::fs::rename(moved, attempt)?;
    press(&mut flow.rt, "dismiss-notice");
    press(&mut flow.rt, "undo");
    flow.until(|m| m.busy.is_none())?;
    assert_eq!(read(&scratch.base().join(TRACKED))?, FIRST_TEXT);
    Ok(())
}

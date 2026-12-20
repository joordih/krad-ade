use super::*;

const LEVELS: [Effort; 3] = [Effort::Low, Effort::High, Effort::Max];

fn chat() -> TerminalId {
    TerminalId(7)
}

#[test]
fn keys_step_close_and_open_the_help() {
    let mut state = PopoverState::new(chat());
    assert_eq!(
        state.press("right", &LEVELS, Some(Effort::Low)),
        PopoverMove::Choose(Effort::High)
    );
    assert_eq!(
        state.press("end", &LEVELS, Some(Effort::Max)),
        PopoverMove::Ignore
    );
    assert_eq!(
        state.press("home", &LEVELS, Some(Effort::Max)),
        PopoverMove::Choose(Effort::Low)
    );
    assert_eq!(state.press("x", &LEVELS, None), PopoverMove::Ignore);
    assert_eq!(state.press("?", &LEVELS, None), PopoverMove::Redraw);
    assert!(state.help);
    assert_eq!(state.press("?", &LEVELS, None), PopoverMove::Redraw);
    assert!(!state.help);
    assert_eq!(state.press("escape", &LEVELS, None), PopoverMove::Close);
}

#[test]
fn dragging_follows_the_pointer_and_snaps_to_the_nearest_level_while_held() {
    let mut state = PopoverState::new(chat());
    assert_eq!(
        state.drag_to(0.6, &LEVELS, Some(Effort::Low)),
        PopoverMove::Ignore
    );
    assert_eq!(
        state.grab(0.1, &LEVELS, Some(Effort::Low)),
        PopoverMove::Redraw
    );
    assert_eq!(state.drag, Some(0.1));
    assert_eq!(
        state.drag_to(0.6, &LEVELS, Some(Effort::Low)),
        PopoverMove::Choose(Effort::High)
    );
    assert_eq!(state.drag, Some(0.6));
    assert_eq!(
        state.drag_to(0.6, &LEVELS, Some(Effort::High)),
        PopoverMove::Redraw
    );
    assert_eq!(
        state.drag_to(0.62, &LEVELS, Some(Effort::High)),
        PopoverMove::Redraw
    );
    assert_eq!(
        state.drag_to(0.9, &LEVELS, Some(Effort::High)),
        PopoverMove::Choose(Effort::Max)
    );
    assert!(state.release());
    assert_eq!(state.drag, None);
    assert_eq!(state.settle, Some(0.9));
    assert!(!state.release());
    assert_eq!(
        state.drag_to(0.2, &LEVELS, Some(Effort::Max)),
        PopoverMove::Ignore
    );
}

#[test]
fn a_grab_inside_the_current_level_still_moves_the_thumb_and_settles_back() {
    let mut state = PopoverState::new(chat());
    assert_eq!(
        state.grab(0.05, &LEVELS, Some(Effort::Low)),
        PopoverMove::Redraw
    );
    assert_eq!(state.drag, Some(0.05));
    assert!(state.release());
    assert_eq!(state.settle, Some(0.05));
}

#[test]
fn every_applied_move_counts_a_revision_so_the_level_fade_replays() {
    let mut state = PopoverState::new(chat());
    assert_eq!(state.revision, 0);
    assert_eq!(
        state.press("right", &LEVELS, Some(Effort::Low)),
        PopoverMove::Choose(Effort::High)
    );
    assert_eq!(state.revision, 1);
    assert_eq!(
        state.press("right", &LEVELS, Some(Effort::Max)),
        PopoverMove::Ignore
    );
    assert_eq!(state.revision, 1);
    assert_eq!(
        state.grab(1.0, &LEVELS, Some(Effort::Low)),
        PopoverMove::Choose(Effort::Max)
    );
    assert_eq!(state.revision, 2);
    assert_eq!(
        state.drag_to(0.5, &LEVELS, Some(Effort::Max)),
        PopoverMove::Choose(Effort::High)
    );
    assert_eq!(state.revision, 3);
    assert_eq!(
        state.drag_to(0.5, &LEVELS, Some(Effort::High)),
        PopoverMove::Redraw
    );
    assert_eq!(state.revision, 3);
}

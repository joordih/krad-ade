use super::*;

const NUDGE: f32 = STEP_TRAVEL / 2.;

#[test]
fn one_wheel_notch_is_one_step_in_its_direction() {
    let mut wheel = Wheel::default();
    let notch = |ticks| travelled(Some(ticks), 0.);
    assert_eq!(
        wheel.moved(GesturePhase::Moved, notch(1.)),
        Some(ScaleStep::Bigger)
    );
    assert_eq!(
        wheel.moved(GesturePhase::Moved, notch(-1.)),
        Some(ScaleStep::Smaller)
    );
}

#[test]
fn small_scrolls_add_up_to_a_step_and_start_over() {
    let mut wheel = Wheel::default();
    assert_eq!(wheel.moved(GesturePhase::Began, NUDGE), None);
    assert_eq!(
        wheel.moved(GesturePhase::Moved, NUDGE),
        Some(ScaleStep::Bigger)
    );
    assert_eq!(wheel.moved(GesturePhase::Moved, NUDGE), None);
}

#[test]
fn turning_back_or_a_new_gesture_forgets_the_travel() {
    let mut wheel = Wheel::default();
    assert_eq!(wheel.moved(GesturePhase::Moved, NUDGE), None);
    assert_eq!(wheel.moved(GesturePhase::Moved, -NUDGE), None);
    assert_eq!(
        wheel.moved(GesturePhase::Moved, -NUDGE),
        Some(ScaleStep::Smaller)
    );
    assert_eq!(wheel.moved(GesturePhase::Moved, NUDGE), None);
    assert_eq!(wheel.moved(GesturePhase::Began, NUDGE), None);
}

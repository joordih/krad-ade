use super::*;

const FRAME: Duration = Duration::from_millis(16);
const FRAMES_PER_MINUTE: u32 = 3_750;

fn runner() -> Runner {
    Runner::with_dice(Dice::seeded(7), Span::default())
}

fn meet(bug: Bug, act: impl Fn(&mut Runner)) -> Play {
    let mut runner = runner();
    runner.restart(Play::Playing);
    runner.until_next = f32::MAX;
    runner.obstacles.push(Obstacle {
        x: RUNNER_COL + RUNNER_W + 8.0,
        bug,
    });
    act(&mut runner);
    for _ in 0..60 {
        runner.step(FRAME);
    }
    runner.play
}

#[test]
fn the_demo_avoids_every_bug_for_three_minutes() {
    for seed in 1..6 {
        let mut runner = Runner::with_dice(Dice::seeded(seed), Span::fitting(1300., 10.));
        let mut last = 0;
        for _ in 0..FRAMES_PER_MINUTE * 3 {
            runner.step(FRAME);
            assert!(runner.points >= last, "seed {seed} was hit at {last}");
            last = runner.points;
        }
    }
}

#[test]
fn a_player_who_never_jumps_crashes_and_a_new_run_starts_from_zero() {
    let mut runner = runner();
    runner.restart(Play::Playing);
    for _ in 0..FRAMES_PER_MINUTE {
        runner.step(FRAME);
    }
    assert_eq!(runner.play, Play::Crashed);
    assert!(runner.points > 0);
    runner.restart(Play::Playing);
    assert_eq!((runner.play, runner.points), (Play::Playing, 0));
}

#[test]
fn each_flight_asks_for_a_different_answer() {
    let stay = |_: &mut Runner| {};
    let jump = |runner: &mut Runner| runner.steer(Steer::Action);
    let duck = |runner: &mut Runner| runner.steer(Steer::Turn(Heading::Down));
    for (flight, survives) in [
        (Flight::Low, [false, true, false]),
        (Flight::Middle, [false, true, true]),
        (Flight::High, [true, false, true]),
    ] {
        let bug = Bug::Flyer(flight);
        let alive = [meet(bug, stay), meet(bug, jump), meet(bug, duck)];
        assert_eq!(
            alive.map(|play| play == Play::Playing),
            survives,
            "{flight:?}"
        );
    }
}

#[test]
fn flying_bugs_wait_until_the_run_has_warmed_up() {
    let mut runner = runner();
    runner.restart(Play::Playing);
    let flies = |bug: Bug| matches!(bug, Bug::Flyer(_));
    assert!(!(0..200).any(|_| flies(runner.next_bug())));
    runner.points = FLYERS_FROM;
    assert!((0..200).any(|_| flies(runner.next_bug())));
}

#[test]
fn the_runner_jumps_only_from_the_ground_and_down_brings_it_back() {
    let mut runner = runner();
    runner.restart(Play::Playing);
    runner.steer(Steer::Action);
    runner.step(FRAME);
    assert!(runner.height > 0.0);
    runner.steer(Steer::Turn(Heading::Up));
    assert!(runner.velocity < JUMP_SPEED, "a second jump in the air");
    runner.steer(Steer::Turn(Heading::Down));
    assert!(runner.velocity <= -DIVE_SPEED);
    for _ in 0..10 {
        runner.step(FRAME);
    }
    assert!(runner.crouches());
    runner.release(Steer::Turn(Heading::Down));
    assert!(!runner.crouches());
}

#[test]
fn sprites_match_the_sizes_the_collisions_use() {
    let check = |sprite: Sprite, (width, height): (f32, f32)| {
        let rows = u8::try_from(sprite.len()).unwrap_or_default();
        assert!((f32::from(rows) * sprite::PIXEL - height).abs() < f32::EPSILON);
        for row in sprite {
            let columns = u8::try_from(row.len()).unwrap_or_default();
            assert!((f32::from(columns) * sprite::PIXEL - width).abs() < f32::EPSILON);
        }
    };
    for bug in Bug::GROUNDED.into_iter().chain(Bug::FLYING) {
        for sprite in bug.frames() {
            check(sprite, bug.size());
        }
    }
    for sprite in STRIDE.into_iter().chain([LEAP]) {
        check(sprite, (RUNNER_W, RUNNER_H));
    }
    for sprite in DUCK {
        check(sprite, (DUCK_W, DUCK_H));
    }
}

#[test]
fn the_ground_crosses_the_whole_stage_and_everything_stays_on_the_board() {
    let mut runner = runner();
    let span = Span::fitting(1300., 10.);
    runner.resize(span);
    for _ in 0..600 {
        runner.step(FRAME);
        let mut dots = Vec::new();
        runner.dots(&mut dots);
        assert!(dots.iter().all(|dot| (0.0..ROWS).contains(&dot.row)));
        for edge in [0., span.width() - 1.] {
            assert!(dots.contains(&Dot::whole(edge, GROUND_ROW, Ink::Lit)));
        }
    }
}

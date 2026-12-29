use super::*;

const FRAME: Duration = Duration::from_millis(16);
const FRAMES_PER_MINUTE: u32 = 3_750;

fn trail() -> Trail {
    Trail::with_dice(Dice::seeded(5), Span::default())
}

#[test]
fn the_demo_collects_tokens_for_a_minute() {
    let mut trail = trail();
    let mut most = 0;
    for _ in 0..FRAMES_PER_MINUTE {
        trail.step(FRAME);
        assert_eq!(trail.play, Play::Demo);
        most = most.max(trail.points);
    }
    assert!(most >= 10, "the demo collected only {most}");
}

#[test]
fn a_trail_crossing_an_edge_comes_back_through_the_opposite_one() {
    let mut trail = trail();
    trail.restart(Play::Playing);
    trail.token = Some(Cell::new(trail.width() / 2, CELLS_Y - 2));
    trail.body = VecDeque::from([Cell::new(trail.width() - 1, START_ROW)]);
    trail.advance();
    assert_eq!(trail.head(), Cell::new(0, START_ROW));
    trail.heading = Heading::Up;
    trail.body = VecDeque::from([Cell::new(3, 0)]);
    trail.advance();
    assert_eq!(trail.head(), Cell::new(3, CELLS_Y - 1));
    assert_eq!(trail.play, Play::Playing);
}

#[test]
fn a_trail_running_into_itself_ends_the_run() {
    let mut trail = trail();
    trail.restart(Play::Playing);
    trail.body = VecDeque::from([
        Cell::new(5, 5),
        Cell::new(5, 6),
        Cell::new(6, 6),
        Cell::new(6, 5),
        Cell::new(6, 4),
    ]);
    trail.heading = Heading::Right;
    trail.advance();
    assert_eq!(trail.play, Play::Crashed);
}

#[test]
fn a_token_adds_a_point_and_grows_the_trail() {
    let mut trail = trail();
    trail.restart(Play::Playing);
    trail.token = Some(trail.head().toward(Heading::Right));
    let length = trail.body.len();
    trail.advance();
    trail.advance();
    trail.advance();
    assert_eq!(trail.points, 1);
    assert_eq!(trail.body.len(), length + 2);
}

#[test]
fn a_turn_back_onto_itself_is_ignored_and_at_most_two_turns_wait() {
    let mut trail = trail();
    trail.restart(Play::Playing);
    trail.steer(Steer::Turn(Heading::Left));
    assert!(trail.turns.is_empty());
    trail.steer(Steer::Turn(Heading::Up));
    trail.steer(Steer::Turn(Heading::Left));
    trail.steer(Steer::Turn(Heading::Down));
    assert_eq!(trail.turns, [Heading::Up, Heading::Left]);
}

fn feed(trail: &mut Trail) {
    let next = trail.head().toward(trail.heading).wrapped(trail.width());
    trail.token = Some(next);
    trail.moth = None;
    trail.advance();
}

#[test]
fn tokens_bring_moths_worth_more_and_rocks_that_end_the_run() {
    let mut trail = trail();
    trail.restart(Play::Playing);
    for _ in 0..TOKENS_PER_MOTH {
        feed(&mut trail);
    }
    let points = trail.points;
    let next = trail.head().toward(Heading::Right).wrapped(trail.width());
    trail.moth = trail.moth.take().map(|moth| Moth { cell: next, ..moth });
    assert!(trail.moth.is_some());
    trail.token = None;
    trail.eat();
    assert_eq!(trail.points, points);
    trail.body.push_front(next);
    trail.eat();
    assert_eq!(trail.points, points + MOTH_POINTS);
    assert_eq!(trail.rocks, []);
    feed(&mut trail);
    assert_eq!(trail.rocks.len(), 3);
    trail.rocks[0] = trail.head().toward(Heading::Right).wrapped(trail.width());
    trail.advance();
    assert_eq!(trail.play, Play::Crashed);
}

#[test]
fn a_moth_flutters_over_free_cells_and_leaves() {
    let mut trail = trail();
    let start = Cell::new(20, 2);
    trail.moth = Some(Moth::at(start));
    trail.flutter(MOTH_HOP);
    assert_eq!(
        trail.moth.as_ref().map(|moth| moth.cell.distance(start)),
        Some(1)
    );
    trail.flutter(MOTH_LIFE);
    assert!(trail.moth.is_none());
}

#[test]
fn a_wider_stage_wraps_at_its_own_edge() {
    let mut trail = trail();
    trail.resize(Span::fitting(1300., 10.));
    trail.restart(Play::Playing);
    trail.token = Some(Cell::new(20, 1));
    trail.body = VecDeque::from([Cell::new(64, START_ROW)]);
    trail.advance();
    assert_eq!(trail.head(), Cell::new(0, START_ROW));
}

#[test]
fn the_snake_glides_between_cells() {
    let mut trail = trail();
    trail.restart(Play::Playing);
    trail.token = Some(Cell::new(1, 1));
    trail.advance();
    let front = |trail: &Trail| {
        let mut dots = Vec::new();
        trail.dots(&mut dots);
        dots.iter().map(|dot| dot.column).fold(0., f32::max)
    };
    let before = front(&trail);
    trail.clock = START_PERIOD / 2.0;
    assert!((front(&trail) - before - 1.0).abs() < f32::EPSILON);
}

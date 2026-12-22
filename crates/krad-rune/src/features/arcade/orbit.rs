use super::board::{Board, Dot, Heading, Ink, Play, Steer, COLS, MAX_STEP, ROWS};
use std::f32::consts::FRAC_PI_2;
use std::time::Duration;

const PLAYER_X: f32 = 14.;
const TILE_RADIUS: f32 = 2.;
const RAIL: f32 = 1.;
const HOME: f32 = RAIL + TILE_RADIUS + 1.;
const FIRST_GATE: f32 = 60.;
const LAUNCH_TIME: f32 = 0.42;
const DEMO_LEAD: f32 = 0.31;
const START_SPEED: f32 = 32.;
const MAX_SPEED: f32 = 54.;
const ACCELERATION: f32 = 0.65;
const TOOTH_ROWS: i16 = 4;
const DOUBLE_GAP: f32 = 8.;
const PATTERN: [(f32, bool); 8] = [
    (40., false),
    (36., false),
    (48., true),
    (36., false),
    (42., true),
    (38., true),
    (34., false),
    (46., true),
];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Rail {
    Floor,
    Ceiling,
}

impl Rail {
    fn opposite(self) -> Self {
        match self {
            Self::Ceiling => Self::Floor,
            Self::Floor => Self::Ceiling,
        }
    }

    fn row(self, distance: f32) -> f32 {
        match self {
            Self::Floor => ROWS - 1. - distance,
            Self::Ceiling => distance,
        }
    }
}

#[derive(Clone, Copy)]
struct Gate {
    x: f32,
    rail: Rail,
    pattern: usize,
}

impl Gate {
    fn teeth(&self) -> impl Iterator<Item = f32> {
        std::iter::once(self.x).chain(PATTERN[self.pattern].1.then_some(self.x + DOUBLE_GAP))
    }

    fn next(&self) -> Self {
        Self {
            x: self.x + PATTERN[self.pattern].0,
            rail: self.rail.opposite(),
            pattern: (self.pattern + 1) % PATTERN.len(),
        }
    }

    fn hit(&self, y: f32) -> bool {
        let bottom = self.rail.row(y) - TILE_RADIUS;
        self.teeth().any(|x| {
            let distance = ((x - PLAYER_X).abs() - TILE_RADIUS).max(0.);
            distance <= f32::from(TOOTH_ROWS)
                && bottom <= RAIL + f32::from(TOOTH_ROWS) + 1. - distance
        })
    }

    fn dots(&self, out: &mut Vec<Dot>) {
        for x in self.teeth() {
            for depth in 0..=TOOTH_ROWS {
                for dx in -depth..=depth {
                    let column = x.round() + f32::from(dx);
                    if (0.0..COLS).contains(&column) {
                        out.push(Dot {
                            column,
                            row: self
                                .rail
                                .row(RAIL + f32::from(TOOTH_ROWS) + 1. - f32::from(depth)),
                            ink: Ink::Lit,
                        });
                    }
                }
            }
        }
    }
}

pub(super) struct Orbit {
    play: Play,
    rail: Rail,
    flight: f32,
    speed: f32,
    gate: Gate,
    cleared: Option<Gate>,
    points: u32,
}

impl Orbit {
    pub(super) fn new() -> Self {
        Self {
            play: Play::Demo,
            rail: Rail::Floor,
            flight: 0.,
            speed: START_SPEED,
            cleared: None,
            gate: Gate {
                x: FIRST_GATE,
                rail: Rail::Floor,
                pattern: 0,
            },
            points: 0,
        }
    }

    fn jump(&mut self) {
        if self.flight <= 0. {
            self.flight = LAUNCH_TIME;
        }
    }

    fn progress(&self) -> f32 {
        if self.flight > 0. {
            1. - self.flight / LAUNCH_TIME
        } else {
            0.
        }
    }

    fn center(&self) -> f32 {
        let t = self.progress();
        let eased = t * t * (3. - 2. * t);
        self.rail.row(HOME + (ROWS - 1. - 2. * HOME) * eased)
    }

    fn tile(&self, out: &mut Vec<Dot>) {
        let (sin, cos) = (self.progress() * FRAC_PI_2).sin_cos();
        let center = self.center();
        for row in -3_i16..=3 {
            for column in -3_i16..=3 {
                let (x, y) = (f32::from(column), f32::from(row));
                let radius = (x * cos + y * sin).abs().max((y * cos - x * sin).abs());
                if (TILE_RADIUS - 0.5..TILE_RADIUS + 0.5).contains(&radius) || radius == 0. {
                    out.push(Dot {
                        column: PLAYER_X + x,
                        row: center.round() + y,
                        ink: Ink::Player,
                    });
                }
            }
        }
    }
}

impl Board for Orbit {
    fn play(&self) -> Play {
        self.play
    }

    fn points(&self) -> u32 {
        self.points
    }

    fn restart(&mut self, play: Play) {
        *self = Self {
            play,
            ..Self::new()
        };
    }

    fn steer(&mut self, steer: Steer) {
        if matches!(steer, Steer::Action | Steer::Turn(Heading::Up)) {
            self.jump();
        }
    }

    fn step(&mut self, elapsed: Duration) {
        if self.play == Play::Crashed {
            return;
        }
        let dt = elapsed.min(MAX_STEP).as_secs_f32();
        self.speed = (self.speed + ACCELERATION * dt).min(MAX_SPEED);
        self.gate.x -= self.speed * dt;
        if let Some(gate) = &mut self.cleared {
            gate.x -= self.speed * dt;
        }
        if self.play == Play::Demo
            && self.gate.rail == self.rail
            && self.gate.x <= PLAYER_X + self.speed * DEMO_LEAD
        {
            self.jump();
        }
        if self.flight > 0. {
            self.flight = (self.flight - dt).max(0.);
            if self.flight <= 0. {
                self.rail = self.rail.opposite();
            }
        }
        if self.gate.hit(self.center()) {
            if self.play == Play::Demo {
                self.restart(Play::Demo);
            } else {
                self.play = Play::Crashed;
            }
        } else if self
            .gate
            .teeth()
            .all(|x| x + f32::from(TOOTH_ROWS) + TILE_RADIUS < PLAYER_X)
        {
            self.points += 1;
            self.cleared = Some(self.gate);
            self.gate = self.gate.next();
        }
    }

    fn dots(&self, out: &mut Vec<Dot>) {
        for column in (0u8..).map(f32::from).take_while(|x| *x < COLS) {
            for rail in [Rail::Floor, Rail::Ceiling] {
                out.push(Dot {
                    column,
                    row: rail.row(RAIL),
                    ink: Ink::Faint,
                });
            }
        }
        if let Some(gate) = self.cleared {
            gate.dots(out);
        }
        let mut gate = self.gate;
        while gate.x - f32::from(TOOTH_ROWS) < COLS {
            gate.dots(out);
            gate = gate.next();
        }
        self.tile(out);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FRAME: Duration = Duration::from_millis(16);

    #[test]
    fn demo_crosses_every_pattern_at_full_speed_without_leaving_the_board() {
        let mut game = Orbit::new();
        let mut dots = Vec::new();
        for _ in 0..2500 {
            game.step(MAX_STEP);
            dots.clear();
            game.dots(&mut dots);
            assert!(dots
                .iter()
                .all(|dot| (0.0..COLS).contains(&dot.column) && (0.0..ROWS).contains(&dot.row)));
        }
        assert!(game.points > 130);
    }

    #[test]
    fn one_press_flips_the_tile_and_airborne_input_cannot_reverse_it() {
        let mut game = Orbit::new();
        game.restart(Play::Playing);
        for _ in 0..70 {
            game.step(FRAME);
        }
        game.steer(Steer::Action);
        for _ in 0..26 {
            game.step(FRAME);
            game.steer(Steer::Action);
        }
        for _ in 0..30 {
            game.step(FRAME);
        }
        assert_eq!(game.rail, Rail::Ceiling);
        assert_eq!(game.points, 1);
        assert_eq!(game.play, Play::Playing);
        for _ in 0..80 {
            game.step(FRAME);
        }
        assert_eq!(game.play, Play::Crashed);
        game.restart(Play::Playing);
        assert_eq!((game.points, game.rail), (0, Rail::Floor));
    }
}

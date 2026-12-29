mod sprites;

use std::time::Duration;

use self::sprites::{CLOUD, CONFLICT, CRAWLER, DUCK, FLYER, LEAP, STACK, STACKS, STRIDE};
use super::board::{Board, Dice, Dot, Heading, Ink, Play, Span, Steer, MAX_STEP, ROWS};
use super::sprite::{self, pixel, snapped, Sprite};

const GROUND_ROW: f32 = ROWS - 2.0;
const RUNNER_COL: f32 = 10.0;
const RUNNER_W: f32 = 6.0;
const RUNNER_H: f32 = 6.0;
const DUCK_W: f32 = 8.0;
const DUCK_H: f32 = 3.5;
const RUNNER_SLACK: f32 = 1.0;
const BUG_SLACK: f32 = 0.5;
const GRAVITY: f32 = 150.0;
const JUMP_SPEED: f32 = 52.0;
const DIVE_SPEED: f32 = 45.0;
const HALF_FLIGHT: f32 = JUMP_SPEED / GRAVITY;
const START_SPEED: f32 = 34.0;
const TOP_SPEED: f32 = 72.0;
const SPEEDUP: f32 = 0.7;
const MIN_GAP: f32 = 20.0;
const GAP_SPREAD: f32 = 30.0;
const GAP_PER_SPEED: f32 = 0.75;
const DOTS_PER_POINT: f32 = 4.0;
const FLYERS_FROM: u32 = 25;
const LOW_FLIGHT: f32 = 1.0;
const MIDDLE_FLIGHT: f32 = 4.0;
const HIGH_FLIGHT: f32 = 8.5;
const STRIDE_DOTS: f32 = 3.0;
const FLAP_DOTS: f32 = 6.0;
const CLOUD_PACE: f32 = 0.15;
const CLOUD_ROOM: f32 = 10.0;
const CLOUDS: [(f32, f32); 5] = [
    (8.0, 3.0),
    (37.0, 6.0),
    (62.0, 2.0),
    (91.0, 5.0),
    (118.0, 3.5),
];
const PEBBLE_SPAN: f32 = 48.0;
const PEBBLES: [(f32, f32); 7] = [
    (2.0, 1.0),
    (9.5, 1.5),
    (15.0, 1.0),
    (22.5, 1.5),
    (30.0, 1.0),
    (36.5, 1.0),
    (43.0, 1.5),
];
const BLEED: i16 = 2;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Flight {
    Low,
    Middle,
    High,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Bug {
    Crawler,
    Stack,
    Stacks,
    Conflict,
    Flyer(Flight),
}

impl Bug {
    const GROUNDED: [Self; 4] = [Self::Crawler, Self::Stack, Self::Stacks, Self::Conflict];
    const FLYING: [Self; 3] = [
        Self::Flyer(Flight::Low),
        Self::Flyer(Flight::Middle),
        Self::Flyer(Flight::High),
    ];

    const fn size(self) -> (f32, f32) {
        match self {
            Self::Crawler => (4.0, 3.0),
            Self::Stack => (3.0, 4.0),
            Self::Stacks => (7.0, 4.0),
            Self::Conflict => (4.0, 4.0),
            Self::Flyer(_) => (5.0, 3.0),
        }
    }

    const fn height(self) -> f32 {
        match self {
            Self::Flyer(Flight::Low) => LOW_FLIGHT,
            Self::Flyer(Flight::Middle) => MIDDLE_FLIGHT,
            Self::Flyer(Flight::High) => HIGH_FLIGHT,
            _ => 0.0,
        }
    }

    const fn frames(self) -> [Sprite; 2] {
        match self {
            Self::Crawler => CRAWLER,
            Self::Stack => [STACK; 2],
            Self::Stacks => [STACKS; 2],
            Self::Conflict => [CONFLICT; 2],
            Self::Flyer(_) => FLYER,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
struct Obstacle {
    x: f32,
    bug: Bug,
}

pub(super) struct Runner {
    play: Play,
    span: Span,
    height: f32,
    velocity: f32,
    ducking: bool,
    obstacles: Vec<Obstacle>,
    speed: f32,
    until_next: f32,
    travelled: f32,
    run: f32,
    points: u32,
    dice: Dice,
}

const fn frame_of(frames: [Sprite; 2], second: bool) -> Sprite {
    if second {
        frames[1]
    } else {
        frames[0]
    }
}

fn alternates(position: f32, period: f32) -> bool {
    position.rem_euclid(period * 2.0) >= period
}

impl Runner {
    pub(super) fn new() -> Self {
        Self::with_dice(Dice::new(), Span::default())
    }

    fn with_dice(dice: Dice, span: Span) -> Self {
        Self {
            play: Play::Demo,
            span,
            height: 0.0,
            velocity: 0.0,
            ducking: false,
            obstacles: Vec::new(),
            speed: START_SPEED,
            until_next: 0.0,
            travelled: 0.0,
            run: 0.0,
            points: 0,
            dice,
        }
    }

    fn jump(&mut self) {
        if self.on_ground() {
            self.velocity = JUMP_SPEED;
        }
    }

    fn duck(&mut self) {
        self.ducking = true;
        if !self.on_ground() {
            self.velocity = self.velocity.min(-DIVE_SPEED);
        }
    }

    fn on_ground(&self) -> bool {
        self.height <= 0.0 && self.velocity <= 0.0
    }

    fn crouches(&self) -> bool {
        self.ducking && self.on_ground()
    }

    fn body(&self) -> (f32, f32) {
        if self.crouches() {
            (DUCK_W, DUCK_H)
        } else {
            (RUNNER_W, RUNNER_H)
        }
    }

    fn autopilot(&mut self) {
        let lead = self.speed * HALF_FLIGHT;
        let center = RUNNER_COL + RUNNER_W / 2.0;
        let mut ducks = false;
        let mut jumps = false;
        for obstacle in &self.obstacles {
            let middle = obstacle.x + obstacle.bug.size().0 / 2.0;
            match obstacle.bug {
                Bug::Flyer(Flight::High) => {}
                Bug::Flyer(Flight::Middle) => ducks |= (-lead..lead).contains(&(middle - center)),
                _ => jumps |= (0.0..=lead).contains(&(middle - center)),
            }
        }
        self.ducking = ducks;
        if jumps {
            self.jump();
        }
    }

    fn hit(&self) -> bool {
        let (width, tall) = self.body();
        let (left, right) = (RUNNER_COL + RUNNER_SLACK, RUNNER_COL + width - RUNNER_SLACK);
        let (bottom, top) = (self.height, self.height + tall - BUG_SLACK);
        self.obstacles.iter().any(|obstacle| {
            let (width, tall) = obstacle.bug.size();
            let base = obstacle.bug.height();
            obstacle.x + BUG_SLACK < right
                && obstacle.x + width - BUG_SLACK > left
                && base < top
                && base + tall - BUG_SLACK > bottom
        })
    }

    fn next_bug(&mut self) -> Bug {
        let flying = if self.points >= FLYERS_FROM || self.play == Play::Demo {
            Bug::FLYING.len()
        } else {
            0
        };
        let at = self.dice.below(Bug::GROUNDED.len() + flying);
        Bug::GROUNDED
            .into_iter()
            .chain(Bug::FLYING)
            .nth(at)
            .unwrap_or(Bug::Crawler)
    }

    fn fall(&mut self, dt: f32) {
        if self.on_ground() {
            return;
        }
        self.velocity -= GRAVITY * dt;
        self.height = (self.height + self.velocity * dt).max(0.0);
        if self.height <= 0.0 {
            self.velocity = 0.0;
        }
    }

    fn scroll(&mut self, distance: f32) {
        self.travelled += distance;
        for obstacle in &mut self.obstacles {
            obstacle.x -= distance;
        }
        self.obstacles
            .retain(|obstacle| obstacle.x + obstacle.bug.size().0 > 0.0);
        self.until_next -= distance;
        if self.until_next <= 0.0 {
            let bug = self.next_bug();
            self.obstacles.push(Obstacle {
                x: self.span.width(),
                bug,
            });
            self.until_next = MIN_GAP + GAP_SPREAD * self.dice.unit() + self.speed * GAP_PER_SPEED;
        }
    }

    fn scenery(&self, out: &mut Vec<Dot>) {
        let loop_width = self.span.width() + CLOUD_ROOM;
        for (start, row) in CLOUDS {
            let left = (start - self.travelled * CLOUD_PACE).rem_euclid(loop_width) - CLOUD_ROOM;
            sprite::paint(CLOUD, left, row, Ink::Faint, out);
        }
        out.extend(
            self.span
                .columns(BLEED)
                .map(|column| Dot::whole(column, GROUND_ROW, Ink::Lit)),
        );
        let shift = self.travelled.rem_euclid(PEBBLE_SPAN);
        let repeats = (0u8..)
            .map(|at| f32::from(at) * PEBBLE_SPAN)
            .take_while(|start| *start < self.span.width() + PEBBLE_SPAN);
        for start in repeats {
            out.extend(
                PEBBLES.iter().map(|(x, depth)| {
                    pixel(snapped(start + x - shift), GROUND_ROW + depth, Ink::Lit)
                }),
            );
        }
    }

    fn runner(&self, out: &mut Vec<Dot>) {
        let second = alternates(self.travelled, STRIDE_DOTS);
        let sprite = if self.crouches() {
            frame_of(DUCK, second)
        } else if self.on_ground() {
            frame_of(STRIDE, second)
        } else {
            LEAP
        };
        let top = GROUND_ROW - self.body().1 - self.height;
        sprite::paint(sprite, RUNNER_COL, top, Ink::Player, out);
    }
}

impl Board for Runner {
    fn play(&self) -> Play {
        self.play
    }

    fn points(&self) -> u32 {
        self.points
    }

    fn restart(&mut self, play: Play) {
        let dice = std::mem::replace(&mut self.dice, Dice::seeded(0));
        *self = Self::with_dice(dice, self.span);
        self.play = play;
    }

    fn steer(&mut self, steer: Steer) {
        match steer {
            Steer::Action | Steer::Turn(Heading::Up) => self.jump(),
            Steer::Turn(Heading::Down) => self.duck(),
            Steer::Turn(Heading::Left | Heading::Right) | Steer::Aim(_) => {}
        }
    }

    fn release(&mut self, steer: Steer) {
        if steer == Steer::Turn(Heading::Down) {
            self.ducking = false;
        }
    }

    fn resize(&mut self, span: Span) {
        self.span = span;
    }

    fn step(&mut self, elapsed: Duration) {
        if self.play == Play::Crashed {
            return;
        }
        let dt = elapsed.min(MAX_STEP).as_secs_f32();
        self.fall(dt);
        self.speed = (self.speed + SPEEDUP * dt).min(TOP_SPEED);
        let distance = self.speed * dt;
        self.scroll(distance);
        if self.play == Play::Demo {
            self.autopilot();
        }
        if self.hit() {
            match self.play {
                Play::Demo => self.restart(Play::Demo),
                Play::Playing | Play::Crashed => self.play = Play::Crashed,
            }
            return;
        }
        self.run += distance;
        while self.run >= DOTS_PER_POINT {
            self.run -= DOTS_PER_POINT;
            self.points += 1;
        }
    }

    fn dots(&self, out: &mut Vec<Dot>) {
        self.scenery(out);
        for obstacle in &self.obstacles {
            let second = alternates(self.travelled, FLAP_DOTS);
            let sprite = frame_of(obstacle.bug.frames(), second);
            let top = GROUND_ROW - obstacle.bug.height() - obstacle.bug.size().1;
            sprite::paint(sprite, obstacle.x, top, Ink::Bright, out);
        }
        self.runner(out);
    }
}

#[cfg(test)]
mod tests;

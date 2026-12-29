mod level;
mod pilot;
mod rider;
mod scene;

use std::time::Duration;

use self::rider::{Fate, Rider, TICKS_PER_SECOND};
use super::board::{Board, Dot, Heading, Play, Span, Steer, MAX_STEP};

const TAP_TICKS: u8 = 14;
const LAP_POINTS: u32 = 100;

pub(super) struct Orbit {
    play: Play,
    span: Span,
    rider: Rider,
    tick: usize,
    clock: f32,
    pressed: bool,
    tap: u8,
    laps: u32,
}

impl Orbit {
    pub(super) fn new() -> Self {
        Self::with_span(Span::default())
    }

    fn with_span(span: Span) -> Self {
        Self {
            play: Play::Demo,
            span,
            rider: Rider::new(),
            tick: 0,
            clock: 0.0,
            pressed: false,
            tap: 0,
            laps: 0,
        }
    }

    fn holds(&self) -> bool {
        match self.play {
            Play::Demo => pilot::holds(self.tick),
            Play::Playing | Play::Crashed => self.pressed || self.tap > 0,
        }
    }

    fn advance(&mut self) {
        let fate = self.rider.step(self.holds());
        self.tick += 1;
        self.tap = self.tap.saturating_sub(1);
        match fate {
            Fate::Alive => {}
            Fate::Finished => {
                self.laps += 1;
                self.rider = Rider::new();
                self.tick = 0;
            }
            Fate::Crashed if self.play == Play::Demo => self.restart(Play::Demo),
            Fate::Crashed => self.play = Play::Crashed,
        }
    }
}

const fn acts(steer: Steer) -> bool {
    matches!(steer, Steer::Action | Steer::Turn(Heading::Up))
}

impl Board for Orbit {
    fn play(&self) -> Play {
        self.play
    }

    fn points(&self) -> u32 {
        self.laps * LAP_POINTS + scene::percent(&self.rider)
    }

    fn restart(&mut self, play: Play) {
        *self = Self {
            play,
            ..Self::with_span(self.span)
        };
    }

    fn steer(&mut self, steer: Steer) {
        if acts(steer) && !self.pressed {
            self.pressed = true;
            self.tap = TAP_TICKS;
        }
    }

    fn release(&mut self, steer: Steer) {
        if acts(steer) {
            self.pressed = false;
        }
    }

    fn resize(&mut self, span: Span) {
        self.span = span;
    }

    fn step(&mut self, elapsed: Duration) {
        self.clock += elapsed.min(MAX_STEP).as_secs_f32() * f32::from(TICKS_PER_SECOND);
        while self.clock >= 1.0 && self.play != Play::Crashed {
            self.clock -= 1.0;
            self.advance();
        }
    }

    fn dots(&self, out: &mut Vec<Dot>) {
        scene::level(&self.rider, self.span, out);
        scene::progress(&self.rider, self.span, out);
        scene::rider(&self.rider, self.span, out);
    }
}

#[cfg(test)]
mod tests {
    use super::super::board::ROWS;
    use super::*;

    const FRAME: Duration = Duration::from_millis(16);
    const FRAMES_PER_LAP: usize = 2_600;

    #[test]
    fn the_demo_finishes_the_level_and_starts_another_lap_on_the_board() {
        let mut game = Orbit::new();
        let mut dots = Vec::new();
        for _ in 0..FRAMES_PER_LAP {
            game.step(FRAME);
            dots.clear();
            game.dots(&mut dots);
            assert!(dots
                .iter()
                .all(|dot| dot.row >= 0. && dot.row + dot.size <= ROWS));
        }
        assert!(game.laps > 0 && game.points() >= LAP_POINTS);
    }

    #[test]
    fn a_player_who_never_jumps_crashes_and_starts_again_from_zero() {
        let mut game = Orbit::new();
        game.restart(Play::Playing);
        for _ in 0..FRAMES_PER_LAP {
            game.step(FRAME);
        }
        assert_eq!(game.play, Play::Crashed);
        assert!(game.points() > 0 && game.points() < LAP_POINTS);
        game.restart(Play::Playing);
        assert_eq!((game.play, game.points()), (Play::Playing, 0));
    }

    #[test]
    fn a_click_is_one_jump_and_a_held_key_keeps_jumping() {
        let jumps = |released: bool| {
            let mut game = Orbit::new();
            game.restart(Play::Playing);
            game.steer(Steer::Action);
            if released {
                game.release(Steer::Action);
            }
            let mut takeoffs = 0;
            for _ in 0..220 {
                let was = game.rider.velocity;
                game.advance();
                takeoffs += usize::from(game.rider.velocity > was);
            }
            takeoffs
        };
        assert_eq!(jumps(true), 2);
        assert!(jumps(false) > 4);
    }
}

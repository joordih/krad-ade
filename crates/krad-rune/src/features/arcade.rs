mod board;
mod bricks;
mod cabinet;
mod maze;
mod orbit;
mod runner;
mod sprite;
mod stage;
mod trail;
mod view;

use rune::{Key, KeyEvent, Tx};
use std::time::{Duration, Instant};

use self::board::{Heading, Steer};
use self::cabinet::Cabinet;

pub(crate) const FOCUS_KEY: &str = "home-arcade";
const NEXT_GAME: &str = "Next arcade game";
const FRAME: Duration = Duration::from_millis(16);
const DEMO_FRAME: Duration = FRAME.saturating_mul(2);
const KEY_SPACE: &str = " ";
const KEY_W: &str = "w";
const KEY_A: &str = "a";
const KEY_S: &str = "s";
const KEY_D: &str = "d";

#[derive(Default)]
pub(crate) struct Model {
    cabinet: Cabinet,
    last_frame: Option<Instant>,
}

fn steer_of(key: &Key) -> Option<Steer> {
    match key {
        Key::Up => Some(Steer::Turn(Heading::Up)),
        Key::Down => Some(Steer::Turn(Heading::Down)),
        Key::Left => Some(Steer::Turn(Heading::Left)),
        Key::Right => Some(Steer::Turn(Heading::Right)),
        Key::Enter => Some(Steer::Action),
        Key::Text(text) => match text.to_lowercase().as_str() {
            KEY_SPACE => Some(Steer::Action),
            KEY_W => Some(Steer::Turn(Heading::Up)),
            KEY_A => Some(Steer::Turn(Heading::Left)),
            KEY_S => Some(Steer::Turn(Heading::Down)),
            KEY_D => Some(Steer::Turn(Heading::Right)),
            _ => None,
        },
        _ => None,
    }
}

impl Model {
    pub(crate) fn tick(&mut self, tx: &mut Tx) -> bool {
        if self.cabinet.play() == board::Play::Crashed {
            self.last_frame = None;
            return false;
        }
        let now = Instant::now();
        let changed = self.last_frame.is_some_and(|last| {
            let shown = self.cabinet.picture();
            let elapsed = now.saturating_duration_since(last).min(board::MAX_STEP);
            if self.cabinet.play() == board::Play::Demo && elapsed > FRAME {
                self.cabinet.step(FRAME);
                self.cabinet.step(elapsed.saturating_sub(FRAME));
            } else {
                self.cabinet.step(elapsed);
            }
            self.cabinet.picture() != shown
        });
        self.last_frame = Some(now);
        match self.cabinet.play() {
            board::Play::Demo => tx.wake_after(DEMO_FRAME),
            board::Play::Playing => tx.wake_after(FRAME),
            board::Play::Crashed => self.last_frame = None,
        }
        changed
    }

    pub(crate) fn key(&mut self, event: &KeyEvent, tx: &mut Tx) -> bool {
        let mods = event.mods;
        if tx.focused() != Some(FOCUS_KEY) || mods.cmd || mods.ctrl || mods.alt || mods.logo {
            return false;
        }
        if event.key == Key::Escape {
            self.cabinet.leave();
            tx.blur();
            return true;
        }
        let Some(steer) = steer_of(&event.key) else {
            return false;
        };
        self.cabinet.take(steer);
        true
    }

    fn release(&mut self, event: &KeyEvent) -> bool {
        let Some(steer) = steer_of(&event.key) else {
            return false;
        };
        self.cabinet.release(steer);
        true
    }

    fn start(&mut self) {
        self.cabinet.take(Steer::Action);
        self.cabinet.release(Steer::Action);
    }
}

#[cfg(test)]
mod tests;

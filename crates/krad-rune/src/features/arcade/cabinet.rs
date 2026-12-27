use krad_domain::ArcadeGame;
use std::collections::HashMap;
use std::time::Duration;

use super::board::{Board, Dice, Dot, Play, Span, Steer};
use super::bricks::Bricks;
use super::maze::Maze;
use super::orbit::Orbit;
use super::runner::Runner;
use super::trail::Trail;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub(super) enum Game {
    Classic(ArcadeGame),
    Orbit,
}

impl Game {
    pub(super) const ALL: [Self; 5] = [
        Self::Classic(ArcadeGame::ByteRun),
        Self::Classic(ArcadeGame::BugHunt),
        Self::Classic(ArcadeGame::LineBreak),
        Self::Classic(ArcadeGame::TokenTrail),
        Self::Orbit,
    ];

    fn next(self) -> Self {
        let at = Self::ALL
            .iter()
            .position(|game| *game == self)
            .unwrap_or_default();
        Self::ALL[(at + 1) % Self::ALL.len()]
    }
}

fn board_of(game: Game, span: Span) -> Box<dyn Board> {
    let mut board: Box<dyn Board> = match game {
        Game::Orbit => Box::new(Orbit::new()),
        Game::Classic(ArcadeGame::ByteRun) => Box::new(Runner::new()),
        Game::Classic(ArcadeGame::BugHunt) => Box::new(Maze::new()),
        Game::Classic(ArcadeGame::LineBreak) => Box::new(Bricks::new()),
        Game::Classic(ArcadeGame::TokenTrail) => Box::new(Trail::new()),
    };
    board.resize(span);
    board
}

#[derive(PartialEq, Debug)]
pub(super) struct Picture {
    game: Game,
    span: Span,
    play: Play,
    points: u32,
    best: u32,
    dots: Vec<Dot>,
}

pub(super) struct Cabinet {
    pub(super) game: Game,
    span: Span,
    board: Box<dyn Board>,
    scores: HashMap<Game, u32>,
    recorded: bool,
}

impl Default for Cabinet {
    fn default() -> Self {
        Self::with_dice(Dice::new())
    }
}

impl Cabinet {
    fn with_dice(mut dice: Dice) -> Self {
        let game = Game::ALL[dice.below(Game::ALL.len())];
        Self {
            game,
            span: Span::default(),
            board: board_of(game, Span::default()),
            scores: HashMap::new(),
            recorded: false,
        }
    }

    fn show(&mut self, game: Game) {
        self.game = game;
        self.board = board_of(game, self.span);
        self.recorded = false;
    }

    pub(super) fn resize(&mut self, span: Span) -> bool {
        if self.span == span {
            return false;
        }
        self.span = span;
        self.board.resize(span);
        true
    }

    pub(super) fn next_game(&mut self) {
        self.show(self.game.next());
    }

    pub(super) fn play(&self) -> Play {
        self.board.play()
    }

    pub(super) fn points(&self) -> u32 {
        self.board.points()
    }

    pub(super) fn best(&self) -> u32 {
        self.scores.get(&self.game).copied().unwrap_or_default()
    }

    pub(super) fn take(&mut self, steer: Steer) {
        if self.board.play() == Play::Playing {
            self.board.steer(steer);
            return;
        }
        self.board.restart(Play::Playing);
        self.recorded = false;
    }

    pub(super) fn release(&mut self, steer: Steer) {
        if self.board.play() == Play::Playing {
            self.board.release(steer);
        }
    }

    pub(super) fn aim(&mut self, column: f32) {
        if self.board.play() == Play::Playing {
            self.board.steer(Steer::Aim(column));
        }
    }

    pub(super) fn leave(&mut self) {
        self.board.restart(Play::Demo);
    }

    pub(super) fn step(&mut self, elapsed: Duration) -> bool {
        self.board.step(elapsed);
        if self.board.play() != Play::Crashed || self.recorded {
            return false;
        }
        self.recorded = true;
        let points = self.points();
        if points <= self.best() {
            return false;
        }
        self.scores.insert(self.game, points);
        true
    }

    pub(super) fn dots(&self) -> Vec<Dot> {
        let mut dots = Vec::new();
        self.board.dots(&mut dots);
        dots
    }

    pub(super) fn picture(&self) -> Picture {
        Picture {
            game: self.game,
            span: self.span,
            play: self.play(),
            points: self.points(),
            best: self.best(),
            dots: self.dots(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FRAME: Duration = Duration::from_millis(16);
    const FRAMES_PER_MINUTE: u32 = 3_750;

    fn cabinet(game: ArcadeGame) -> Cabinet {
        let mut cabinet = Cabinet::with_dice(Dice::seeded(9));
        cabinet.show(Game::Classic(game));
        cabinet
    }

    #[test]
    fn a_lost_run_records_its_best_once_and_a_new_run_starts_from_zero() {
        let mut cabinet = cabinet(ArcadeGame::ByteRun);
        cabinet.take(Steer::Action);
        assert_eq!(cabinet.play(), Play::Playing);
        let new_bests: usize = (0..FRAMES_PER_MINUTE)
            .map(|_| usize::from(cabinet.step(FRAME)))
            .sum();
        assert_eq!(cabinet.play(), Play::Crashed);
        assert_eq!(new_bests, 1);
        assert_eq!(cabinet.best(), cabinet.points());
        cabinet.take(Steer::Action);
        assert_eq!((cabinet.play(), cabinet.points()), (Play::Playing, 0));
    }

    #[test]
    fn the_demo_never_sets_a_best_score() {
        let mut cabinet = cabinet(ArcadeGame::TokenTrail);
        for _ in 0..FRAMES_PER_MINUTE {
            assert!(!cabinet.step(FRAME));
        }
        assert_eq!(cabinet.best(), 0);
    }

    #[test]
    fn leaving_or_switching_games_goes_back_to_the_demo() {
        let mut cabinet = cabinet(ArcadeGame::LineBreak);
        cabinet.take(Steer::Action);
        cabinet.leave();
        assert_eq!(cabinet.play(), Play::Demo);
        cabinet.take(Steer::Action);
        cabinet.next_game();
        assert_eq!(
            (cabinet.game, cabinet.play()),
            (Game::Classic(ArcadeGame::TokenTrail), Play::Demo)
        );
    }
}

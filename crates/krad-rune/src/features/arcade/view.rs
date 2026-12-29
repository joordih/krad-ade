use krad_domain::ArcadeGame;
use rune::{canvas_with, col, el, row, spacer, Color, El, KeyEvent, PointerEvent, Shape, Tx};

use super::board::{Dot, Ink, Play, Span, COLS, ROWS};
use super::cabinet::{Cabinet, Game};
use super::{Model, FOCUS_KEY, NEXT_GAME};
use crate::ui::tokens::{button, ink, label, mono, DIM, FG, SOFT};
use crate::State;

pub(super) const NAME: &str = "Arcade";
const NEXT_GAME_LABEL: &str = "next game ›";
const CRASHED_LABEL: &str = "[ game over · click to play again ]";
const SCORE_SEPARATOR: &str = " · best ";
const SCORE_DIGITS: usize = 5;
const MAX_MATRIX_HEIGHT: f32 = 144.;
const MIN_MATRIX_HEIGHT: f32 = 72.;
const COMPOSER_GAP: f32 = 40.;
const TOP_INSET: f32 = 8.;
const MAX_W: f32 = 720.;
const HEADER_H: f32 = 24.;
const HEADER_GAP: f32 = 10.;
const GAP: f32 = 6.;

const TEXT: f32 = 12.;
const DOT_FILL: f32 = 0.72;
const DOT_ROUNDING: f32 = 0.25;
const GRID_ALPHA: f32 = 0.05;
const FAINT_ALPHA: f32 = 0.14;
const LIT_ALPHA: f32 = 0.32;
const BRIGHT_ALPHA: f32 = 0.54;
const PLAYER_ALPHA: f32 = 0.78;

#[derive(Clone, Copy)]
struct Grid {
    left: f32,
    top: f32,
    pitch: f32,
}

impl Grid {
    fn of(width: f32, height: f32) -> Self {
        let pitch = (width / COLS).min(height / ROWS).max(0.);
        Self {
            left: (width - pitch * COLS) / 2.,
            top: (height - pitch * ROWS) / 2.,
            pitch,
        }
    }

    fn square(self, column: f32, row: f32, size: f32) -> [f32; 4] {
        let edge = self.pitch * size * DOT_FILL;
        [
            self.left + column * self.pitch,
            self.top + row * self.pitch,
            edge,
            edge,
        ]
    }

    fn column_at(self, x: f32) -> f32 {
        if self.pitch > 0. {
            (x - self.left) / self.pitch
        } else {
            COLS / 2.
        }
    }
}

const fn demo_caption(game: Game) -> &'static str {
    match game {
        Game::Orbit => "[ take control · orbit flip ]",
        Game::Classic(ArcadeGame::ByteRun) => "[ take control · byte run ]",
        Game::Classic(ArcadeGame::BugHunt) => "[ take control · bug hunt ]",
        Game::Classic(ArcadeGame::LineBreak) => "[ take control · line break ]",
        Game::Classic(ArcadeGame::TokenTrail) => "[ take control · token trail ]",
    }
}

const fn keys_label(game: Game) -> &'static str {
    match game {
        Game::Orbit => "space or click to jump, hold to fly · esc to leave",
        Game::Classic(ArcadeGame::ByteRun) => "space to jump · down to duck · esc to leave",
        Game::Classic(ArcadeGame::BugHunt) => "arrows to steer · esc to leave",
        Game::Classic(ArcadeGame::LineBreak) => "arrows or mouse to move · esc to leave",
        Game::Classic(ArcadeGame::TokenTrail) => "arrows to turn · esc to leave",
    }
}

fn score_line(cabinet: &Cabinet) -> String {
    format!(
        "{:0width$}{SCORE_SEPARATOR}{:0width$}",
        cabinet.points(),
        cabinet.best(),
        width = SCORE_DIGITS
    )
}

pub(super) fn color_of(foreground: Color, ink_of: Ink) -> Color {
    let alpha = match ink_of {
        Ink::Faint => FAINT_ALPHA,
        Ink::Lit => LIT_ALPHA,
        Ink::Bright => BRIGHT_ALPHA,
        Ink::Player => PLAYER_ALPHA,
    };
    foreground.alpha(alpha)
}

fn paint(dots: &[Dot], foreground: Color, width: f32, height: f32) -> Shape {
    let grid = Grid::of(width, height);
    let radius = grid.pitch * DOT_ROUNDING;
    let blank = foreground.alpha(GRID_ALPHA);
    let rows = (0u8..).map(f32::from).take_while(|row| *row < ROWS);
    let cells = rows.flat_map(|row| {
        (0u8..)
            .map(f32::from)
            .take_while(|column| *column < COLS)
            .map(move |column| (column, row))
    });
    let shape = cells.fold(Shape::new(), |shape, (column, row)| {
        shape.rounded_rect(grid.square(column, row, 1.), radius, blank)
    });
    let shown = dots.iter().filter(|dot| (0.0..COLS).contains(&dot.column));
    shown.fold(shape, |shape, dot| {
        shape.rounded_rect(
            grid.square(dot.column, dot.row, dot.size),
            radius,
            color_of(foreground, dot.ink),
        )
    })
}

pub(super) fn header(cabinet: &Cabinet) -> El {
    let play = cabinet.play();
    let mut header = row().h(HEADER_H).gap(HEADER_GAP).center_y();
    if play == Play::Playing {
        header = header.child(
            label(keys_label(cabinet.game), TEXT, DIM)
                .min_w(0.)
                .shrink()
                .truncate_fade(),
        );
    }
    header = header.child(spacer());
    if play != Play::Demo {
        header = header.child(mono(score_line(cabinet), TEXT, SOFT));
    }
    header.child(
        button(NEXT_GAME)
            .h(HEADER_H)
            .px(8.)
            .child(label(NEXT_GAME_LABEL, TEXT, DIM))
            .on_press(|s: &mut State| s.home.arcade.cabinet.next_game()),
    )
}

pub(super) fn start(s: &mut State, tx: &mut Tx) {
    tx.focus(FOCUS_KEY, false);
    s.home.arcade.start();
}

fn aim(s: &mut State, pointer: PointerEvent, _: &mut Tx) {
    let column = Grid::of(pointer.w, pointer.h).column_at(pointer.x);
    s.home.arcade.cabinet.aim(column);
}

pub(super) fn release(s: &mut State, event: &KeyEvent, _: &mut Tx) -> bool {
    s.home.arcade.release(event)
}

pub(super) fn caption_of(cabinet: &Cabinet) -> Option<&'static str> {
    match cabinet.play() {
        Play::Demo => Some(demo_caption(cabinet.game)),
        Play::Playing => None,
        Play::Crashed => Some(CRASHED_LABEL),
    }
}

fn matrix(cabinet: &Cabinet, height: f32) -> El {
    let dots = cabinet.dots();
    let foreground = ink(FG);
    let mut matrix = col()
        .key(FOCUS_KEY)
        .label(NAME)
        .role("button")
        .focusable(true)
        .w_full()
        .h(height)
        .on_press(start)
        .on_pointer_move_local(aim)
        .on_key_up(release)
        .on_layout_tx(|s: &mut State, _, _| {
            s.home.arcade.cabinet.resize(Span::default());
        })
        .child(
            canvas_with(move |[width, height], _| paint(&dots, foreground, width, height))
                .w_full()
                .h_full(),
        );
    if let Some(caption) = caption_of(cabinet) {
        matrix = matrix.child(
            el().absolute(0., 0.)
                .w_full()
                .h_full()
                .center()
                .child(label(caption, TEXT, SOFT)),
        );
    }
    matrix
}

fn matrix_height(width: f32, room: f32) -> f32 {
    let available = room - TOP_INSET - HEADER_H - GAP - COMPOSER_GAP;
    available
        .clamp(MIN_MATRIX_HEIGHT, MAX_MATRIX_HEIGHT)
        .min(width.max(0.) * ROWS / COLS)
}

impl Model {
    pub(crate) fn banner(&self, width: f32, room: f32) -> El {
        let height = matrix_height(width, room);
        let top = (room - height - HEADER_H - GAP - COMPOSER_GAP).max(TOP_INSET);
        col()
            .w_full()
            .max_w(MAX_W)
            .pt(top)
            .pb(COMPOSER_GAP)
            .gap(GAP)
            .child(header(&self.cabinet))
            .child(matrix(&self.cabinet, height))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matrix_grows_with_available_space_and_keeps_square_pixels() {
        let full = matrix_height(MAX_W, 300.);
        assert!(full > 120.);
        let narrow = matrix_height(360., 300.);
        assert!((narrow - 360. * ROWS / COLS).abs() < f32::EPSILON);
        assert!(matrix_height(MAX_W, 180.) < full);
    }
}

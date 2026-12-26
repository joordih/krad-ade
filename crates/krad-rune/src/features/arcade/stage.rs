use rune::{canvas_with, col, el, Color, El, PointerEvent, Shape, Tx};

use super::board::{Dot, Span, COLS, ROWS};
use super::view::{caption_of, color_of, header, release, start, NAME};
use super::{Model, FOCUS_KEY};
use crate::ui::tokens::{ink, mono, FG, PANEL, SOFT};
use crate::State;

const SHARE: f32 = 0.4;
const MIN_HEIGHT: f32 = 120.;
const COMPOSER_ROOM: f32 = 320.;
const FADE_ROWS: f32 = 5.;
const HEADER_ROOM: f32 = 36.;
const HEADER_INSET: f32 = 16.;
const HEADER_TOP: f32 = 6.;
const CELLS_PER_DOT: f32 = 2.;
const LINE: f32 = 1.;
const CELL_STEP: f32 = 0.5;
const FLOOR_ALPHA: f32 = 0.05;
const CAPTION_TEXT: f32 = 12.;

#[derive(Clone, Copy, Debug, PartialEq)]
struct Field {
    span: Span,
    left: f32,
    top: f32,
    pitch: f32,
}

fn crisp(cell: f32) -> f32 {
    (cell / CELL_STEP).floor() * CELL_STEP
}

impl Field {
    fn of(width: f32, height: f32) -> Self {
        let rows = ROWS + FADE_ROWS;
        let tall = ((height - HEADER_ROOM) / rows).min(width / COLS).max(0.);
        let pitch = crisp(tall / CELLS_PER_DOT) * CELLS_PER_DOT;
        let span = Span::fitting(width, pitch);
        Self {
            span,
            left: ((width - span.width() * pitch) / 2.).floor(),
            top: (height - pitch * rows).floor(),
            pitch,
        }
    }

    fn column_at(self, x: f32) -> f32 {
        if self.pitch > 0. {
            (x - self.left) / self.pitch
        } else {
            COLS / 2.
        }
    }
}

pub(super) fn height(width: f32, available: f32) -> Option<f32> {
    let wide = HEADER_ROOM + width.max(0.) / COLS * (ROWS + FADE_ROWS);
    let height = (available * SHARE)
        .min(available - COMPOSER_ROOM)
        .min(wide)
        .floor();
    (height >= MIN_HEIGHT).then_some(height)
}

fn steps(from: f32, to: f32, step: f32) -> impl Iterator<Item = f32> {
    std::iter::successors((step > 0.).then_some(from), move |at| Some(at + step))
        .take_while(move |at| *at < to)
}

fn paint(dots: &[Dot], (foreground, panel): (Color, Color), width: f32, height: f32) -> Shape {
    let field = Field::of(width, height);
    let cell = field.pitch / CELLS_PER_DOT;
    let floor = Shape::new().rect([0., 0., width, height], foreground.alpha(FLOOR_ALPHA));
    let lit = dots.iter().fold(floor, |shape, dot| {
        let side = dot.size * field.pitch;
        let left = field.left + dot.column * field.pitch;
        let (start, end) = (left.max(0.), (left + side).min(width));
        if start >= end {
            return shape;
        }
        let top = field.top + dot.row * field.pitch;
        shape.rect(
            [start, top, end - start, side],
            color_of(foreground, dot.ink),
        )
    });
    if cell <= 0. {
        return lit;
    }
    let ruled = steps(field.left.rem_euclid(cell), width, cell).fold(lit, |shape, x| {
        shape.rect([x - LINE, 0., LINE, height], panel)
    });
    let ruled = steps(field.top.rem_euclid(cell), height, cell).fold(ruled, |shape, y| {
        shape.rect([0., y - LINE, width, LINE], panel)
    });
    let ground = field.top + ROWS * field.pitch;
    steps(ground, height, cell).fold(ruled, |shape, y| {
        let depth = (y - ground + cell) / (height - ground);
        shape.rect([0., y, width, cell], panel.alpha(depth.clamp(0., 1.)))
    })
}

fn aim(s: &mut State, pointer: PointerEvent, _: &mut Tx) {
    let column = Field::of(pointer.w, pointer.h).column_at(pointer.x);
    s.home.arcade.cabinet.aim(column);
}

impl Model {
    pub(crate) fn stage(&self, width: f32, available: f32) -> Option<El> {
        let height = height(width, available)?;
        let dots = self.cabinet.dots();
        let colors = (ink(FG), ink(PANEL));
        let mut board = col()
            .key(FOCUS_KEY)
            .label(NAME)
            .role("button")
            .focusable(true)
            .no_focus_ring()
            .w_full()
            .h(height)
            .on_press(start)
            .on_pointer_move_local(aim)
            .on_key_up(release)
            .on_layout_tx(|s: &mut State, [_, _, width, height], _| {
                let span = Field::of(width, height).span;
                s.home.arcade.cabinet.resize(span);
            })
            .child(
                canvas_with(move |[width, height], _| paint(&dots, colors, width, height))
                    .w_full()
                    .h_full(),
            );
        if let Some(caption) = caption_of(&self.cabinet) {
            board = board.child(
                el().absolute(0., 0.).w_full().h_full().center().child(
                    mono(caption, CAPTION_TEXT, SOFT)
                        .px(10.)
                        .py(4.)
                        .fill(ink(PANEL)),
                ),
            );
        }
        Some(
            col().w_full().h(height).child(board).child(
                el().absolute(0., HEADER_TOP)
                    .w_full()
                    .px(HEADER_INSET)
                    .child(header(&self.cabinet).w_full()),
            ),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::features::arcade::board::Ink;

    #[test]
    fn the_stage_leaves_room_for_the_composer_or_steps_aside() {
        let tall = height(1300., 820.).unwrap_or_default();
        assert!(tall > MIN_HEIGHT && tall <= 820. * SHARE);
        assert!(height(1300., 500.).is_some_and(|short| short <= 180.));
        assert_eq!(height(1300., 400.), None);
    }

    #[test]
    fn the_field_spans_the_stage_and_the_pointer_finds_its_columns() {
        for width in [700., 1300., 2400.] {
            let field = Field::of(width, height(width, 820.).unwrap_or_default());
            let covered = field.span.width() * field.pitch;
            assert!(covered <= width && width - covered < 2. * field.pitch);
            assert!((field.pitch / CELLS_PER_DOT / CELL_STEP).fract().abs() < f32::EPSILON);
            let middle = field.column_at(width / 2.);
            assert!((middle - field.span.width() / 2.).abs() < 1.);
        }
        assert!((Field::of(0., 0.).column_at(10.) - COLS / 2.).abs() < f32::EPSILON);
    }

    #[test]
    fn an_empty_canvas_paints_without_a_grid() {
        let dot = Dot::whole(1., 1., Ink::Lit);
        drop(paint(&[dot], (Color::WHITE, Color::BLACK), 0., 0.));
    }
}

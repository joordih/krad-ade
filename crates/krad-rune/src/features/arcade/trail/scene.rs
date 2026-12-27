use std::collections::HashSet;

use super::super::board::{cell_dots, paint_cell, Cell, Dot, Heading, Ink};
use super::super::sprite::{self, pixel, Sprite, PIXEL};
use super::{Moth, Trail};

const PIXELS_PER_CELL: u8 = 4;
const THICKNESS: u8 = 3;
const DIAGONAL: u8 = 0b1001;
const SOLID: u8 = 0b1111;
const TOKEN: Sprite = &[".##.", "####", "####", ".##."];
const MOTH: [Sprite; 2] = [
    &["#..#", "####", ".##.", "#..#"],
    &["....", "####", "####", ".##."],
];

const fn unit(heading: Heading) -> (f32, f32) {
    match heading {
        Heading::Up => (0.0, -PIXEL),
        Heading::Down => (0.0, PIXEL),
        Heading::Left => (-PIXEL, 0.0),
        Heading::Right => (PIXEL, 0.0),
    }
}

fn eyes(heading: Heading) -> [(f32, f32); 2] {
    let far = 2.0 * PIXEL;
    match heading {
        Heading::Up | Heading::Down => [(0.0, PIXEL), (far, PIXEL)],
        Heading::Left | Heading::Right => [(PIXEL, 0.0), (PIXEL, far)],
    }
}

fn knob(left: f32, top: f32, holes: &[(f32, f32)], ink: Ink, out: &mut Vec<Dot>) {
    for row in (0..THICKNESS).map(|row| f32::from(row) * PIXEL) {
        for column in (0..THICKNESS).map(|column| f32::from(column) * PIXEL) {
            if !holes.contains(&(column, row)) {
                out.push(pixel(left + column, top + row, ink));
            }
        }
    }
}

fn joint(cell: Cell, next: Cell, width: i32, ink: Ink, out: &mut Vec<Dot>) {
    let heading = Heading::ALL
        .into_iter()
        .find(|heading| cell.toward(*heading).wrapped(width) == next);
    let far = f32::from(THICKNESS) * PIXEL;
    let (left, top) = (cell_dots(cell.x), cell_dots(cell.y));
    for along in (0..THICKNESS).map(|along| f32::from(along) * PIXEL) {
        let (x, y) = match heading {
            Some(Heading::Right) => (far, along),
            Some(Heading::Left) => (-PIXEL, along),
            Some(Heading::Down) => (along, far),
            Some(Heading::Up) => (along, -PIXEL),
            None => return,
        };
        out.push(pixel(left + x, top + y, ink));
    }
}

impl Trail {
    fn advanced(&self) -> u8 {
        if self.play == super::Play::Crashed {
            return PIXELS_PER_CELL;
        }
        let period = self.period();
        (1..PIXELS_PER_CELL)
            .filter(|step| self.clock * f32::from(PIXELS_PER_CELL) >= period * f32::from(*step))
            .fold(0, |_, step| step)
    }

    fn snake(&self, out: &mut Vec<Dot>) {
        let done = f32::from(self.advanced());
        let (dx, dy) = unit(self.moved);
        let head = self.head();
        let neck = self.body.get(1).copied().unwrap_or(head);
        for (at, cell) in self.body.iter().enumerate().skip(1) {
            let ink = if at % 4 == 3 {
                Ink::Bright
            } else {
                Ink::Player
            };
            knob(cell_dots(cell.x), cell_dots(cell.y), &[], ink, out);
            if let Some(next) = self.body.get(at + 1) {
                joint(*cell, *next, self.width(), ink, out);
            }
        }
        if let Some((tail, heading)) = self.vacated {
            let (tx, ty) = unit(heading);
            let mut step = done;
            while step < f32::from(PIXELS_PER_CELL) {
                let (left, top) = (cell_dots(tail.x) + tx * step, cell_dots(tail.y) + ty * step);
                knob(left, top, &[], Ink::Player, out);
                step += 1.0;
            }
        }
        let back = f32::from(PIXELS_PER_CELL) - done;
        let (left, top) = (cell_dots(head.x) - dx * back, cell_dots(head.y) - dy * back);
        if neck.distance(head) == 1 {
            let mut step = back;
            while step < f32::from(PIXELS_PER_CELL) {
                step += 1.0;
                knob(
                    cell_dots(head.x) - dx * step,
                    cell_dots(head.y) - dy * step,
                    &[],
                    Ink::Player,
                    out,
                );
            }
        }
        let holes = eyes(self.moved);
        out.retain(|dot| {
            !holes.iter().any(|(x, y)| {
                (dot.column - left - x).abs() < PIXEL / 2.0
                    && (dot.row - top - y).abs() < PIXEL / 2.0
            })
        });
        knob(left, top, &holes, Ink::Player, out);
    }

    fn moth(moth: &Moth, out: &mut Vec<Dot>) {
        if moth.fades() {
            return;
        }
        let sprite = if moth.flaps() { MOTH[1] } else { MOTH[0] };
        let (left, top) = (cell_dots(moth.cell.x), cell_dots(moth.cell.y));
        sprite::paint(sprite, left, top, Ink::Player, out);
    }

    pub(super) fn scene(&self, out: &mut Vec<Dot>) {
        let mut snake = Vec::new();
        self.snake(&mut snake);
        let mut seen = HashSet::new();
        snake.retain(|dot| seen.insert((dot.column.to_bits(), dot.row.to_bits())));
        out.append(&mut snake);
        for rock in &self.rocks {
            paint_cell(*rock, SOLID, Ink::Faint, out);
            paint_cell(*rock, DIAGONAL, Ink::Lit, out);
        }
        if let Some(token) = self.token {
            let (left, top) = (cell_dots(token.x), cell_dots(token.y));
            sprite::paint(TOKEN, left, top, Ink::Bright, out);
        }
        if let Some(moth) = &self.moth {
            Self::moth(moth, out);
        }
    }
}

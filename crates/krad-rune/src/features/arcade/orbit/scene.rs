use std::f32::consts::PI;

use super::super::board::{Dot, Ink, Span, ROWS};
use super::super::sprite::{self, pixel, Sprite, PIXEL};
use super::level::{length, tile, Tile, HEIGHT};
use super::rider::{Form, Rider, BLOCK, JUMP_TICKS};

const FLOOR: f32 = ROWS - 2.0;
const SIDE: f32 = 3.0;
const HALF: f32 = SIDE / 2.0;
const UNITS_PER_PIXEL: i32 = 120;
const PLAYER_SHARE: i16 = 5;
const BLEED: i16 = 2;
const REACH: i16 = 5;
const EDGE: f32 = 1.0;
const RIM: f32 = 1.5;
const EYE: f32 = 0.5;
const BAR_ROW: f32 = 0.0;
const CEILING_ROW: f32 = 0.5;
const BAR_SHARE: i16 = 3;
const SPIKE: Sprite = &["..##..", "..##..", ".####.", ".#..#.", "##..##", "######"];
const FANG: Sprite = &["######", "##..##", ".#..#.", ".####.", "..##..", "..##.."];
const RING: Sprite = &[".####.", "##..##", "#....#", "#....#", "##..##", ".####."];
const PAD: Sprite = &["......", "......", "......", "......", ".####.", "######"];
const PORTAL: Sprite = &[".####.", ".#..#.", ".#..#.", ".#..#.", ".#..#.", ".####."];
const SHIP: Sprite = &[
    "...##...", "..####..", "##.##.##", "########", ".######.", "..#..#..",
];
const FLAME: Sprite = &[".#", "##", ".#"];

fn small(value: i32) -> f32 {
    i16::try_from(value).map_or_default(f32::from)
}

pub(super) fn player_column(span: Span) -> f32 {
    f32::from(span.cols() / PLAYER_SHARE)
}

fn outline(column: i32, row: i32, left: f32, top: f32, out: &mut Vec<Dot>) {
    out.push(Dot {
        column: left,
        row: top,
        ink: Ink::Faint,
        size: SIDE,
    });
    let solid = |dx: i32, dy: i32| tile(column + dx, row + dy) == Tile::Block;
    let far = SIDE - PIXEL;
    for step in (0u8..6).map(|step| f32::from(step) * PIXEL) {
        let edges = [
            (solid(-1, 0), 0.0, step),
            (solid(1, 0), far, step),
            (solid(0, -1), step, 0.0),
            (solid(0, 1), step, far),
        ];
        out.extend(
            edges
                .into_iter()
                .filter(|(joined, _, _)| !joined)
                .map(|(_, dx, dy)| pixel(left + dx, top + dy, Ink::Bright)),
        );
    }
}

pub(super) fn level(rider: &Rider, span: Span, out: &mut Vec<Dot>) {
    out.extend(
        span.columns(BLEED)
            .map(|column| Dot::whole(column, FLOOR, Ink::Lit)),
    );
    out.extend(span.columns(BLEED).flat_map(|column| {
        [column, column + PIXEL].map(|column| pixel(column, CEILING_ROW, Ink::Faint))
    }));
    let home = player_column(span);
    let first = rider.x.div_euclid(BLOCK) - i32::from(span.cols() / PLAYER_SHARE) / 3 - 2;
    let last = first + i32::from(span.cols()) / 3 + 4;
    let camera = rider.x.div_euclid(UNITS_PER_PIXEL);
    for column in first..=last {
        let left = home + small(column * (BLOCK / UNITS_PER_PIXEL) - camera) * PIXEL;
        for (row, line) in (0i32..).zip(0u8..).take(HEIGHT) {
            let top = 1.0 + f32::from(line) * SIDE;
            let (sprite, ink) = match tile(column, row) {
                Tile::Empty => continue,
                Tile::Block => {
                    outline(column, row, left, top, out);
                    continue;
                }
                Tile::Spike => (SPIKE, Ink::Bright),
                Tile::Fang => (FANG, Ink::Bright),
                Tile::Ring => (RING, Ink::Player),
                Tile::Pad => (PAD, Ink::Player),
                Tile::Ship | Tile::Cube | Tile::Flip => (PORTAL, Ink::Lit),
            };
            sprite::paint(sprite, left, top, ink, out);
        }
    }
}

fn cube(rider: &Rider, left: f32, top: f32, out: &mut Vec<Dot>) {
    let turn = f32::from(rider.airborne) / f32::from(JUMP_TICKS) * PI;
    let turn = if rider.flipped { -turn } else { turn };
    let (sin, cos) = turn.sin_cos();
    for y in -REACH..REACH {
        for x in -REACH..REACH {
            let (across, down) = (
                (f32::from(x) + PIXEL) * PIXEL,
                (f32::from(y) + PIXEL) * PIXEL,
            );
            let turned = (across * cos + down * sin, down * cos - across * sin);
            let radius = turned.0.abs().max(turned.1.abs());
            if (EDGE..RIM).contains(&radius) || radius < EYE {
                out.push(pixel(
                    left + HALF + f32::from(x) * PIXEL,
                    top + HALF + f32::from(y) * PIXEL,
                    Ink::Player,
                ));
            }
        }
    }
}

pub(super) fn rider(rider: &Rider, span: Span, out: &mut Vec<Dot>) {
    let left = player_column(span);
    let rise = small(rider.altitude().div_euclid(UNITS_PER_PIXEL)) * PIXEL;
    let top = FLOOR - SIDE - rise;
    match rider.form {
        Form::Cube => cube(rider, left, top, out),
        Form::Ship => {
            sprite::paint(SHIP, left - PIXEL, top, Ink::Player, out);
            if rider.rises() {
                sprite::paint(FLAME, left - HALF, top + 1.0, Ink::Lit, out);
            }
        }
    }
}

pub(super) fn percent(rider: &Rider) -> u32 {
    let done = i64::from(rider.x) * 100 / (i64::from(length()) * i64::from(BLOCK));
    u32::try_from(done.clamp(0, 100)).unwrap_or_default()
}

pub(super) fn progress(rider: &Rider, span: Span, out: &mut Vec<Dot>) {
    let width = span.cols() / BAR_SHARE;
    let start = (span.cols() - width) / 2;
    let done = i64::from(percent(rider)) * i64::from(width) / 100;
    out.extend((0..width).map(|at| Dot {
        size: PIXEL,
        ..Dot::whole(
            f32::from(start + at),
            BAR_ROW,
            if i64::from(at) < done {
                Ink::Bright
            } else {
                Ink::Faint
            },
        )
    }));
}

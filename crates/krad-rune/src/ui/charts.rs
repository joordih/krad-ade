use super::theme::{color, wash};
use rune::{canvas, El, LineCap, Path, Shape};
use std::f32::consts::{FRAC_PI_2, TAU};

pub(crate) fn fraction(value: u64, total: u64) -> f32 {
    if total == 0 {
        return 0.;
    }
    let units = u128::from(value.min(total)) * 10_000 / u128::from(total);
    f32::from(u16::try_from(units).unwrap_or_default()) / 10_000.
}

pub(crate) fn ring(parts: &[(f32, u32)], size: f32) -> El {
    let start = -FRAC_PI_2;
    // Rune strokes are in logical pixels even when the path has a view box.
    let center = size * 0.5;
    let stroke = (size * 0.1).max(1.7);
    let arc = |a, b| Path::arc([center, center], center - stroke * 0.5, a, b);
    let mut shape = Shape::new().stroke_path(
        &arc(start, start + TAU),
        stroke,
        LineCap::Butt,
        wash().alpha(0.24),
    );
    let mut angle = start;
    for &(share, tint) in parts {
        if share <= 0. {
            continue;
        }
        let end = angle + share * TAU;
        let gap = if share >= 1. {
            0.
        } else {
            0.02_f32.min((end - angle) * 0.1)
        };
        shape = shape.stroke_path(
            &arc(angle + gap, end - gap),
            stroke,
            LineCap::Butt,
            color(tint),
        );
        angle = end;
    }
    canvas(shape).size(size, size)
}

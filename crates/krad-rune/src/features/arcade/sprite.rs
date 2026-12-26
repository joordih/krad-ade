use super::board::{Dot, Ink};

pub(super) const PIXEL: f32 = 0.5;
const FILLED: u8 = b'#';

pub(super) type Sprite = &'static [&'static str];

pub(super) fn snapped(position: f32) -> f32 {
    (position / PIXEL).floor() * PIXEL
}

pub(super) const fn pixel(column: f32, row: f32, ink: Ink) -> Dot {
    Dot {
        column,
        row,
        ink,
        size: PIXEL,
    }
}

pub(super) fn paint(sprite: Sprite, left: f32, top: f32, ink: Ink, out: &mut Vec<Dot>) {
    let (left, top) = (snapped(left), snapped(top));
    for (line, y) in sprite.iter().zip(0u8..) {
        let filled = line
            .bytes()
            .zip(0u8..)
            .filter(|(byte, _)| *byte == FILLED)
            .map(|(_, x)| pixel(left + f32::from(x) * PIXEL, top + f32::from(y) * PIXEL, ink));
        out.extend(filled);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_sprite_paints_only_its_filled_pixels_on_the_fine_grid() {
        let mut out = Vec::new();
        paint(&["#.", ".#"], 3.3, 2., Ink::Player, &mut out);
        assert_eq!(
            out,
            [pixel(3., 2., Ink::Player), pixel(3.5, 2.5, Ink::Player)]
        );
    }
}

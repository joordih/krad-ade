use crate::features::chat::count_f32;

pub(super) const THUMB: f32 = 18.;
const DOT_FLOOR: f32 = 0.12;
const DOT_SPREAD: f32 = 0.78;
const DOT_FADE: f32 = 0.2;
const DOT_DIM: f32 = 0.19;
const DOT_BRIGHT: f32 = 0.82;
const HASH_MIX_COLUMN: u32 = 0x9E37_79B9;
const HASH_MIX_ROW: u32 = 0x85EB_CA6B;
const HASH_FOLD: u32 = 15;
const HASH_BUCKETS: u16 = 1000;

pub(super) fn level_share(step: usize, steps: usize) -> f32 {
    match steps {
        0 => 0.,
        1 => 1.,
        _ => count_f32(step.min(steps - 1)) / count_f32(steps - 1),
    }
}

pub(super) fn thumb_left(share: f32, track: f32) -> f32 {
    share.clamp(0., 1.) * (track - THUMB).max(0.)
}

pub(super) fn fill_width(share: f32, track: f32) -> f32 {
    thumb_left(share, track) + THUMB
}

pub(super) fn pointer_share(x: f32, track: f32) -> f32 {
    let travel = track - THUMB;
    if travel <= 0. {
        return 0.;
    }
    ((x - THUMB / 2.) / travel).clamp(0., 1.)
}

pub(super) fn nearest_step(share: f32, steps: usize) -> usize {
    let gap = |step: &usize| (level_share(*step, steps) - share).abs();
    (0..steps)
        .min_by(|left, right| gap(left).total_cmp(&gap(right)))
        .unwrap_or_default()
}

fn scatter(column: u16, row: u16) -> f32 {
    let mixed =
        u32::from(column).wrapping_mul(HASH_MIX_COLUMN) ^ u32::from(row).wrapping_mul(HASH_MIX_ROW);
    let bucket = (mixed ^ (mixed >> HASH_FOLD)) % u32::from(HASH_BUCKETS);
    f32::from(u16::try_from(bucket).unwrap_or_default()) / f32::from(HASH_BUCKETS)
}

pub(super) fn dot_alpha(column: u16, row: u16, along: f32, strength: f32) -> f32 {
    let glow = along * strength.clamp(0., 1.);
    let density = DOT_SPREAD.mul_add(glow, DOT_FLOOR);
    let presence = ((density - scatter(column, row)) / DOT_FADE).clamp(0., 1.);
    presence * (DOT_BRIGHT - DOT_DIM).mul_add(glow, DOT_DIM)
}

#[cfg(test)]
mod tests {
    use super::*;

    const TRACK: f32 = 280.;

    #[test]
    fn the_thumb_goes_from_edge_to_edge_and_the_fill_ends_with_it() {
        assert!(thumb_left(0., TRACK).abs() < f32::EPSILON);
        assert!((thumb_left(1., TRACK) - (TRACK - THUMB)).abs() < f32::EPSILON);
        assert!((fill_width(1., TRACK) - TRACK).abs() < f32::EPSILON);
        assert!((fill_width(0., TRACK) - THUMB).abs() < f32::EPSILON);
    }

    #[test]
    fn pressing_the_middle_of_the_thumb_of_a_level_chooses_it() {
        for steps in 1..=7 {
            for step in 0..steps {
                let middle = thumb_left(level_share(step, steps), TRACK) + THUMB / 2.;
                assert_eq!(nearest_step(pointer_share(middle, TRACK), steps), step);
            }
        }
    }

    #[test]
    fn a_pointer_outside_the_track_stays_at_its_ends() {
        assert!(pointer_share(-50., TRACK).abs() < f32::EPSILON);
        assert!((pointer_share(900., TRACK) - 1.).abs() < f32::EPSILON);
        assert!(pointer_share(10., THUMB).abs() < f32::EPSILON);
        assert_eq!(nearest_step(0.5, 0), 0);
    }

    #[test]
    fn dots_get_brighter_with_the_level_without_jumps() {
        let glow = |strength| {
            (0..40)
                .map(|column| dot_alpha(column, 1, f32::from(column) / 39., strength))
                .sum::<f32>()
        };
        assert!(glow(1.) > glow(0.5));
        assert!(glow(0.5) > glow(0.));
        assert!((glow(0.51) - glow(0.5)).abs() < 1.);
    }
}

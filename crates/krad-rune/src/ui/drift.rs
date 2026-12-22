use rune::{Beat, Easing, Sequence};
use std::sync::LazyLock;

const BASE: f64 = 5.;
const ORIGIN: Beat = Beat::new(0.);
const PEAK: Beat = Beat::new(BASE).translate(3., -4.);
static FIRST: [Beat; 3] = [ORIGIN, PEAK, Beat::new(2. * BASE)];
static SHIFTED: LazyLock<[[Beat; 4]; 7]> = LazyLock::new(|| [1_u8, 2, 3, 4, 5, 6, 7].map(shifted));

fn split(t: f32, a: f32, b: f32) -> [f32; 5] {
    let mix = |x: f32, y: f32| (y - x).mul_add(t, x);
    let left = mix(0., a);
    let middle = mix(a, b);
    let right = mix(b, 1.);
    let before = mix(left, middle);
    let after = mix(middle, right);
    [left, before, mix(before, after), after, right]
}

fn shifted(index: u8) -> [Beat; 4] {
    let offset = f64::from(index);
    let seconds = f32::from(index);
    let phase = seconds / (5. + seconds);
    let mut lo = 0_f32;
    let mut hi = 1_f32;
    for _ in 0..24 {
        let t = lo.midpoint(hi);
        if split(t, 0.42, 0.58)[2] < phase {
            lo = t;
        } else {
            hi = t;
        }
    }
    let t = lo.midpoint(hi);
    let [left_x, before_x, x, after_x, right_x] = split(t, 0.42, 0.58);
    let [_, before_y, y, after_y, _] = split(t, 0., 1.);
    let first = Easing::cubic(left_x / x, 0., before_x / x, before_y / y);
    let last = Easing::cubic(
        (after_x - x) / (1. - x),
        (after_y - y) / (1. - y),
        (right_x - x) / (1. - x),
        1.,
    );
    let start = ORIGIN.translate(3. * y, -4. * y);
    [
        start,
        PEAK.easing(last),
        Beat::new(2. * BASE + offset),
        Beat {
            at: 2. * (BASE + offset),
            ..start.easing(first)
        },
    ]
}

pub(super) fn sequence(index: usize) -> Sequence {
    let frames: &[Beat] = if index == 0 {
        &FIRST
    } else {
        &SHIFTED[index - 1]
    };
    Sequence::new(frames).repeating()
}

#[test]
fn staggered_nodes_follow_css_ease_in_out_across_the_loop_boundary() {
    for (index, beats) in (1_u8..=7).zip(SHIFTED.iter()) {
        let phase = f32::from(index) / (5. + f32::from(index));
        let height = beats[0].translate[0] / 3.;
        assert_eq!(beats[0].translate, beats[3].translate);
        for sample in 0_u8..=50 {
            let time = f32::from(sample) / 50.;
            let expected = Easing::EASE_IN_OUT.eval(time);
            let actual = if time < phase {
                height * beats[3].easing.eval(time / phase)
            } else {
                (1. - height).mul_add(beats[1].easing.eval((time - phase) / (1. - phase)), height)
            };
            assert!((actual - expected).abs() < 0.001);
        }
    }
}

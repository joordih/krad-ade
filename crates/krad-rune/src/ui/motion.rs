use rune::{edge, growth::GROWTH, Beat, Curve, Easing, El, GrowthSpec, Sequence, StreamEdge};
const fn stops(samples: [f32; 25]) -> [[f32; 2]; 25] {
    let mut result = [[0.; 2]; 25];
    let mut index = 0u8;
    while index < 25 {
        result[index as usize] = [index as f32 / 24., samples[index as usize]];
        index += 1;
    }
    result
}
const CRIT_STOPS: [[f32; 2]; 25] = stops([
    0.0, 0.045, 0.144, 0.264, 0.385, 0.496, 0.594, 0.677, 0.745, 0.801, 0.845, 0.881, 0.908, 0.93,
    0.947, 0.96, 0.969, 0.977, 0.983, 0.987, 0.99, 0.993, 0.995, 0.996, 1.0,
]);
const MORPH_STOPS: [[f32; 2]; 25] = stops([
    0.0, 0.042, 0.141, 0.266, 0.396, 0.519, 0.629, 0.722, 0.798, 0.858, 0.904, 0.939, 0.964, 0.982,
    0.993, 1.001, 1.005, 1.007, 1.008, 1.008, 1.007, 1.006, 1.005, 1.004, 1.0,
]);
const POP_STOPS: [[f32; 2]; 25] = stops([
    0.0, 0.042, 0.139, 0.262, 0.39, 0.511, 0.62, 0.712, 0.788, 0.849, 0.896, 0.931, 0.957, 0.976,
    0.988, 0.997, 1.002, 1.005, 1.006, 1.006, 1.006, 1.005, 1.005, 1.004, 1.0,
]);
pub(crate) const fn critical(seconds: f32) -> Curve {
    Curve::tween(seconds, Easing::Piecewise(&CRIT_STOPS))
}
pub(crate) const fn morph(seconds: f32) -> Curve {
    Curve::tween(seconds, Easing::Piecewise(&MORPH_STOPS))
}
pub(crate) const INSTANT: Curve = critical(0.127);
pub(crate) const SNAP: Curve = critical(318. / 1000.);
pub(crate) const SETTLE: Curve = critical(0.382);
pub(crate) const REFLOW: Curve = critical(0.509);
pub(crate) const GLIDE: Curve = critical(0.407);
pub(crate) const MORPH: Curve = morph(0.364);
pub(crate) const POP: Curve = Curve::tween(0.301, Easing::Piecewise(&POP_STOPS));
pub(crate) const ROLL: Curve = critical(0.458);
pub(crate) const DRIFT: Curve = critical(1.083);

pub(crate) const MORPH_EXIT: Curve = morph(0.263);
pub(crate) const GLIDE_EXIT: Curve = critical(0.331);
pub(crate) const SETTLE_EXIT: Curve = critical(0.305);
pub(crate) const PICKER: Curve = critical(0.152);
pub(crate) const FOLD: Curve = critical(0.254);

pub(crate) const WORD_FADE: f32 = 0.18;
pub(crate) const ANSWERS: GrowthSpec = GrowthSpec {
    spring: GROWTH,
    edge: StreamEdge {
        mask_max: 14.,
        shrink: 240.,
        word_fade: WORD_FADE,
        line_lag: false,
        ..edge::FEATHER
    },
};

pub(crate) fn writing(row: El, is_writing: bool, clearance: f32) -> El {
    if is_writing {
        row.adaptive_stream(clearance).streaming(true)
    } else {
        row
    }
}

pub(crate) fn bob() -> Sequence {
    const BOB: &[Beat] = &[
        Beat::new(0.).translate(0., 0.),
        Beat::new(1.2)
            .translate(0., -4.)
            .easing(Easing::EASE_IN_OUT),
        Beat::new(2.4).translate(0., 0.).easing(Easing::EASE_IN_OUT),
    ];
    Sequence::new(BOB).repeating()
}

pub(crate) fn profile_tab(panel: rune::El) -> rune::El {
    let fade = critical(0.3);
    panel
        .transition(rune::Transition::offset(0., 4.).combined(rune::Transition::opacity()))
        .transition_motion(fade, fade)
}

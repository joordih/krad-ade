use super::{col, el, ink, label, mono, row, El, Model, Phase, DIM, SOFT};
use rune::LoopSpec;

use crate::ui::motion::ROLL;
const WORD_STEP: f32 = 28.;
const LINE: f32 = 20.;
const SPIN: f64 = 0.8;
const DIGITS: &str = "0\n1\n2\n3\n4\n5\n6\n7\n8\n9";

pub(super) fn ring(size: f32, running: bool) -> El {
    let base = el()
        .size(size, size)
        .radius(size / 2.)
        .border(1.5, ink(0x003a_3a3a));
    if running {
        base.child(
            el().size(size / 2., 1.5)
                .absolute(size / 4., 0.)
                .fill(ink(SOFT)),
        )
        .looping(LoopSpec::rotation(SPIN))
    } else {
        base
    }
}

pub(super) fn counter(m: &Model) -> El {
    let tokens = 326 + m.visible / 4;
    let cents = 15 + m.visible / 16;
    let value = format!("{tokens} · $2.{cents:02}");
    let mut counter = row().h(LINE).ml(8.).items_center();
    for (index, ch) in value.chars().enumerate() {
        let item = if let Some(digit) = ch.to_digit(10).and_then(|d| u8::try_from(d).ok()) {
            let y = -LINE * f32::from(digit);
            el().size(8., LINE).clip_rounded(0.).child(
                mono(DIGITS, 13., SOFT)
                    .key(index.to_string())
                    .w(8.)
                    .wrap()
                    .absolute(0., y)
                    .frame_motion(ROLL),
            )
        } else if ch.is_whitespace() {
            el().w(4.)
        } else {
            mono(ch.to_string(), 13., SOFT).px(2.)
        };
        counter = counter.child(item);
    }
    counter
}

pub(super) fn reel(key: &'static str, words: &[&str], index: usize, size: f32) -> El {
    let offset = -WORD_STEP * f32::from(u8::try_from(index).unwrap_or_default());
    let mut strip = col()
        .key(key)
        .gap(WORD_STEP - LINE)
        .absolute(0., offset)
        .frame_motion(ROLL);
    for word in words {
        strip = strip.child(label(*word, size, DIM).h(LINE));
    }
    el().h(LINE).grow(1.).clip_rounded(0.).child(strip)
}

pub(super) fn working(m: &Model) -> El {
    let index = usize::from(m.elapsed >= 0.9) + usize::from(m.elapsed >= 1.8);
    let words = ["Thinking", "Reading bus.rs", "Editing bus.rs"];
    row()
        .items_center()
        .h(LINE)
        .gap(10.)
        .child(ring(
            12.,
            matches!(m.phase, Phase::Working | Phase::Streaming),
        ))
        .child(reel("working", &words, index, 14.))
}

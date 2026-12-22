use crate::{
    ui::{label, INK, MUTED, SECONDARY, SELECTED, SURFACE},
    State,
};
use rune::{col, color::Color, el, row, text, Curve, Cx, Easing, El, TextStyle};

use crate::ui::motion::{DRIFT, GLIDE, INSTANT, MORPH, POP, REFLOW, ROLL, SETTLE, SNAP};
struct Token {
    name: &'static str,
    spec: &'static str,
    settles: &'static str,
    purpose: &'static str,
    curve: Curve,
}
const TOKENS: [Token; 9] = [
    Token {
        name: "instant",
        spec: "0.10",
        settles: "127 ms",
        purpose: "Pointer-tied: drag follow, list highlight",
        curve: INSTANT,
    },
    Token {
        name: "snap",
        spec: "0.25",
        settles: "318 ms",
        purpose: "Small controls: tab pill, toggles, indicators",
        curve: SNAP,
    },
    Token {
        name: "settle",
        spec: "0.30",
        settles: "382 ms",
        purpose: "Default state change, panel faces",
        curve: SETTLE,
    },
    Token {
        name: "reflow",
        spec: "0.40",
        settles: "509 ms",
        purpose: "Siblings closing a gap, containers resizing",
        curve: REFLOW,
    },
    Token {
        name: "glide",
        spec: "0.32",
        settles: "407 ms",
        purpose: "Sidebar, sheets, pages travelling",
        curve: GLIDE,
    },
    Token {
        name: "morph",
        spec: "0.30 / .16",
        settles: "364 ms",
        purpose: "Composer into permission dock, chip into panel",
        curve: MORPH,
    },
    Token {
        name: "pop",
        spec: "0.25 / .15",
        settles: "301 ms",
        purpose: "Presses and confirmations, attention dot",
        curve: POP,
    },
    Token {
        name: "roll",
        spec: "0.36",
        settles: "458 ms",
        purpose: "Odometer digits, status word drums",
        curve: ROLL,
    },
    Token {
        name: "drift",
        spec: "0.85",
        settles: "1083 ms",
        purpose: "Slow reveals only, never utility UI",
        curve: DRIFT,
    },
];
const DETAILS:[(&str,&str);9]=[
("Streaming text","Adaptive drip: server batches of 32 to 100 ms smoothed into steady per-frame bytes. Never shows half-open Markdown. Drains in 90 ms when the turn ends."),
("Working label","A 140 pt light band sweeps the label at 145 pt/s. Status words roll in a drum: new word rises from below, old one leaves through the top, 8 pt feathered mask, width leads at 0.28 s."),
("Numbers","Token and cost counters roll per digit (roll spring, tabular figures). Elapsed times change at once, a digit rolling every second smears."),
("Tool groups","Fold open and shut on a 0.20 s critical spring. Height moves, content is clipped, never wiped with a mask."),
("Popovers","Grow from their trigger: scale 0.96, 0.12 s. Close instantly. The lit row slides between items in 0.10 s."),
("Dock","A permission or question takes the composer place: the box morphs height, faces cross-fade 140 ms in, 90 ms out."),
("Copy","Icon becomes a tick growing from 0.7 in 0.15 s, holds 2 s, swaps back instantly."),
("Arrivals","A prompt sent while you watch lands in place and glows once. History and first loads never animate in."),
("Surfaces","Dialog scale 0.96, 0.20 s in, 0.15 s out. Toast 0.30 / 0.25. Side panel 0.30. Queued prompts fly into the tray on 0.36."),
];
const WIDTH: f32 = 752.;
const NOTES: f32 = 520.;
const ROW: f32 = 44.;
const LINE: f32 = 20.;
const DOT: f32 = 12.;
const TRACK: f32 = 220.;
const NAME: f32 = 96.;
const SPEC: f32 = 100.;
const TIME: f32 = 90.;
const DESCRIPTION: f32 = WIDTH - NAME - SPEC - TIME - TRACK;
const TITLE:&str="rune_motion::tokens. Springs by duration and bounce, bounce 0 unless named. Click a row to play it.";
const RULES:&str="Exits run 10 to 25% shorter than entrances. Scale stays within 0.9 to 1.1, blur never above 4 pt and never on anything that moves. Nothing leaves at full opacity. With Reduce Motion every travel becomes a 0.18 s fade.";

#[derive(Default)]
pub(crate) struct Model {
    active: [bool; TOKENS.len()],
}

fn title(value: &'static str) -> El {
    text(value)
        .font(TextStyle::new(14., 500.).lh(LINE))
        .color(Color::srgb(INK))
}
fn divider() -> El {
    el().h(1.).w_full().fill(Color::srgb(0x23_2323))
}
fn heading(content: El) -> El {
    col()
        .child(row().items_center().h(28.).child(content))
        .child(el().h(1.).w_full().fill(Color::srgb(0x28_2828)))
}
const REDUCED_FADE: Curve = Curve::tween(0.18, Easing::EASE_IN_OUT);
const END: f32 = TRACK - DOT;

fn dot(x: f32) -> El {
    el().size(DOT, DOT)
        .radius(DOT / 2.)
        .fill(Color::srgb(INK))
        .absolute(x, (LINE - DOT) / 2.)
}

fn track(t: &Token, active: bool, reduced: bool) -> El {
    let track = el().size(TRACK, LINE).child(
        el().absolute(0., 9.)
            .size(TRACK, 1.)
            .fill(Color::srgb(0x28_2828)),
    );
    if reduced {
        let opacity = if active { 1. } else { 0. };
        return track
            .key("reduced-track")
            .child(
                dot(0.)
                    .key(format!("{}-origin", t.name))
                    .opacity(1. - opacity)
                    .opacity_motion(REDUCED_FADE),
            )
            .child(
                dot(END)
                    .key(t.name)
                    .opacity(opacity)
                    .opacity_motion(REDUCED_FADE),
            );
    }
    track.child(
        dot(if active { END } else { 0. })
            .key(t.name)
            .frame_motion(t.curve),
    )
}

fn token_row(i: usize, t: &'static Token, active: bool, reduced: bool) -> El {
    let values = row()
        .items_center()
        .h(ROW)
        .child(title(t.name).w(NAME))
        .child(crate::ui::tokens::mono(t.spec, 12.5, SECONDARY).w(SPEC))
        .child(crate::ui::tokens::mono(t.settles, 12.5, MUTED).w(TIME))
        .child(label(t.purpose, SECONDARY).w(DESCRIPTION).pr(16.).wrap());
    let content = row()
        .h(ROW - 1.)
        .child(values)
        .child(col().center().w(TRACK).child(track(t, active, reduced)));
    col()
        .key(t.purpose)
        .role("button")
        .press_on_return()
        .label(t.name)
        .focusable(true)
        .hover_fill(Color::srgba(0xffff_ff0a))
        .child(content)
        .child(divider())
        .on_press(move |s: &mut State| s.motion.active[i] = !s.motion.active[i])
}
fn table(s: &State, reduced: bool) -> El {
    let header = row()
        .child(label("Token", MUTED).w(NAME))
        .child(label("Spring", MUTED).w(SPEC))
        .child(label("Settles", MUTED).w(TIME))
        .child(label("Used for", MUTED));
    let mut rows = col().w(WIDTH).child(heading(header));
    for (i, t) in TOKENS.iter().enumerate() {
        rows = rows.child(token_row(i, t, s.motion.active[i], reduced));
    }
    rows.child(label(RULES, MUTED).mt(14.).w(WIDTH).wrap())
}
fn details() -> El {
    let mut list = col()
        .w(NOTES)
        .child(heading(label("Microinteractions in session-view", MUTED)));
    for (name, value) in DETAILS {
        let copy = text(value)
            .font(TextStyle::new(13., 400.).lh(19.))
            .color(Color::srgb(SECONDARY))
            .w(372.)
            .wrap();
        list = list
            .child(
                row()
                    .gap(16.)
                    .py(10.)
                    .child(title(name).w(132.))
                    .child(copy),
            )
            .child(divider());
    }
    list
}
pub(crate) fn view(s: &State, cx: &mut Cx<State>) -> El {
    let play = el()
        .key("play-all")
        .role("button")
        .press_on_return()
        .label("Play all")
        .focusable(true)
        .center()
        .px(12.)
        .h(32.)
        .radius(6.)
        .fill(Color::srgb(SELECTED))
        .child(
            text("Play all")
                .font(TextStyle::new(14., 400.))
                .color(Color::srgb(INK)),
        )
        .on_press(|s: &mut State| {
            let next = !s.motion.active.contains(&true);
            s.motion.active.fill(next);
        });
    let bar = row()
        .gap(16.)
        .child(
            text("Motion")
                .mt(4.)
                .font(TextStyle::new(20., 600.).lh(LINE))
                .color(Color::srgb(INK)),
        )
        .child(
            text(TITLE)
                .mt(6.)
                .font(TextStyle::new(14., 400.).lh(LINE))
                .color(Color::srgb(MUTED)),
        )
        .child(el().grow(1.))
        .child(play);
    col()
        .w_full()
        .h_full()
        .fill(Color::srgb(SURFACE))
        .px(56.)
        .py(48.)
        .gap(28.)
        .child(bar)
        .child(
            row()
                .gap(56.)
                .child(table(s, cx.is_reduced_motion()))
                .child(details()),
        )
}

#[test]
fn exported_curves_match_presented_positions() {
    use crate::{test_support::scene, Page};
    const SUBPIXELS: f32 = 64.;
    let reference = include_str!("../../../../design/rune/redesign/RuneMotion.dc.html");
    for token in &TOKENS {
        let mut rt = scene(Page::Motion);
        let curve = match token.name {
            "morph" => "--morph:linear(",
            "pop" => "--pop:linear(",
            _ => "--crit:linear(",
        };
        let samples: Vec<_> = reference
            .split_once(curve)
            .and_then(|(_, values)| values.split_once(')'))
            .map_or_else(Vec::new, |(values, _)| {
                values
                    .split(',')
                    .filter_map(|n| n.parse::<f32>().ok())
                    .collect()
            });
        assert_eq!(samples.len(), 25);
        let duration = token
            .settles
            .trim_end_matches(" ms")
            .parse::<f64>()
            .unwrap_or_default()
            / 1000.;
        let left = rt.presented(token.name).map_or(f32::NAN, |(b, _)| b[0]);
        rt.update(|s, _| s.motion.active.fill(true));
        rt.frame(0.);
        for (i, sample) in samples.iter().enumerate() {
            if i > 0 {
                rt.frame(duration / 24.);
            }
            let distance = rt
                .presented(token.name)
                .map_or(f32::NAN, |(b, _)| b[0] - left);

            let expected = (sample * (TRACK - DOT) * SUBPIXELS).round() / SUBPIXELS;
            assert!(
                (distance - expected).abs() < 0.001,
                "{} sample {i}: expected {expected}, presented {distance}",
                token.name
            );
        }
    }
}

#[test]
fn reduced_motion_crossfades_both_endpoints_in_180ms() {
    use crate::{test_support::scene, Page};
    let mut rt = scene(Page::Motion);
    rt.set_system_reduced_motion(true);
    rt.frame(0.);
    for _ in 0..30 {
        rt.frame(1. / 60.);
    }
    for active in [true, false] {
        rt.update(|s, _| s.motion.active.fill(active));
        rt.frame(0.);
        for (elapsed, progress) in [(0., 0.), (0.09, 0.5), (0.09, 1.)] {
            rt.frame(elapsed);
            let expected = if active { progress } else { 1. - progress };
            for token in &TOKENS {
                let (left, from) = rt
                    .presented(&format!("{}-origin", token.name))
                    .unwrap_or_default();
                let (right, to) = rt.presented(token.name).unwrap_or_default();
                assert!((right[0] - left[0] - END).abs() < 0.01);
                assert!(
                    (to - expected).abs() < 0.01,
                    "{} expected {expected}, got {to}",
                    token.name
                );
                assert!(
                    (from + to - 1.).abs() < 0.01,
                    "{} expected {expected}, from {from}, to {to}",
                    token.name
                );
            }
        }
    }
}

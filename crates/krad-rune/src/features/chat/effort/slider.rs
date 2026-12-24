use super::scale::{
    dot_alpha, fill_width, level_share, nearest_step, pointer_share, thumb_left, THUMB,
};
use crate::{
    features::chat::{count_f32, SURFACE},
    ui::tokens::{ink, label, DIM, FG},
    State,
};
use krad_domain::Effort;
use rune::{
    canvas, col, el, row, Color, Curve, Drag, El, Phase, Shadow, Shape, TextStyle, Transition, Tx,
};
use std::f32::consts::FRAC_PI_2;

const WIDTH: f32 = 312.;
const PADDING: f32 = 16.;
const TRACK_HEIGHT: f32 = 26.;
const RADIUS: f32 = 6.;
const DOT: f32 = 3.;
const DOT_PITCH: f32 = 7.;
const DOT_TOP: f32 = 5.;
const DOT_ROWS: u16 = 3;
const DOT_ROW_PITCH: f32 = 6.;
const DOT_RADIUS: f32 = 1.;
const ACCENT: u32 = 0x3b_5cf6;
const TRACK_WASH: f32 = 0.08;
const FILL_LOW: f32 = 0.19;
const FILL_TONE: f32 = 0.35;
const UNSET_FILL: f32 = 0.5;
const TITLE: &str = "Effort";
const UNSET: &str = "Default";
const LOW_END: &str = "Lighter, quicker";
const HIGH_END: &str = "Deeper, slower";

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Change {
    Held(f32),
    Released,
    Chosen(Effort),
}

#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Slide {
    held: Option<f32>,
    chosen: Option<Effort>,
}

impl Slide {
    pub(crate) fn apply(&mut self, change: Change) -> Option<Effort> {
        match change {
            Change::Held(share) => {
                self.held = Some(share);
                None
            }
            Change::Released => {
                self.held = None;
                None
            }
            Change::Chosen(effort) => {
                self.held = None;
                self.chosen = Some(effort);
                Some(effort)
            }
        }
    }
}

type Act = fn(&mut State, Change, &mut Tx);

#[derive(Clone, Copy)]
pub(crate) struct Slider<'a> {
    pub(crate) track: &'static str,
    pub(crate) stop: &'static str,
    pub(crate) levels: &'a [Effort],
    pub(crate) effort: Option<Effort>,
    pub(crate) slide: Slide,
    pub(crate) act: Act,
}

impl Slider<'_> {
    fn current(&self) -> Option<Effort> {
        self.slide.chosen.or(self.effort)
    }

    fn step(&self) -> Option<usize> {
        let current = self.current()?;
        self.levels.iter().position(|level| *level == current)
    }

    fn share(&self) -> f32 {
        self.slide
            .held
            .unwrap_or_else(|| level_share(self.step().unwrap_or_default(), self.levels.len()))
    }

    fn shown(&self) -> Option<Effort> {
        let Some(share) = self.slide.held else {
            return self.current();
        };
        self.levels
            .get(nearest_step(share, self.levels.len()))
            .copied()
    }

    pub(crate) fn view(self, available: f32) -> El {
        let width = WIDTH.min(available);
        card(width)
            .child(self.header())
            .child(self.track(width - 2. * PADDING))
            .child(
                row()
                    .child(label(LOW_END, 12., DIM))
                    .child(el().grow(1.))
                    .child(label(HIGH_END, 12., DIM)),
            )
    }

    fn header(&self) -> El {
        let name = self.shown().map_or(UNSET, Effort::label);
        row()
            .gap(6.)
            .center_y()
            .child(label(TITLE, 14., DIM))
            .child(
                label(name, 14., FG)
                    .font(TextStyle::new(14., 600.).lh(20.))
                    .nowrap()
                    .key(format!("{}-level", self.track)),
            )
    }

    fn track(&self, width: f32) -> El {
        let levels = self.levels.to_vec();
        let current = self.current();
        let act = self.act;
        let share = self.share();
        let unset = self.shown().is_none();
        let step = self.step().unwrap_or_default();
        let last = levels.len().saturating_sub(1);
        let stops = levels.iter().enumerate().map(|(index, _)| {
            el().key(format!("{}-{index}", self.stop))
                .absolute(thumb_left(level_share(index, levels.len()), width), 0.)
                .size(THUMB, TRACK_HEIGHT)
        });
        let track = el()
            .key(self.track)
            .size(width, TRACK_HEIGHT)
            .radius(RADIUS)
            .fill(crate::ui::theme::wash().alpha(TRACK_WASH))
            .child(fill(share, width, unset))
            .child(thumb(share, width))
            .children(stops)
            .role("slider")
            .label(TITLE)
            .a11y_value(self.shown().map_or(UNSET, Effort::label))
            .range_value(position(step), 0., position(last))
            .range_step(1.)
            .focusable(true);
        let track = match self.shown() {
            Some(effort) => track.help(effort.meaning()),
            None => track,
        };
        let stepped = levels.clone();
        let limits = levels.clone();
        track
            .on_step(move |s: &mut State, delta, tx| {
                let delta = isize::try_from(delta).unwrap_or_default();
                let next = match current {
                    Some(_) => step.saturating_add_signed(delta).min(last),
                    None => step,
                };
                choose(s, act, current, stepped.get(next), tx);
            })
            .on_step_limit(move |s: &mut State, end, tx| {
                let limit = if end { limits.last() } else { limits.first() };
                choose(s, act, current, limit, tx);
            })
            .on_drag(move |s: &mut State, drag: &mut Drag, tx| {
                if drag.cancelled() {
                    act(s, Change::Released, tx);
                    return;
                }
                let share = pointer_share(drag.x, drag.w);
                if drag.phase == Phase::Up {
                    let level = levels.get(nearest_step(share, levels.len()));
                    choose(s, act, current, level, tx);
                } else {
                    act(s, Change::Held(share), tx);
                }
            })
    }
}

fn position(step: usize) -> f64 {
    f64::from(count_f32(step))
}

fn choose(s: &mut State, act: Act, current: Option<Effort>, level: Option<&Effort>, tx: &mut Tx) {
    let change = match level {
        Some(level) if current != Some(*level) => Change::Chosen(*level),
        _ => Change::Released,
    };
    act(s, change, tx);
}

fn card(width: f32) -> El {
    col()
        .w(width)
        .padding(PADDING)
        .gap(10.)
        .radius(8.)
        .fill(ink(SURFACE))
        .border(1., crate::ui::theme::wash().alpha(0.1))
        .hit()
        .transition(Transition::scale(0.96))
        .transition_motion(crate::ui::motion::PICKER, Curve::linear(0.))
        .box_shadow(Shadow {
            y: 16.,
            blur: 48.,
            spread: -6.,
            color: Color::BLACK.alpha(0.60),
            ..Shadow::default()
        })
}

fn thumb(share: f32, track: f32) -> El {
    el().absolute(thumb_left(share, track), 0.)
        .size(THUMB, TRACK_HEIGHT)
        .radius(RADIUS)
        .fill(ink(FG))
        .frame_motion(crate::ui::widgets::SETTLE)
}

fn fill(share: f32, track: f32, unset: bool) -> El {
    let low = ink(ACCENT).alpha(FILL_LOW);
    let high = ink(ACCENT).alpha((1. - FILL_TONE).mul_add(share, FILL_TONE));
    el().absolute(0., 0.)
        .size(fill_width(share, track), TRACK_HEIGHT)
        .clip_rounded(RADIUS)
        .linear_gradient(FRAC_PI_2, [(0., low), (1., high)])
        .opacity(if unset { UNSET_FILL } else { 1. })
        .frame_motion(crate::ui::widgets::SETTLE)
        .child(
            canvas(dots(share, track))
                .absolute(0., 0.)
                .size(track, TRACK_HEIGHT),
        )
}

fn dots(share: f32, track: f32) -> Shape {
    let mut drawing = Shape::new();
    for column in 0_u16.. {
        let left = f32::from(column).mul_add(DOT_PITCH, DOT_PITCH / 2.);
        if left + DOT > track {
            break;
        }
        for row in 0..DOT_ROWS {
            let alpha = dot_alpha(column, row, left / track, share);
            if alpha > 0. {
                let top = f32::from(row).mul_add(DOT_ROW_PITCH, DOT_TOP);
                drawing = drawing.rounded_rect(
                    [left, top, DOT, DOT],
                    DOT_RADIUS,
                    Color::WHITE.alpha(alpha),
                );
            }
        }
    }
    drawing
}

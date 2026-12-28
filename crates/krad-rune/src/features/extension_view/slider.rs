use super::labels::LabelText;
use super::motion::{KeyMove, SliderMotion};
use super::{key_of, OpenId, SlideInput};
use crate::ui::text_scale::label_offset;
use crate::ui::theme;
use crate::ui::widgets::{c, font, FAINT, MUTED};
use crate::State;
use krad_extensions::api::view::{Slider, SliderLabels, ViewEvent};
use krad_extensions::api::NodeKey;
use krad_palette::tokens::{LINE_2XS, SPACE_0_5, TEXT_2XS};
use rune::{col, el, row, spacer, text, Color, Drag, El, Live, LiveText, Phase, Tx};
use std::time::{Duration, Instant};

const ACCENT: u32 = 0x3b_5cf6;
const HIT_HEIGHT: f32 = 24.;
const TRACK_HEIGHT: f32 = 4.;
const TRACK_TOP: f32 = (HIT_HEIGHT - TRACK_HEIGHT) / 2.;
const TRACK_WASH: f32 = 0.14;
const KNOB: f32 = 12.;
const KNOB_TOP: f32 = (HIT_HEIGHT - KNOB) / 2.;
const KNOB_RING: f32 = 0.2;
const LEFT_EDGE: (f32, f32) = (0., 0.5);

pub(super) struct SliderState {
    motion: SliderMotion,
    labels: LabelText,
    width: f32,
    value: Live<f32>,
    fill: Live<f32>,
    knob: Live<[f32; 2]>,
    knob_opacity: Live<f32>,
    start: LiveText,
    end: LiveText,
}

#[allow(clippy::cast_possible_truncation)]
const fn narrow(value: f64) -> f32 {
    value as f32
}

impl SliderState {
    pub(super) fn new(spec: Slider, now: Instant) -> Self {
        let mut state = Self {
            motion: SliderMotion::new(spec, now),
            labels: LabelText::default(),
            width: 0.,
            value: Live::new(0.),
            fill: Live::new(0.),
            knob: Live::new([0., 0.]),
            knob_opacity: Live::new(0.),
            start: LiveText::new(""),
            end: LiveText::new(""),
        };
        state.refresh(now);
        state
    }

    pub(super) fn receive(&mut self, spec: Slider, now: Instant) {
        self.motion.receive(spec, now);
        self.labels.forget();
        self.refresh(now);
    }

    pub(super) fn refresh(&mut self, now: Instant) {
        let value = self.motion.value_at(now);
        let share = narrow(self.motion.fraction_at(now));
        self.value.set(narrow(value));
        self.fill.set(share);
        self.knob.set([share * self.width, 0.]);
        if self.labels.update(&self.motion.spec, value) {
            self.start
                .set(self.labels.start.as_deref().unwrap_or_default());
            self.end.set(self.labels.end.as_deref().unwrap_or_default());
        }
    }

    pub(super) fn next_step(&self, now: Instant) -> Option<Duration> {
        self.motion.next_step(now)
    }

    pub(super) fn apply(&mut self, input: SlideInput, now: Instant) -> Option<ViewEvent> {
        let event = match input {
            SlideInput::Press(share) => self.motion.press(share, now),
            SlideInput::Move(share) => self.motion.drag(share, now),
            SlideInput::Release(share) => {
                let last = self.motion.drag(share, now);
                self.motion.release().or(last)
            }
            SlideInput::Cancel => {
                self.motion.cancel();
                None
            }
            SlideInput::Key(step) => self.motion.key(step, now),
            SlideInput::Width(width) => {
                self.width = width;
                self.knob_opacity.set(if width > 0. { 1. } else { 0. });
                None
            }
        };
        self.refresh(now);
        event
    }

    fn spoken(&self) -> String {
        let shown = [self.labels.start.as_deref(), self.labels.end.as_deref()];
        shown.into_iter().flatten().collect::<Vec<_>>().join(" ")
    }

    pub(super) fn view(&self, view: OpenId, key: &NodeKey) -> El {
        let spec = &self.motion.spec;
        let is_enabled = self.motion.is_enabled();
        let fill = theme::color(if is_enabled { ACCENT } else { FAINT });
        let track = el()
            .absolute(0., TRACK_TOP)
            .w_full()
            .h(TRACK_HEIGHT)
            .clip_rounded(TRACK_HEIGHT / 2.)
            .fill(theme::wash().alpha(TRACK_WASH))
            .child(
                el().w_full()
                    .h(TRACK_HEIGHT)
                    .origin(LEFT_EDGE.0, LEFT_EDGE.1)
                    .live_w_frac(&self.fill)
                    .fill(fill),
            );
        let mut hit = el()
            .key(key_of(view, key))
            .w_full()
            .h(HIT_HEIGHT)
            .role("slider")
            .label(spec.action.to_string())
            .a11y_value(self.spoken())
            .range_value(f64::from(self.value.get()), spec.min, spec.max)
            .live_range_value(&self.value)
            .disabled(!is_enabled)
            .child(track);
        if is_enabled {
            hit = operated(hit.child(self.knob()), view, key);
        }
        let measured = key.clone();
        let hit = hit.on_layout_tx(move |s: &mut State, [_, _, width, _], tx| {
            s.home
                .slide_extension(view, &measured, SlideInput::Width(width), tx);
        });
        if spec.labels == SliderLabels::None {
            return hit;
        }
        let ink = if is_enabled { MUTED } else { FAINT };
        col()
            .key(format!("{}-labelled", key_of(view, key)))
            .w_full()
            .min_w(0.)
            .child(hit)
            .child(
                row()
                    .mt(-SPACE_0_5)
                    .child(reading(&self.start, ink))
                    .child(spacer())
                    .child(reading(&self.end, ink)),
            )
    }

    fn knob(&self) -> El {
        el().absolute(-KNOB / 2., KNOB_TOP)
            .size(KNOB, KNOB)
            .radius(KNOB / 2.)
            .fill(Color::WHITE)
            .border(1., Color::BLACK.alpha(KNOB_RING))
            .live_offset(&self.knob)
            .live_opacity(&self.knob_opacity)
    }

    #[cfg(test)]
    pub(super) fn readings(&self) -> (String, String) {
        (self.start.get().to_string(), self.end.get().to_string())
    }
}

fn reading(shown: &LiveText, ink: u32) -> El {
    text(shown.get().to_string())
        .font(font(TEXT_2XS, 400.).lh(LINE_2XS))
        .color(c(ink))
        .offset(0., label_offset(TEXT_2XS))
        .nowrap()
        .live_text_reflow(shown)
}

fn operated(track: El, view: OpenId, key: &NodeKey) -> El {
    let (stepped, limited, dragged) = (key.clone(), key.clone(), key.clone());
    track
        .focusable(true)
        .range_step(1.)
        .on_step(move |s: &mut State, steps, tx| {
            let input = SlideInput::Key(KeyMove::Steps(steps));
            s.home.slide_extension(view, &stepped, input, tx);
        })
        .on_step_limit(move |s: &mut State, is_end, tx| {
            let end = if is_end { KeyMove::End } else { KeyMove::Start };
            s.home
                .slide_extension(view, &limited, SlideInput::Key(end), tx);
        })
        .on_drag(move |s: &mut State, drag: &mut Drag, tx: &mut Tx| {
            let share = f64::from(drag.x / drag.w.max(1.));
            let input = match drag.phase {
                _ if drag.cancelled() => SlideInput::Cancel,
                Phase::Down => SlideInput::Press(share),
                Phase::Move => SlideInput::Move(share),
                Phase::Up => SlideInput::Release(share),
            };
            s.home.slide_extension(view, &dragged, input, tx);
        })
}

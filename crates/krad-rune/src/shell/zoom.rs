use crate::State;
use krad_domain::ScaleStep;
use rune::{El, GesturePhase, MagnifyEvent, Tx, WheelEvent};

const STEP_TRAVEL: f32 = 24.;
const PINCH_POINTS: f32 = 200.;

#[derive(Default)]
pub(super) struct Wheel {
    travel: f32,
}

impl Wheel {
    fn moved(&mut self, phase: GesturePhase, distance: f32) -> Option<ScaleStep> {
        if phase == GesturePhase::Began || self.travel * distance < 0. {
            self.travel = 0.;
        }
        self.travel += distance;
        if self.travel.abs() < STEP_TRAVEL {
            return None;
        }
        let step = if self.travel > 0. {
            ScaleStep::Bigger
        } else {
            ScaleStep::Smaller
        };
        self.travel = 0.;
        Some(step)
    }
}

fn travelled(ticks: Option<f32>, points: f32) -> f32 {
    ticks.map_or(points, |ticks| ticks * STEP_TRAVEL)
}

fn turn(s: &mut State, phase: GesturePhase, distance: f32) {
    if let Some(step) = s.home.wheel.moved(phase, distance) {
        s.home.bridge.step_interface_scale(step);
    }
}

pub(crate) fn watched(content: El) -> El {
    content
        .on_wheel(|s: &mut State, event: WheelEvent, _: &mut Tx| {
            if !event.mods.cmd || event.touch {
                return false;
            }
            if !event.momentum {
                turn(s, event.phase, travelled(event.ticks, event.dy));
            }
            true
        })
        .on_magnify(|s: &mut State, event: MagnifyEvent, _: &mut Tx| {
            if !event.wheel {
                return false;
            }
            turn(
                s,
                event.phase,
                travelled(event.ticks, event.delta * PINCH_POINTS),
            );
            true
        })
}

#[cfg(test)]
mod tests;

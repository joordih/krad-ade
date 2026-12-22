use crate::State;
use rune::{el, Cursor, El, Phase, Tx};

#[derive(Clone, Copy)]
pub(crate) enum Axis {
    Left,
    Right,
    Bottom,
}

#[derive(Default, Debug, Clone, Copy)]
pub(crate) struct Size {
    preferred: Option<f32>,
    drag: Option<(f32, Option<f32>)>,
}

impl Size {
    pub(crate) fn value(&self, default: f32, min: f32, max: f32) -> f32 {
        self.preferred.unwrap_or(default).clamp(min.min(max), max)
    }
}

pub(crate) fn divider(
    key: &'static str,
    axis: Axis,
    value: f32,
    min: f32,
    max: f32,
    access: fn(&mut State) -> &mut Size,
) -> El {
    optional(key, axis, value, min, max, move |s| Some(access(s)))
}

pub(crate) fn optional(
    key: &'static str,
    axis: Axis,
    value: f32,
    min: f32,
    max: f32,
    access: impl Fn(&mut State) -> Option<&mut Size> + Copy + 'static,
) -> El {
    let edge = match axis {
        Axis::Bottom => el().h(8.).w_full().cursor(Cursor::ResizeRow),
        _ => el().w(8.).h_full().cursor(Cursor::ResizeColumn),
    };
    let min = min.min(max);
    let forward = matches!(axis, Axis::Left);
    let direction = if forward { 1. } else { -1. };
    let position = if forward { value - min } else { max - value };
    edge.key(key)
        .label(key)
        .role("separator")
        .radius(4.)
        .hover_fill(crate::ui::theme::wash().alpha(0.09))
        .range_value(
            f64::from(position.clamp(0., max - min)),
            0.,
            f64::from(max - min),
        )
        .range_step(16.)
        .on_step(move |s: &mut State, delta, _| {
            let step = f32::from(i16::try_from(delta).unwrap_or_default()) * 16.;
            if let Some(size) = access(s) {
                size.preferred = Some((value + direction * step).clamp(min, max));
            }
        })
        .on_step_limit(move |s: &mut State, end, _| {
            if let Some(size) = access(s) {
                size.preferred = Some(if end == forward { max } else { min });
            }
        })
        .on_drag(move |s: &mut State, d: &mut rune::Drag, _: &mut Tx| {
            let Some(size) = access(s) else { return };
            if d.phase == Phase::Down {
                size.drag = Some((value, size.preferred));
                return;
            }
            let Some((origin, before)) = size.drag else {
                return;
            };
            let delta = if matches!(axis, Axis::Bottom) {
                d.dy
            } else {
                d.dx
            };
            size.preferred = if d.cancelled() {
                before
            } else {
                Some((origin + direction * delta).clamp(min, max))
            };
            if d.phase == Phase::Up {
                size.drag = None;
            }
        })
}

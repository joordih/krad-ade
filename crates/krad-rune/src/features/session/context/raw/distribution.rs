use super::super::accounting::{percent, share_of};
use super::{
    charts, col, color, el, fraction, inspector, label, row, select, spacer, tokens, wash, El,
    Part, State, Tx, Viewer, DIM, FG, SOFT,
};
use rune::{Drag, Phase};

const SEEK: &str = "raw-position";

fn segment(line: El, x: f32, width: f32, kind: usize) -> El {
    if width <= 0. {
        return line;
    }
    line.child(
        el().absolute(x, 0.)
            .size(if width > 3. { width - 1. } else { width }, 6.)
            .radius(1.)
            .fill(color(charts::tint(kind)).alpha(0.52)),
    )
}

fn seek(s: &mut State, drag: &mut Drag, tx: &mut Tx) {
    if drag.phase != Phase::Up || drag.cancelled() || drag.w <= 0. {
        return;
    }
    let Some(v) = inspector(s).and_then(|c| c.viewer.as_ref()) else {
        return;
    };
    let position = (drag.x / drag.w).clamp(0., 1.);
    let end = v
        .entries
        .partition_point(|entry| fraction(entry.offset, v.total) <= position);
    select(s, end.saturating_sub(1), tx);
    tx.focus(SEEK, false);
}

pub(super) fn view(v: &Viewer, part: &Part, width: f32) -> El {
    let start = fraction(v.entries[v.selected].offset, v.total);
    let length = (fraction(part.count, v.total) * width).max(3.).min(width);
    let mut line = row().h(6.).radius(2.).fill(wash().alpha(0.09));
    if v.entries.len() <= 64 {
        for (i, entry) in v.entries.iter().enumerate() {
            let from = width * fraction(entry.offset, v.total);
            let until = v
                .entries
                .get(i + 1)
                .map_or(width, |next| width * fraction(next.offset, v.total));
            line = segment(line, from, until - from, entry.kind);
        }
    } else {
        let tools = width * fraction(v.tools, v.total);
        line = segment(line, 0., tools, 2);
        line = segment(line, tools, width - tools, 1);
    }
    let selected = v.selected;
    let last = v.entries.len() - 1;
    let number = |i| f64::from(u32::try_from(i).unwrap_or(u32::MAX));
    col()
        .gap(1.)
        .child(
            el().key(SEEK)
                .role("slider")
                .label(format!(
                    "Part {} of {} · {}",
                    selected + 1,
                    last + 1,
                    part.title
                ))
                .range_value(number(selected + 1), 1., number(last + 1))
                .range_step(1.)
                .on_step(move |s: &mut State, step, tx| {
                    let delta = isize::try_from(step).unwrap_or_default();
                    select(s, selected.saturating_add_signed(delta).min(last), tx);
                })
                .on_step_limit(move |s: &mut State, end, tx| {
                    select(s, if end { last } else { 0 }, tx);
                })
                .on_drag(seek)
                .h(18.)
                .w_full()
                .center_y()
                .child(
                    line.w_full().child(
                        el().absolute((width * start).min(width - length), -2.)
                            .size(length, 10.)
                            .radius(2.)
                            .fill(color(charts::tint(part.kind)))
                            .border(1., color(FG).alpha(0.65)),
                    ),
                ),
        )
        .child(
            row()
                .center_y()
                .gap(5.)
                .child(
                    el().size(5., 5.)
                        .radius(1.)
                        .fill(color(charts::tint(part.kind))),
                )
                .child(label(&part.title, 11., SOFT).min_w(0.).shrink().truncate())
                .child(label(tokens(part.count), 11., DIM))
                .child(spacer())
                .child(
                    label(percent(share_of(part.count, v.total)), 11., DIM)
                        .help("Share of the tokens shown"),
                ),
        )
}

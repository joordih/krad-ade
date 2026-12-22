use super::{
    drift,
    widgets::{box_el, c, index, FG, MUTED, SELECTED},
};
use rune::{col, el, row, Color, El};

const NODES: [(f32, f32, f32); 8] = [
    (150., 160., 9.),
    (70., 90., 6.),
    (230., 80., 6.),
    (240., 220., 5.),
    (80., 240., 5.),
    (160., 280., 4.),
    (40., 160., 4.),
    (270., 140., 4.),
];
pub(crate) const CAPACITY: usize = NODES.len() - 1;

pub(crate) fn panel() -> El {
    el().ml(10.).size(300., 320.)
}
pub(crate) fn edge(src: usize, dst: usize) -> El {
    let (x, y, _) = NODES[src];
    let (a, b, _) = NODES[dst];
    let length = (a - x).hypot(b - y);
    el().size(length, 1.)
        .absolute((x + a - length) / 2., y.midpoint(b))
        .rotate((b - y).atan2(a - x))
        .fill(Color::WHITE.alpha(0.12))
}
pub(crate) fn node(slot: usize, reduced: bool) -> El {
    let (x, y, r) = NODES[slot];
    let node = if reduced {
        col()
    } else {
        col().sequence(drift::sequence(slot))
    };
    node.w(120.)
        .absolute(x - 60., y - r)
        .items_center()
        .gap(4.)
        .child(box_el(
            r * 2.,
            r,
            match slot {
                0 => FG,
                1..=4 => MUTED,
                _ => 0x5c_5c_5c,
            },
        ))
}
pub(crate) fn tabs(active: usize) -> El {
    row().mt(10.).ml(10.).mb(8.).gap(2.).child(
        el().key("note-inspector")
            .size(98., 28.)
            .radius(6.)
            .fill(c(SELECTED))
            .absolute(100. * f32::from(index(active)), 0.)
            .frame_motion(crate::ui::motion::SNAP),
    )
}

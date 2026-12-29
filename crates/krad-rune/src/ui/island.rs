use super::{
    theme::wash,
    tokens::{ink, PANEL},
};
use rune::El;

pub(crate) const RADIUS: f32 = 8.;
const BORDER: f32 = 1.;
const EDGE: f32 = 0.16;
const SURFACE: f32 = 0.08;
pub(crate) const PANEL_RADIUS: f32 = 12.;
const PANEL_EDGE: f32 = 0.1;

pub(crate) fn surface(panel: El) -> El {
    panel
        .radius(PANEL_RADIUS)
        .fill(ink(PANEL))
        .border(BORDER, wash().alpha(PANEL_EDGE))
}

pub(crate) fn raised(item: El) -> El {
    item.radius(RADIUS)
        .fill(wash().alpha(SURFACE))
        .border(BORDER, wash().alpha(EDGE))
}

pub(crate) fn tab(item: El, is_selected: bool) -> El {
    if is_selected {
        raised(item)
    } else {
        item.radius(RADIUS)
    }
}

use super::super::{sidebar, Model};
use crate::runtime::profile::Environment;
use crate::ui::island::surface;
use crate::ui::split::{divider, Axis};
use rune::{row, El};
const MIN: f32 = 192.;
const ISLAND_PADDING: f32 = 8.;
fn limit(width: f32) -> f32 {
    (width - 452.).clamp(MIN, 440.)
}

pub(super) const RAIL: &str = "session-rail";
pub(super) const RAIL_CONTENT: &str = "session-rail-content";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::shell) enum Fold {
    Drawer,
    Open,
    Folded,
}

impl Fold {
    pub(super) const fn new(dockable: bool, collapsed: bool) -> Self {
        match (dockable, collapsed) {
            (false, _) => Self::Drawer,
            (true, false) => Self::Open,
            (true, true) => Self::Folded,
        }
    }

    pub(super) fn open(self) -> bool {
        self == Self::Open
    }

    pub(super) fn width(self, m: &Model, available: f32) -> f32 {
        if self.open() {
            m.rail_size.value(sidebar::WIDTH, MIN, limit(available))
        } else {
            0.
        }
    }
}

pub(in crate::shell) fn rail(
    m: &Model,
    env: &Environment,
    fold: Fold,
    available: f32,
) -> Option<El> {
    if fold == Fold::Drawer {
        return None;
    }
    let width = fold.width(m, available);
    let rail = row().key(RAIL).h_full().w(width).clip_rounded(0.);
    Some(if fold.open() {
        let content = sidebar::view(m, env);
        let content = if m.display.sidebar().is_island() {
            surface(content).padding(ISLAND_PADDING)
        } else {
            content
        };
        rail.child(content.key(RAIL_CONTENT)).child(divider(
            "Resize sidebar",
            Axis::Left,
            width,
            MIN,
            limit(available),
            |s| &mut s.home.rail_size,
        ))
    } else {
        rail
    })
}

impl Model {
    pub(super) fn inbox_width(&self, window: f32) -> Option<(f32, f32)> {
        if self.menu != super::Menu::Attention || !self.bridge.connected() {
            return None;
        }
        let room = (window - super::FRAME_INSET * 2. - 8.).max(0.);
        let max = (room - 384.).clamp(320., 680.).min(room);
        Some((self.inbox_size.value(440., 320., max), max))
    }

    pub(in crate::shell) fn workspace_width(&self, window: f32) -> f32 {
        let inset = self.inbox_width(window).map_or(0., |(width, _)| width + 8.);
        (window - super::FRAME_INSET * 2. - inset).max(0.)
    }

    pub(in crate::shell) fn session_room(&self, window: f32) -> f32 {
        let available = self.workspace_width(window);
        available - Fold::new(self.docked(window), self.collapsed).width(self, available)
    }
}

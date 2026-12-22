use crate::{
    runtime::profile::Environment,
    ui::{self, WAITING},
};
use krad_domain::AttentionKind;
use rune::El;

const TAB: f32 = 224.;
pub(super) const MIN_TAB: f32 = 96.;
pub(super) const MAX_TAB: f32 = 320.;
pub(super) const TAB_GAP: f32 = 4.;
const FAILED: u32 = 0xf1_7471;
const UNREAD: u32 = 0x3b_5cf6;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::shell) struct TabWidth(f32);

impl Default for TabWidth {
    fn default() -> Self {
        Self(TAB)
    }
}

impl TabWidth {
    pub(super) fn set(&mut self, width: f32) {
        self.0 = width.clamp(MIN_TAB, MAX_TAB);
    }
}

#[derive(Debug, PartialEq)]
pub(super) struct Fit {
    pub(super) shown: usize,
    pub(super) width: f32,
}

pub(super) fn count(env: &Environment) -> usize {
    env.groups.iter().map(|group| group.sessions.len()).sum()
}

fn units(count: usize) -> f32 {
    u16::try_from(count).map_or(f32::from(u16::MAX), f32::from)
}

pub(super) fn fit(count: usize, room: f32, preferred: TabWidth) -> Fit {
    let usable = room + TAB_GAP;
    let shown = (0..count)
        .scan(0., |width, _| {
            *width += MIN_TAB + TAB_GAP;
            Some(*width)
        })
        .take_while(|width| *width <= usable)
        .count();
    let width = if shown == 0 {
        preferred.0
    } else {
        (usable / units(shown) - TAB_GAP).min(preferred.0)
    };
    Fit { shown, width }
}

pub(super) fn status(key: &str, kind: AttentionKind) -> El {
    match kind {
        AttentionKind::Permission | AttentionKind::Ask => {
            ui::dot(WAITING).key(format!("{key}-waiting"))
        }
        AttentionKind::Error => ui::dot(FAILED).key(format!("{key}-failed")),
        AttentionKind::Finished => ui::dot(UNREAD).key(format!("{key}-unread")),
    }
}

#[cfg(test)]
#[path = "../../../tests/flows/shell_header_sessions.rs"]
mod tests;

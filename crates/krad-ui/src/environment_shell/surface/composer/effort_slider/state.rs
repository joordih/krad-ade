use krad_domain::{Effort, TerminalId};

use super::layout::{nearest_step, popover_key, stepped, PopoverKey};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum PopoverMove {
    Close,
    Choose(Effort),
    Redraw,
    Ignore,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct PopoverState {
    pub(super) chat: TerminalId,
    pub(super) help: bool,
    pub(super) drag: Option<f32>,
    pub(super) settle: Option<f32>,
    pub(super) revision: u64,
}

impl PopoverState {
    pub(super) const fn new(chat: TerminalId) -> Self {
        Self {
            chat,
            help: false,
            drag: None,
            settle: None,
            revision: 0,
        }
    }

    pub(super) fn press(
        &mut self,
        key: &str,
        steps: &[Effort],
        current: Option<Effort>,
    ) -> PopoverMove {
        match popover_key(key) {
            None => PopoverMove::Ignore,
            Some(PopoverKey::Close) => PopoverMove::Close,
            Some(PopoverKey::Help) => {
                self.help = !self.help;
                PopoverMove::Redraw
            }
            Some(PopoverKey::Slide(slide)) => stepped(steps, current, slide)
                .map_or(PopoverMove::Ignore, |effort| self.choose(effort, current)),
        }
    }

    pub(super) fn grab(
        &mut self,
        share: f32,
        steps: &[Effort],
        current: Option<Effort>,
    ) -> PopoverMove {
        let share = share.clamp(0.0, 1.0);
        self.drag = Some(share);
        self.settle = None;
        match self.choose_step(steps, share, current) {
            PopoverMove::Ignore => PopoverMove::Redraw,
            step => step,
        }
    }

    pub(super) fn drag_to(
        &mut self,
        share: f32,
        steps: &[Effort],
        current: Option<Effort>,
    ) -> PopoverMove {
        if self.drag.is_none() {
            return PopoverMove::Ignore;
        }
        self.drag = Some(share.clamp(0.0, 1.0));
        match self.choose_step(steps, share, current) {
            PopoverMove::Ignore => PopoverMove::Redraw,
            step => step,
        }
    }

    pub(super) fn release(&mut self) -> bool {
        let Some(share) = self.drag.take() else {
            return false;
        };
        self.settle = Some(share);
        true
    }

    fn choose_step(
        &mut self,
        steps: &[Effort],
        share: f32,
        current: Option<Effort>,
    ) -> PopoverMove {
        steps
            .get(nearest_step(share, steps.len()))
            .copied()
            .map_or(PopoverMove::Ignore, |effort| self.choose(effort, current))
    }

    fn choose(&mut self, at: Effort, current: Option<Effort>) -> PopoverMove {
        if current == Some(at) {
            return PopoverMove::Ignore;
        }
        self.revision = self.revision.wrapping_add(1);
        PopoverMove::Choose(at)
    }
}

#[cfg(test)]
mod tests;

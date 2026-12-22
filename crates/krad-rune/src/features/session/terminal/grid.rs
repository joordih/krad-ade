use super::{Action, Model, Status, LINE_HEIGHT};
use crate::State;
use krad_domain::GridSize;
use rune::Tx;
use std::time::{Duration, Instant};

pub(super) const HORIZONTAL: f32 = 16.;
pub(super) const VERTICAL: f32 = 8.;
pub(super) const SAMPLE: &str = "0123456789abcdef0123456789abcdef";
const MAX_CELLS: u16 = 1000;
const MAX_PIXEL_SIZE: u16 = 256;
pub(super) const PACE: Duration = Duration::from_millis(100);

#[derive(Debug, Default)]
pub(super) struct Grid {
    width: f32,
    height: f32,
    advance: f32,
    line_height: Option<f32>,
    scale: f32,
    last: Option<(GridSize, Instant)>,
}

pub(super) fn viewport(slot: super::Slot, s: &mut State, [_, _, w, h]: [f32; 4], tx: &mut Tx) {
    let grid = &mut slot.model(s).grid;
    grid.width = w - HORIZONTAL * 2.;
    grid.height = h - VERTICAL * 2.;
    grid.scale = tx.scale();
    tx.request_poll();
    tx.live_only();
}

pub(super) fn clear_prompt(slot: super::Slot, s: &mut State, _: &mut Tx) {
    let grid = &mut slot.model(s).grid;
    grid.advance = 0.;
    grid.line_height = None;
}

pub(super) fn prompt(slot: super::Slot, s: &mut State, [_, _, w, h]: [f32; 4], tx: &mut Tx) {
    slot.model(s).grid.advance = w / f32::from(u16::try_from(SAMPLE.len()).unwrap_or(1));
    slot.model(s).grid.line_height = Some(h);
    tx.request_poll();
}

fn bounded(value: f32, limit: u16) -> u16 {
    let mut low = 1;
    let mut high = limit;
    while low < high {
        let middle = low + (high - low).div_ceil(2);
        if f32::from(middle) <= value {
            low = middle;
        } else {
            high = middle - 1;
        }
    }
    low
}

impl Grid {
    pub(super) fn x(&self, col: usize) -> f32 {
        f32::from(u16::try_from(col).unwrap_or_default()) * self.advance
    }

    pub(super) fn reset(&mut self) {
        self.last = None;
    }

    pub(super) fn size(&self) -> Option<GridSize> {
        let line_height = self.line_height.unwrap_or(LINE_HEIGHT);
        if line_height <= 0.
            || self.advance <= 0.
            || self.width < self.advance
            || self.height < line_height
        {
            return None;
        }
        Some(GridSize {
            cols: bounded(self.width / self.advance, MAX_CELLS),
            rows: bounded(self.height / line_height, MAX_CELLS),
            cell_width_px: bounded((self.advance * self.scale).round(), MAX_PIXEL_SIZE),
            cell_height_px: bounded((line_height * self.scale).round(), MAX_PIXEL_SIZE),
        })
    }

    pub(super) fn pending_delay(&self, now: Instant) -> Option<Duration> {
        let (last, sent) = self.last?;
        (self.size()? != last).then(|| PACE.saturating_sub(now.duration_since(sent)))
    }

    fn change(&mut self, now: Instant, pace: Duration) -> Option<GridSize> {
        let size = self.size()?;
        if self
            .last
            .is_some_and(|(last, sent)| last == size || now.duration_since(sent) < pace)
        {
            return None;
        }
        self.last = Some((size, now));
        Some(size)
    }
}

impl Model {
    pub(super) fn sync_grid(&mut self, pace: Duration) {
        if self.status == Status::Running {
            if let (Some(input), Some(size)) = (&self.input, self.grid.change(Instant::now(), pace))
            {
                let _ = input.send(Action::Resize(size));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn drag_sends_the_latest_whole_grid_and_reconnect_resends_it() {
        let now = Instant::now();
        let mut grid = Grid::default();
        assert_eq!(grid.change(now, PACE), None);
        grid.width = 641.;
        grid.height = 442.;
        grid.advance = 8.;
        grid.scale = 2.;
        let size = GridSize {
            cols: 80,
            rows: 20,
            cell_width_px: 16,
            cell_height_px: 44,
        };
        assert_eq!(grid.change(now, PACE), Some(size));
        assert_eq!(grid.pending_delay(now), None);
        grid.width = 680.;
        assert_eq!(grid.pending_delay(now + PACE / 2), Some(PACE / 2));
        assert_eq!(grid.change(now, PACE), None);
        grid.width = 722.;
        let resized = GridSize { cols: 90, ..size };
        assert_eq!(grid.change(now + PACE, PACE), Some(resized));
        assert_eq!(grid.change(now + PACE * 2, PACE), None);
        assert_eq!(grid.pending_delay(now + PACE * 2), None);
        grid.reset();
        assert_eq!(grid.change(now + PACE * 2, PACE), Some(resized));
    }
}

#[cfg(test)]
mod rendering {
    use crate::{features::session::terminal, State};

    #[test]
    fn scrollback_mounts_only_the_visible_end_of_the_output() {
        let mut state = State::default();
        state.home.detail.terminal.lines = (0..512).map(|i| format!("Line {i}")).collect();
        let mut rt = rune::Runtime::new(
            state,
            |s, _| {
                terminal::scaled_view(
                    &s.home.detail.terminal,
                    Some(&std::sync::Arc::default()),
                    1.,
                )
            },
            (400., 280.),
            rune::Env {
                system_dark: true,
                scale: 1.,
            },
        );
        rt.set_strict_keys(true);
        rt.frame(0.);
        rt.settle_all();
        rt.frame(0.);
        assert!(rt.find("terminal-line-511").is_some());
        assert!(rt.find("terminal-line-0").is_none());
    }
}

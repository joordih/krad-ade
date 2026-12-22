use std::time::{Duration, Instant};

pub(super) const STEP: Duration = Duration::from_millis(16);
const DRAIN: Duration = Duration::from_millis(90);
const STALL: Duration = Duration::from_millis(250);
const ROW_HOLD: Duration = Duration::from_millis(180);
const LONGEST_TICK: f64 = 0.14;

const FIRST_TEXT_SECONDS: f64 = 0.08;
const FIRST_RATE: (f64, f64) = (90., 420.);
const FIRST_BATCH: f64 = 0.065;

const GAP: (f64, f64) = (0.016, 0.35);
const ARRIVAL_RATE: (f64, f64) = (24., 2400.);
const ARRIVAL_MEMORY: f64 = 0.28;
const BATCH_MEMORY: f64 = 0.65;

const QUIET_BATCHES: f64 = 1.25;
const QUIET_DECAY: f64 = 0.45;
const CUSHION_BATCHES: f64 = 0.65;
const CUSHION: (f64, f64) = (0.025, 0.140);
const LEAST_CUSHION: f64 = 8.;
const CATCH_UP_BATCHES: f64 = 1.45;
const CATCH_UP: (f64, f64) = (0.075, 0.260);
const LEAST_RATE: f64 = 18.;
const SPEED_UP: f64 = 0.065;
const SLOW_DOWN: f64 = 0.140;

#[derive(Clone)]
struct Drain {
    at: Instant,
    from: f64,
}

#[derive(Clone)]
pub(super) struct Pace {
    cursor: f64,
    rate: f64,
    arrivals: f64,
    batch: f64,
    len: f64,
    arrived: Instant,
    ticked: Instant,
    drain: Option<Drain>,
}

fn bytes(count: usize) -> f64 {
    u32::try_from(count).map_or(f64::from(u32::MAX), f64::from)
}

#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn whole(count: f64) -> usize {
    count.max(0.).floor() as usize
}

fn eased(seconds: f64, over: f64) -> f64 {
    1. - (-seconds / over).exp()
}

impl Pace {
    pub(super) fn new(shown: usize, len: usize, now: Instant) -> Self {
        let rate = (bytes(len - shown) / FIRST_TEXT_SECONDS).clamp(FIRST_RATE.0, FIRST_RATE.1);
        Self {
            cursor: bytes(shown),
            rate,
            arrivals: rate,
            batch: FIRST_BATCH,
            len: bytes(len),
            arrived: now,
            ticked: now,
            drain: None,
        }
    }

    pub(super) fn shown(&self) -> usize {
        whole(self.cursor)
    }

    pub(super) fn len(&self) -> usize {
        whole(self.len)
    }

    pub(super) fn has_landed(&self) -> bool {
        self.cursor >= self.len
    }

    pub(super) fn holds_rows(&self, now: Instant) -> bool {
        self.drain.is_none() && now.saturating_duration_since(self.arrived) < ROW_HOLD
    }

    pub(super) fn arrive(&mut self, len: usize, now: Instant) {
        let gap = now
            .saturating_duration_since(self.arrived)
            .as_secs_f64()
            .clamp(GAP.0, GAP.1);
        let rate = ((bytes(len) - self.len) / gap).clamp(ARRIVAL_RATE.0, ARRIVAL_RATE.1);
        self.arrivals += (rate - self.arrivals) * eased(gap, ARRIVAL_MEMORY);
        self.batch = self.batch * BATCH_MEMORY + gap * (1. - BATCH_MEMORY);
        if self.has_landed() {
            self.ticked = now;
            self.drain = None;
        }
        self.arrived = now;
        self.len = bytes(len);
    }

    pub(super) fn finish(&mut self, now: Instant) {
        if self.drain.is_none() {
            self.drain = Some(Drain {
                at: now,
                from: self.cursor,
            });
        }
    }

    pub(super) fn tick(&mut self, now: Instant) {
        if self.has_landed() {
            return;
        }
        let passed = now.saturating_duration_since(self.ticked);
        if passed > STALL {
            self.finish(now);
        }
        self.ticked = now;
        if let Some(drain) = &self.drain {
            let done = now.saturating_duration_since(drain.at).as_secs_f64() / DRAIN.as_secs_f64();
            let reached = drain.from + (self.len - drain.from) * done.min(1.);
            self.cursor = self.cursor.max(reached);
            return;
        }
        self.flow(now, passed.as_secs_f64().min(LONGEST_TICK));
    }

    fn flow(&mut self, now: Instant, seconds: f64) {
        let since = now.saturating_duration_since(self.arrived).as_secs_f64();
        let quiet = (since - self.batch * QUIET_BATCHES).clamp(0., seconds);
        if quiet > 0. {
            self.arrivals = (self.arrivals * (-quiet / QUIET_DECAY).exp()).max(ARRIVAL_RATE.0);
        }
        let backlog = self.len - self.cursor;
        let catch_up = (self.batch * CATCH_UP_BATCHES).clamp(CATCH_UP.0, CATCH_UP.1);
        let cushion = self.arrivals * (self.batch * CUSHION_BATCHES).clamp(CUSHION.0, CUSHION.1);
        let wanted = if backlog >= cushion {
            self.arrivals + (backlog - cushion) / catch_up
        } else {
            (self.arrivals * backlog / cushion.max(LEAST_CUSHION))
                .max(backlog / catch_up)
                .max(LEAST_RATE)
        };
        let over = if wanted > self.rate {
            SPEED_UP
        } else {
            SLOW_DOWN
        };
        self.rate += (wanted - self.rate) * eased(seconds, over);
        self.cursor = (self.cursor + self.rate * seconds).min(self.len);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const BATCH: Duration = Duration::from_millis(96);
    const BATCH_BYTES: usize = 40;

    #[test]
    fn batches_turn_into_a_steady_flow() {
        let start = Instant::now();
        let mut pace = Pace::new(0, BATCH_BYTES, start);
        let mut steps = Vec::new();
        for tick in 1..=180_u32 {
            let now = start + STEP * tick;
            if tick % 6 == 0 {
                pace.arrive(pace.len() + BATCH_BYTES, start + BATCH * (tick / 6));
            }
            let before = pace.cursor;
            pace.tick(now);
            assert!(pace.cursor >= before && pace.cursor <= pace.len);
            steps.push(pace.cursor - before);
        }
        let settled = &steps[steps.len() / 2..];
        let most = settled.iter().copied().fold(0., f64::max);
        let least = settled.iter().copied().fold(f64::MAX, f64::min);
        assert!(
            least > 0. && most < bytes(BATCH_BYTES) / 2.,
            "{least} {most}"
        );
    }

    #[test]
    fn what_is_left_lands_soon_after_the_turn_ends() {
        let start = Instant::now();
        let mut pace = Pace::new(0, 4000, start);
        pace.tick(start + STEP);
        pace.finish(start + STEP);
        pace.tick(start + STEP + DRAIN / 2);
        assert!(!pace.has_landed());
        pace.tick(start + STEP + DRAIN);
        assert!(pace.has_landed());
    }

    #[test]
    fn a_frozen_window_catches_up_in_one_drain() {
        let start = Instant::now();
        let mut pace = Pace::new(0, 4000, start);
        let late = start + STALL * 2;
        pace.tick(late);
        assert!(!pace.has_landed());
        pace.tick(late + DRAIN);
        assert!(pace.has_landed());
    }
}

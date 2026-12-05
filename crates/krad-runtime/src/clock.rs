use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant, SystemTime};

#[derive(Clone, Copy, Debug)]
struct Moment {
    instant: Instant,
    wall: SystemTime,
}

#[derive(Clone, Debug)]
pub struct ManualClock(Arc<Mutex<Moment>>);

impl ManualClock {
    #[must_use]
    pub fn starting_at(wall: SystemTime) -> Self {
        Self(Arc::new(Mutex::new(Moment {
            instant: Instant::now(),
            wall,
        })))
    }

    pub fn advance(&self, by: Duration) {
        let mut moment = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        moment.instant += by;
        moment.wall += by;
    }

    fn moment(&self) -> Moment {
        *self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

#[derive(Clone, Debug, Default)]
enum Source {
    #[default]
    System,
    Manual(ManualClock),
}

#[derive(Clone, Debug, Default)]
pub struct RuntimeClock(Source);

impl From<ManualClock> for RuntimeClock {
    fn from(manual: ManualClock) -> Self {
        Self(Source::Manual(manual))
    }
}

impl RuntimeClock {
    #[must_use]
    pub fn instant(&self) -> Instant {
        match &self.0 {
            Source::System => Instant::now(),
            Source::Manual(manual) => manual.moment().instant,
        }
    }

    #[must_use]
    pub fn wall(&self) -> SystemTime {
        match &self.0 {
            Source::System => SystemTime::now(),
            Source::Manual(manual) => manual.moment().wall,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const STEP: Duration = Duration::from_secs(90);

    #[test]
    fn a_manual_clock_moves_both_times_only_when_advanced() {
        let wall = SystemTime::UNIX_EPOCH + STEP;
        let manual = ManualClock::starting_at(wall);
        let clock = RuntimeClock::from(manual.clone());
        let before = clock.instant();
        assert_eq!(clock.wall(), wall);
        assert_eq!(clock.instant(), before);
        manual.advance(STEP);
        assert_eq!(clock.wall(), wall + STEP);
        assert_eq!(clock.instant().duration_since(before), STEP);
    }
}

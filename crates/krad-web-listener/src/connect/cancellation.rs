use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

#[derive(Clone, Default)]
pub struct Cancellation(Arc<(Mutex<bool>, Condvar)>);

impl Cancellation {
    fn cancelled(&self) -> MutexGuard<'_, bool> {
        self.0 .0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn cancel(&self) {
        *self.cancelled() = true;
        self.0 .1.notify_all();
    }

    #[must_use]
    pub fn is_cancelled(&self) -> bool {
        *self.cancelled()
    }

    #[must_use]
    pub fn wait(&self, limit: Duration) -> bool {
        *self
            .0
             .1
            .wait_timeout_while(self.cancelled(), limit, |cancelled| !*cancelled)
            .unwrap_or_else(PoisonError::into_inner)
            .0
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::thread;
    use std::time::Instant;

    #[test]
    fn a_wait_ends_at_its_limit_or_as_soon_as_it_is_cancelled() {
        let cancel = Cancellation::default();
        assert!(!cancel.wait(Duration::from_millis(1)));
        let waiting = cancel.clone();
        let start = Instant::now();
        let waiter = thread::spawn(move || waiting.wait(Duration::from_mins(1)));
        cancel.cancel();
        assert!(waiter.join().unwrap_or_default());
        assert!(cancel.is_cancelled());
        assert!(start.elapsed() < Duration::from_secs(10));
    }
}

use krad_chat::LiveChat;
use std::sync::{Mutex, PoisonError};
use std::time::Instant;

#[derive(Default)]
pub(crate) struct Retired {
    lives: Mutex<Vec<LiveChat>>,
}

impl Retired {
    pub(super) fn add(&self, live: LiveChat) {
        let Some(live) = live.retire() else {
            return;
        };
        let mut lives = self.lives.lock().unwrap_or_else(PoisonError::into_inner);
        lives.retain(LiveChat::is_alive);
        lives.push(live);
    }

    pub(super) fn take(&self) -> Vec<LiveChat> {
        std::mem::take(&mut *self.lives.lock().unwrap_or_else(PoisonError::into_inner))
    }
}

pub(crate) struct Shutdown {
    deadline: Instant,
    lives: Vec<LiveChat>,
}

impl Shutdown {
    pub(crate) const fn new(deadline: Instant) -> Self {
        Self {
            deadline,
            lives: Vec::new(),
        }
    }

    pub(crate) fn retire(&mut self, live: LiveChat) {
        if let Some(live) = live.retire() {
            self.lives.push(live);
        }
    }

    pub(crate) fn finish(self) {
        for live in &self.lives {
            live.wait_stopped(self.deadline);
        }
        for live in &self.lives {
            live.kill();
        }
    }
}

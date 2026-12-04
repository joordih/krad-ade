use futures::executor::block_on;
use futures::StreamExt as _;
use krad_protocol::{EventKind, Feed, Snapshot};
use krad_runtime::{RuntimeHandle, TerminalView};
use std::error::Error;
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError};
use std::thread;
use std::time::{Duration, Instant};

const SNAPSHOT_WAIT: Duration = Duration::from_secs(20);
const FEED_ENDED: &str = "the feed ended";
const NOT_A_SNAPSHOT: &str = "the feed did not start with a snapshot";

pub struct TestFeed(Receiver<Feed>);

impl TestFeed {
    pub fn follow(runtime: &RuntimeHandle) -> Result<(Self, Snapshot), Box<dyn Error>> {
        let mut feed = runtime.subscribe();
        let (heard, received) = channel();
        thread::spawn(move || {
            while let Some(next) = block_on(feed.next()) {
                if heard.send(next).is_err() {
                    break;
                }
            }
        });
        match received.recv_timeout(SNAPSHOT_WAIT)? {
            Feed::Snapshot(snapshot) => Ok((Self(received), snapshot)),
            Feed::Event(_) => Err(NOT_A_SNAPSHOT.into()),
        }
    }

    pub fn until<T>(
        &self,
        wait: Duration,
        painting: Option<&TerminalView>,
        mut pick: impl FnMut(EventKind) -> Option<T>,
    ) -> Result<Option<T>, Box<dyn Error>> {
        let deadline = Instant::now() + wait;
        loop {
            if let Some(view) = painting {
                drop(view.paint_frame());
            }
            let left = deadline.saturating_duration_since(Instant::now());
            match self.0.recv_timeout(left) {
                Ok(Feed::Event(event)) => {
                    if let Some(found) = pick(event.kind) {
                        return Ok(Some(found));
                    }
                }
                Ok(Feed::Snapshot(_)) => {}
                Err(RecvTimeoutError::Timeout) => return Ok(None),
                Err(RecvTimeoutError::Disconnected) => return Err(FEED_ENDED.into()),
            }
        }
    }
}

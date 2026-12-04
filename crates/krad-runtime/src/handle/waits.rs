use futures::channel::{mpsc, oneshot};
use futures::{Stream, StreamExt as _};
use krad_protocol::Feed;
use std::future::Future;
use std::pin::Pin;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::task::{Context, Poll, Wake, Waker};
use std::thread::{self, Thread};
use std::time::{Duration, Instant};

use super::RuntimeStopped;

#[derive(Clone, Copy, PartialEq, Eq, Debug, thiserror::Error)]
pub enum WaitError {
    #[error("the runtime has stopped")]
    Stopped,
    #[error("the runtime did not answer in time")]
    TimedOut,
}

struct ThreadWake(Thread);

impl Wake for ThreadWake {
    fn wake(self: Arc<Self>) {
        self.0.unpark();
    }

    fn wake_by_ref(self: &Arc<Self>) {
        self.0.unpark();
    }
}

#[must_use]
#[derive(Debug)]
pub struct Pending<T>(pub(crate) oneshot::Receiver<T>);

impl<T> Pending<T> {
    /// # Errors
    /// Returns [`WaitError::Stopped`] if the runtime stops before answering, or
    /// [`WaitError::TimedOut`] if the answer does not arrive before `timeout`.
    pub fn wait_timeout(mut self, timeout: Duration) -> Result<T, WaitError> {
        let waker = Waker::from(Arc::new(ThreadWake(thread::current())));
        let mut cx = Context::from_waker(&waker);
        let deadline = Instant::now() + timeout;
        loop {
            match Pin::new(&mut self.0).poll(&mut cx) {
                Poll::Ready(Ok(value)) => return Ok(value),
                Poll::Ready(Err(_)) => return Err(WaitError::Stopped),
                Poll::Pending => {
                    let Some(left) = deadline.checked_duration_since(Instant::now()) else {
                        return Err(WaitError::TimedOut);
                    };
                    if left.is_zero() {
                        return Err(WaitError::TimedOut);
                    }
                    thread::park_timeout(left);
                }
            }
        }
    }
}

impl<T> Future for Pending<T> {
    type Output = Result<T, RuntimeStopped>;

    fn poll(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Self::Output> {
        Pin::new(&mut self.0)
            .poll(cx)
            .map(|answer| answer.map_err(|_| RuntimeStopped))
    }
}

#[must_use]
#[derive(Debug)]
pub struct EventReceiver {
    pub(crate) receiver: mpsc::Receiver<Feed>,
    pub(crate) queued: Arc<AtomicUsize>,
}

impl Stream for EventReceiver {
    type Item = Feed;

    fn poll_next(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Option<Feed>> {
        let polled = self.receiver.poll_next_unpin(cx);
        if matches!(polled, Poll::Ready(Some(_))) {
            self.queued.fetch_sub(1, Ordering::AcqRel);
        }
        polled
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pending_wait_timeout_covers_ready_stopped_and_expired() {
        let (sender, receiver) = oneshot::channel();
        assert!(sender.send(42_u8).is_ok());
        assert_eq!(
            Pending(receiver).wait_timeout(Duration::from_secs(1)),
            Ok(42)
        );

        let (sender, receiver) = oneshot::channel::<u8>();
        drop(sender);
        assert_eq!(
            Pending(receiver).wait_timeout(Duration::from_secs(1)),
            Err(WaitError::Stopped)
        );

        let (_sender, receiver) = oneshot::channel::<u8>();
        assert_eq!(
            Pending(receiver).wait_timeout(Duration::from_millis(5)),
            Err(WaitError::TimedOut)
        );
    }
}

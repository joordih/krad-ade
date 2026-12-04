use futures::channel::mpsc;
use krad_protocol::{Event, Feed, Seq, Snapshot};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

use self::recent::Recent;

mod recent;

#[derive(Debug, Default)]
pub(crate) struct Subscribers {
    following: Vec<Subscriber>,
    recent: Recent,
}

#[derive(Debug)]
struct Subscriber {
    feed: mpsc::Sender<Feed>,
    queued: Arc<AtomicUsize>,
    capacity: usize,
    standing: Standing,
    seen: usize,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Standing {
    Current,
    Behind,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Delivery {
    Sent,
    Full,
    Gone,
}

impl Subscribers {
    #[cfg(test)]
    pub(crate) fn add(&mut self, feed: mpsc::Sender<Feed>, since: Option<Seq>, now: Seq) {
        self.add_tracked(feed, Arc::new(AtomicUsize::new(0)), usize::MAX, since, now);
    }

    #[cfg(test)]
    pub(crate) fn join(&mut self, feed: mpsc::Sender<Feed>, snapshot: Snapshot, seen: usize) {
        self.join_tracked(
            feed,
            Arc::new(AtomicUsize::new(0)),
            usize::MAX,
            snapshot,
            seen,
        );
    }

    pub(crate) fn add_tracked(
        &mut self,
        feed: mpsc::Sender<Feed>,
        queued: Arc<AtomicUsize>,
        capacity: usize,
        since: Option<Seq>,
        now: Seq,
    ) {
        let mut subscriber = Subscriber {
            feed,
            queued,
            capacity,
            standing: Standing::Behind,
            seen: 0,
        };
        let missed = since.and_then(|since| self.recent.after(since, now));
        if let Some(missed) = missed {
            tracing::debug!(
                missed = missed.len(),
                "a subscriber resumes from the recent events"
            );
            subscriber.standing = Standing::Current;
            if subscriber.follow(&missed) == Delivery::Gone {
                return;
            }
        }
        self.following.push(subscriber);
    }

    pub(crate) fn count(&self) -> usize {
        self.following.len()
    }

    pub(crate) fn join_tracked(
        &mut self,
        feed: mpsc::Sender<Feed>,
        queued: Arc<AtomicUsize>,
        capacity: usize,
        snapshot: Snapshot,
        seen: usize,
    ) {
        let mut subscriber = Subscriber {
            feed,
            queued,
            capacity,
            standing: Standing::Behind,
            seen,
        };
        match subscriber.offer(Feed::Snapshot(snapshot)) {
            Delivery::Sent => subscriber.standing = Standing::Current,
            Delivery::Full => subscriber.seen = 0,
            Delivery::Gone => return,
        }
        self.following.push(subscriber);
    }

    pub(crate) fn publish(&mut self, events: &[Event], snapshot: impl Fn() -> Snapshot) {
        self.recent.keep(events);
        self.following
            .retain_mut(|subscriber| subscriber.catch_up(events, &snapshot) != Delivery::Gone);
    }
}

impl Subscriber {
    fn catch_up(&mut self, events: &[Event], snapshot: &impl Fn() -> Snapshot) -> Delivery {
        if self.standing == Standing::Behind {
            if self.feed.is_closed() {
                return Delivery::Gone;
            }
            if self.queued.load(Ordering::Acquire) >= self.capacity {
                return Delivery::Full;
            }
            let delivery = self.offer(Feed::Snapshot(snapshot()));
            if delivery == Delivery::Sent {
                self.standing = Standing::Current;
            }
            return delivery;
        }
        let seen = std::mem::take(&mut self.seen).min(events.len());
        self.follow(&events[seen..])
    }

    fn follow(&mut self, events: &[Event]) -> Delivery {
        for event in events {
            match self.offer(Feed::Event(event.clone())) {
                Delivery::Sent => {}
                Delivery::Full => {
                    tracing::debug!(
                        seq = event.seq.0,
                        "a slow subscriber falls back to a snapshot"
                    );
                    self.standing = Standing::Behind;
                    return Delivery::Full;
                }
                Delivery::Gone => return Delivery::Gone,
            }
        }
        Delivery::Sent
    }

    fn offer(&mut self, feed: Feed) -> Delivery {
        match self.feed.try_send(feed) {
            Ok(()) => {
                self.queued.fetch_add(1, Ordering::AcqRel);
                Delivery::Sent
            }
            Err(error) if error.is_full() => Delivery::Full,
            Err(_) => Delivery::Gone,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use krad_protocol::{EventKind, RequestId, Scope, Seq};

    fn pong(seq: u64) -> Event {
        Event {
            seq: Seq(seq),
            kind: EventKind::Pong {
                request: RequestId(seq),
            },
        }
    }

    fn at(seq: u64) -> Snapshot {
        Snapshot {
            scope: Scope::Runtime,
            seq: Seq(seq),
            bus: krad_protocol::BusSnapshot::default(),
            attention: krad_protocol::AttentionSnapshot::default(),
            health: krad_protocol::HealthSnapshot::default(),
            usage: krad_protocol::UsageSnapshot::default(),
            models: krad_protocol::ModelsSnapshot::default(),
            environments: Vec::new(),
            terminals: Vec::new(),
            hosts: Box::default(),
            chats: Vec::new(),
            opencode: krad_protocol::OpencodeSnapshot::default(),
            gateway: krad_protocol::GatewayState::default(),
            settings: Box::default(),
            git: Vec::new(),
            kraddies: Box::default(),
            runners: Box::default(),
            hosted: Vec::new(),
            problems: Vec::new(),
        }
    }

    fn drain(receiver: &mut mpsc::Receiver<Feed>) -> Vec<Feed> {
        std::iter::from_fn(|| receiver.try_recv().ok()).collect()
    }

    #[test]
    fn a_new_subscriber_starts_from_a_snapshot_then_follows_the_events() {
        let (feed, mut receiver) = mpsc::channel(8);
        let mut subscribers = Subscribers::default();
        subscribers.add(feed, None, Seq(0));
        subscribers.publish(&[pong(1)], || at(1));
        subscribers.publish(&[pong(2), pong(3)], || at(3));
        assert_eq!(
            drain(&mut receiver),
            vec![
                Feed::Snapshot(at(1)),
                Feed::Event(pong(2)),
                Feed::Event(pong(3)),
            ]
        );
    }

    #[test]
    fn a_subscriber_joining_mid_batch_gets_the_state_then_only_what_came_after() {
        let (feed, mut receiver) = mpsc::channel(8);
        let mut subscribers = Subscribers::default();
        subscribers.join(feed, at(1), 1);
        subscribers.publish(&[pong(1), pong(2)], || at(2));
        subscribers.publish(&[pong(3)], || at(3));
        assert_eq!(
            drain(&mut receiver),
            vec![
                Feed::Snapshot(at(1)),
                Feed::Event(pong(2)),
                Feed::Event(pong(3)),
            ]
        );
    }

    #[test]
    fn a_full_subscriber_is_marked_behind_and_resyncs_with_a_fresh_snapshot() {
        let (feed, mut receiver) = mpsc::channel(0);
        let mut subscribers = Subscribers::default();
        subscribers.add(feed, None, Seq(0));
        subscribers.publish(&[], || at(0));
        subscribers.publish(&[pong(1), pong(2)], || at(2));
        assert_eq!(subscribers.following[0].standing, Standing::Behind);
        assert_eq!(drain(&mut receiver), vec![Feed::Snapshot(at(0))]);

        subscribers.publish(&[pong(3)], || at(3));
        assert_eq!(subscribers.following[0].standing, Standing::Current);
        assert_eq!(drain(&mut receiver), vec![Feed::Snapshot(at(3))]);

        subscribers.publish(&[pong(4)], || at(4));
        assert_eq!(drain(&mut receiver), vec![Feed::Event(pong(4))]);
    }

    #[test]
    fn a_slow_subscriber_does_not_hold_back_the_others() {
        let (slow, _unread) = mpsc::channel(0);
        let (fast, mut receiver) = mpsc::channel(8);
        let mut subscribers = Subscribers::default();
        subscribers.add(slow, None, Seq(0));
        subscribers.add(fast, None, Seq(0));
        subscribers.publish(&[], || at(0));
        subscribers.publish(&[pong(1), pong(2)], || at(2));
        assert_eq!(
            drain(&mut receiver),
            vec![
                Feed::Snapshot(at(0)),
                Feed::Event(pong(1)),
                Feed::Event(pong(2)),
            ]
        );
    }

    #[test]
    fn a_subscriber_resuming_inside_the_ring_gets_only_the_missed_events() {
        let mut subscribers = Subscribers::default();
        subscribers.publish(&[pong(1), pong(2), pong(3)], || at(3));
        let (feed, mut receiver) = mpsc::channel(8);
        subscribers.add(feed, Some(Seq(1)), Seq(3));
        subscribers.publish(&[pong(4)], || at(4));
        assert_eq!(
            drain(&mut receiver),
            vec![
                Feed::Event(pong(2)),
                Feed::Event(pong(3)),
                Feed::Event(pong(4)),
            ]
        );
    }

    #[test]
    fn a_subscriber_resuming_from_before_the_ring_starts_from_a_snapshot() {
        let mut subscribers = Subscribers {
            following: Vec::new(),
            recent: Recent::with_capacity(1),
        };
        subscribers.publish(&[pong(1), pong(2), pong(3)], || at(3));
        let (feed, mut receiver) = mpsc::channel(8);
        subscribers.add(feed, Some(Seq(1)), Seq(3));
        subscribers.publish(&[pong(4)], || at(4));
        assert_eq!(drain(&mut receiver), vec![Feed::Snapshot(at(4))]);
        subscribers.publish(&[pong(5)], || at(5));
        assert_eq!(drain(&mut receiver), vec![Feed::Event(pong(5))]);
    }

    #[test]
    fn a_subscriber_that_left_is_dropped() {
        let (feed, receiver) = mpsc::channel(8);
        let mut subscribers = Subscribers::default();
        subscribers.add(feed, None, Seq(0));
        drop(receiver);
        subscribers.publish(&[pong(1)], || at(1));
        assert!(subscribers.following.is_empty());
    }

    #[test]
    fn stalled_subscriber_skips_snapshot_rebuilds_until_drained() {
        use std::cell::Cell;

        let capacity = 2;
        let (feed, mut receiver) = mpsc::channel(capacity);
        let queued = Arc::new(AtomicUsize::new(0));
        let mut subscribers = Subscribers::default();
        subscribers.add_tracked(feed, Arc::clone(&queued), capacity, None, Seq(0));

        let builds = Cell::new(0usize);
        let build = |seq: u64| {
            builds.set(builds.get() + 1);
            at(seq)
        };
        subscribers.publish(&[], || build(0));
        assert_eq!(builds.get(), 1);
        subscribers.publish(&[pong(1), pong(2), pong(3)], || build(3));
        assert_eq!(builds.get(), 1);
        subscribers.publish(&[pong(4)], || build(4));
        assert_eq!(builds.get(), 1);

        while receiver.try_recv().is_ok() {
            queued.fetch_sub(1, Ordering::AcqRel);
        }
        subscribers.publish(&[pong(5)], || build(5));
        assert_eq!(builds.get(), 2);
        assert_eq!(drain(&mut receiver), vec![Feed::Snapshot(at(5))]);
    }
}

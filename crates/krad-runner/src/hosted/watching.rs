use futures::FutureExt as _;
use krad_protocol::{AgentRef, ErrorCode, Message, Reply, RequestId, TerminalBytes};
use krad_runtime::{RuntimeHandle, TerminalWatch, WatchId};
use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread;

use super::outbox::{Answers, Outbox};

const WATCH_THREAD: &str = "krad-runner-terminal";
const NO_TERMINAL: &str = "this runtime runs no terminal of that name";
const NO_THREAD: &str = "the terminal could not be watched";
const STOPPED: &str = "the runtime has stopped";

struct WatchEntry {
    generation: u64,
    id: Option<WatchId>,
}

#[derive(Default)]
struct WatchMap {
    closed: bool,
    next_generation: u64,
    entries: HashMap<AgentRef, WatchEntry>,
}

#[derive(Default)]
pub(super) struct Watches(Mutex<WatchMap>);

impl Watches {
    fn lock(&self) -> MutexGuard<'_, WatchMap> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn begin(&self, terminal: &AgentRef) -> Option<(u64, Option<WatchId>)> {
        let mut map = self.lock();
        if map.closed {
            return None;
        }
        map.next_generation = map.next_generation.wrapping_add(1);
        let generation = map.next_generation;
        let previous = map
            .entries
            .insert(
                terminal.clone(),
                WatchEntry {
                    generation,
                    id: None,
                },
            )
            .and_then(|entry| entry.id);
        Some((generation, previous))
    }

    fn install(&self, terminal: &AgentRef, generation: u64, id: WatchId) -> bool {
        let mut map = self.lock();
        if map.closed {
            return false;
        }
        let Some(entry) = map.entries.get_mut(terminal) else {
            return false;
        };
        if entry.generation != generation {
            return false;
        }
        entry.id = Some(id);
        true
    }

    fn finish(&self, terminal: &AgentRef, generation: u64) {
        let mut map = self.lock();
        if map
            .entries
            .get(terminal)
            .is_some_and(|entry| entry.generation == generation)
        {
            map.entries.remove(terminal);
        }
    }

    fn remove(&self, terminal: &AgentRef) -> Option<WatchId> {
        self.lock()
            .entries
            .remove(terminal)
            .and_then(|entry| entry.id)
    }

    pub(super) fn close_all(&self, handle: &RuntimeHandle) {
        let active: Vec<(AgentRef, WatchId)> = {
            let mut map = self.lock();
            map.closed = true;
            map.entries
                .drain()
                .filter_map(|(terminal, entry)| entry.id.map(|id| (terminal, id)))
                .collect()
        };
        for (terminal, id) in active {
            handle.unwatch_terminal(terminal, id);
        }
    }
}

fn forward(terminal: &AgentRef, watch: TerminalWatch, outbox: &Outbox) {
    let replay = (!watch.replay.is_empty()).then_some(watch.replay);
    for bytes in replay.into_iter().chain(watch.bytes) {
        if !outbox.stream_terminal(TerminalBytes {
            terminal: terminal.clone(),
            bytes,
        }) {
            return;
        }
    }
}

fn watched(
    handle: &RuntimeHandle,
    watches: &Arc<Watches>,
    generation: u64,
    terminal: AgentRef,
    watch: Option<TerminalWatch>,
    outbox: Outbox,
) -> Reply {
    let Some(watch) = watch else {
        watches.finish(&terminal, generation);
        return Reply::refused(ErrorCode::NotFound, NO_TERMINAL);
    };
    let watch_id = watch.id;
    if !watches.install(&terminal, generation, watch_id) {
        handle.unwatch_terminal(terminal, watch_id);
        return Reply::Accepted;
    }
    let spawned = thread::Builder::new().name(WATCH_THREAD.to_owned()).spawn({
        let handle = handle.clone();
        let watches = Arc::clone(watches);
        let terminal = terminal.clone();
        move || {
            forward(&terminal, watch, &outbox);
            handle.unwatch_terminal(terminal.clone(), watch_id);
            watches.finish(&terminal, generation);
        }
    });
    if let Err(error) = spawned {
        tracing::warn!(%error, "a terminal watch could not start its thread");
        watches.finish(&terminal, generation);
        handle.unwatch_terminal(terminal, watch_id);
        return Reply::refused(ErrorCode::Unavailable, NO_THREAD);
    }
    Reply::Accepted
}

pub(super) fn watch_terminal(
    handle: &RuntimeHandle,
    (outbox, answers, watches): (&Outbox, &Answers, &Arc<Watches>),
    id: RequestId,
    terminal: AgentRef,
) {
    let Some((generation, previous)) = watches.begin(&terminal) else {
        outbox.send(Message::Reply {
            id,
            reply: Reply::refused(ErrorCode::Unavailable, STOPPED),
        });
        return;
    };
    if let Some(previous) = previous {
        handle.unwatch_terminal(terminal.clone(), previous);
    }
    let pending = handle.watch_terminal(terminal.clone());
    let handle = handle.clone();
    let outbox = outbox.clone();
    let watches = Arc::clone(watches);
    answers.wait_for(
        pending
            .map(move |watch| {
                let reply = if let Ok(watch) = watch {
                    watched(&handle, &watches, generation, terminal, watch, outbox)
                } else {
                    watches.finish(&terminal, generation);
                    Reply::refused(ErrorCode::Unavailable, STOPPED)
                };
                Some(Message::Reply { id, reply })
            })
            .boxed(),
    );
}

pub(super) fn unwatch_terminal(
    handle: &RuntimeHandle,
    watches: &Watches,
    terminal: AgentRef,
) -> Reply {
    if let Some(watch_id) = watches.remove(&terminal) {
        handle.unwatch_terminal(terminal, watch_id);
    }
    Reply::Accepted
}

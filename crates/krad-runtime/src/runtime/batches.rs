use krad_protocol::{
    Command, ErrorCode, Event, EventKind, Problem, ProblemScope, RuntimeCommand, Scope,
};
use std::sync::atomic::Ordering;
use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::time::{Duration, Instant};

use crate::chats::Shutdown;
use crate::handle::SHUTDOWN_BUDGET;
use crate::input::Input;
use crate::subscribers::Subscribers;
use crate::terminals::Settling;

use super::effects::EffectQueue;
use super::{answer_to, Runtime};

const TICK_INTERVAL: Duration = Duration::from_millis(100);
const MAX_INPUT_PER_BATCH: usize = 256;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Flow {
    Running,
    Stopping,
}

pub(super) struct RuntimeLoop {
    runtime: Runtime,
    subscribers: Subscribers,
}

impl RuntimeLoop {
    pub(super) fn new(runtime: Runtime) -> Self {
        Self {
            runtime,
            subscribers: Subscribers::default(),
        }
    }

    pub(super) fn run(mut self, input: &Receiver<Input>) {
        let mut next_tick = Instant::now() + TICK_INTERVAL;
        self.runtime.catch_up_kraddies();
        self.runtime.sweep_expired_archives();
        self.flush();
        let mut more = false;
        loop {
            let wait = if more {
                Duration::ZERO
            } else {
                next_tick.saturating_duration_since(Instant::now())
            };
            let mut batch = match input.recv_timeout(wait) {
                Ok(first) => vec![first],
                Err(RecvTimeoutError::Timeout) => Vec::new(),
                Err(RecvTimeoutError::Disconnected) => break,
            };
            batch.extend(input.try_iter().take(MAX_INPUT_PER_BATCH - 1));
            more = batch.len() >= MAX_INPUT_PER_BATCH;
            let unread = self.runtime.outbox.len();
            if Instant::now() >= next_tick {
                next_tick = Instant::now() + TICK_INTERVAL;
                batch.push(Input::Tick);
            }
            let mut flow = Flow::Running;
            for input in batch {
                if self.apply(input) == Flow::Stopping {
                    flow = Flow::Stopping;
                }
            }
            if self.runtime.terminals.pumped(&mut self.runtime.outbox) {
                more = true;
            }
            self.drain_effects(unread);
            self.flush();
            if flow == Flow::Stopping {
                break;
            }
        }
        self.runtime.terminals.stop();
        let mut shutdown = Shutdown::new(Instant::now() + SHUTDOWN_BUDGET);
        self.runtime
            .chats
            .shutdown(&mut shutdown, &mut self.runtime.outbox);
        self.runtime.kraddies.shutdown(&mut shutdown);
        shutdown.finish();
        self.runtime.stopped.store(true, Ordering::Release);
        tracing::info!("runtime stopped");
    }

    fn drain_effects(&mut self, unread: usize) {
        self.runtime.hear_chats();
        let mid = self.runtime.outbox.len();
        let mut effects = EffectQueue::collect(&self.runtime.outbox[unread..mid]);
        self.runtime
            .decide_agent_states(effects.take_agents(), mid > unread);
        self.runtime.keep_chat_resumes();
        self.runtime.follow_workers();
        self.runtime.report_workers();
        self.runtime.follow_teams();
        self.runtime.follow_kraddie_runs();
        self.runtime.follow_variants();
        self.runtime.digest_ended_chats();
        effects.extend_from(&self.runtime.outbox[mid..]);
        self.runtime.hear_kraddie_events(effects.take_apps());
        self.runtime.settle_waiters();
        self.runtime
            .hear_ended_terminals(&effects.take_ended_terminals());
        self.runtime
            .follow_connections(effects.take_connected_hosts());
        self.runtime.settle_cloud_runs();
    }

    fn apply(&mut self, input: Input) -> Flow {
        match input {
            Input::Subscribe {
                feed,
                queued,
                capacity,
                since: Some(since),
            } => {
                self.subscribers
                    .add_tracked(feed, queued, capacity, Some(since), self.runtime.seq);
                self.runtime.subscriber_count = self.subscribers.count();
                Flow::Running
            }
            Input::Subscribe {
                feed,
                queued,
                capacity,
                since: None,
            } => {
                let snapshot = self.runtime.snapshot(Scope::Runtime);
                self.subscribers.join_tracked(
                    feed,
                    queued,
                    capacity,
                    snapshot,
                    self.runtime.outbox.len(),
                );
                self.runtime.subscriber_count = self.subscribers.count();
                Flow::Running
            }
            other => self.runtime.apply(other),
        }
    }

    fn flush(&mut self) {
        let events = self.runtime.prepare_flush();
        let runtime = &self.runtime;
        self.subscribers
            .publish(&events, || runtime.snapshot(Scope::Runtime));
        self.runtime.subscriber_count = self.subscribers.count();
    }
}

impl Runtime {
    fn apply(&mut self, input: Input) -> Flow {
        match input {
            Input::Command {
                command: Command::Runtime(RuntimeCommand::Settle),
                reply,
                ..
            } => self.settle(reply),
            Input::Command {
                id,
                command,
                reply,
                answered,
            } => {
                let answer = self.execute(id, command, answered);
                answer_to(reply, answer);
            }
            Input::Subscribe { .. } => unreachable!(),
            Input::Snapshot { scope, reply } => answer_to(reply, self.snapshot(scope)),
            Input::Settings(reply) => answer_to(reply, self.settings.current.clone()),
            Input::Stop => return Flow::Stopping,
            Input::WebhookTested(tested) => self.outbox.push(EventKind::WebhookTested(tested)),
            Input::Tick => self.tick(),
            Input::OpenTerminal {
                terminal,
                launch,
                shared,
            } => self
                .terminals
                .open(terminal, launch, shared, &mut self.outbox),
            Input::TerminalAction { terminal, action } => {
                self.terminals.act(&terminal, action, &mut self.outbox);
            }
            Input::WatchTerminal { terminal, reply } => {
                answer_to(reply, self.terminals.watch(&terminal));
            }
            Input::UnwatchTerminal { terminal, watch } => {
                self.terminals.unwatch(&terminal, watch);
            }
            Input::TerminalPalette(palette) => self.terminals.recolor(palette),
            Input::Runner(runner) => self.apply_runner_input(runner),
            Input::MachineChannel {
                environment,
                channel,
            } => self.hand_machine_channel(&environment, channel),
            Input::ArchiveChange { id, change, reply } => {
                let result = self.change_archive(id, &change);
                answer_to(reply, result);
            }
            Input::Wake => {}
            chat @ (Input::Team { .. }
            | Input::Handoff { .. }
            | Input::OpenChat { .. }
            | Input::OfferBuffers { .. }
            | Input::Opencode(_)) => {
                self.apply_chat_input(chat);
            }
            Input::JobDone(done) => self.job_done(done),
            Input::SettingsNotSaved(error) => self.settings.not_saved(error, &mut self.outbox),
            Input::LayoutNotSaved(error) => self.record_problem(Problem {
                scope: ProblemScope::Runtime,
                code: ErrorCode::Unavailable,
                message: format!("Could not save state.json: {error}"),
            }),
            Input::KraddieNotSaved(error) => self.outbox.push(EventKind::KraddieNotSaved { error }),
            Input::DigestHeard { chat, reply } => self.digest_heard(&chat, reply),
            Input::Bus(incoming) => self.answer_bus(incoming),
            bus_input => self.apply_bus(bus_input),
        }
        Flow::Running
    }

    pub(super) fn save_terminal_metas(&mut self, settling: Settling) {
        let environments = &self.environments;
        let metas = self
            .terminals
            .metas(self.clock.instant(), settling, |terminal| {
                environments.knows(&terminal.environment)
            });
        for (terminal, meta) in metas {
            self.environments.put_meta(terminal, meta, &mut self.outbox);
        }
    }

    fn prepare_flush(&mut self) -> Vec<Event> {
        self.save_terminal_metas(Settling::No);
        self.publish_session_events();
        self.environments.flush();
        self.settings.flush();
        self.kraddies.flush(&mut self.outbox);
        self.terminals.render(&mut self.outbox);
        let events: Vec<Event> = self
            .outbox
            .drain(..)
            .map(|kind| {
                self.seq = self.seq.next();
                Event {
                    seq: self.seq,
                    kind,
                }
            })
            .collect();
        if let Some(own) = &self.runners.own {
            self.runners.activity.heard(own, &events);
        }
        events
    }
}

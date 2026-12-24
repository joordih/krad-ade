mod action;
mod launch;
mod program;
mod pump;
mod remote_pty;
mod terminal;
mod typed;
pub(crate) mod typist;
mod view;
mod watch;

pub use action::{TerminalAction, TerminalTail};
pub use launch::{
    remote_terminal, remote_terminal_opener, HostShell, OutputTap, TerminalLaunch, TerminalPlace,
};
pub use view::{ShownImage, TerminalFrame, TerminalStatus, TerminalSurface, TerminalView};
pub use watch::{TerminalWatch, WatchId};

pub(crate) use typed::Typed;
pub(crate) use view::Shared;

use krad_domain::{AgentState, ProcessRun, StateReport, TerminalMeta};
use krad_protocol::{
    AgentRef, ErrorCode, EventKind, Reply, TerminalClassified, TerminalCommand, TerminalSummary,
};
use krad_session::{
    run_spawn_job, AnsiPalette, FirstInput, LiveSession, PtyInput, PumpMsg, PumpSink as _,
    SpawnJob, VtEngine, DEFAULT_COLS, DEFAULT_ROWS, THREAD_IO_NAME, XTERM_PALETTE,
};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::AtomicBool;
use std::sync::mpsc::{channel, Receiver, SyncSender};
use std::sync::Arc;
use std::time::Instant;

use self::launch::Placed;
use self::pump::{PumpQueue, Pumped};
use self::terminal::{Generation, Opened, Terminal, Written};
use self::watch::Watchers;
use crate::input::Input;
use crate::runtime::refused;

const UNKNOWN_TERMINAL: &str = "this runtime runs no terminal of that name";
const ENGINE_FAILED: &str = "The terminal could not start";
const PLACEMENT_FAILED: &str = "The terminal could not start on the host";
const BAD_TERMINAL_SIZE: &str = "the terminal size is out of bounds";
const MAX_PUMP_PER_BATCH: usize = 256;
const MAX_TERMINAL_COLS: u16 = 1000;
const MAX_TERMINAL_ROWS: u16 = 1000;
const MAX_CELL_PX: u16 = 256;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Settling {
    No,
    Now,
}

pub(crate) struct Terminals {
    live: HashMap<AgentRef, Terminal>,
    pumped: Receiver<Pumped>,
    queue: PumpQueue,
    palette: AnsiPalette,
    generations: u64,
    watchers: Watchers,
    program: Vec<(AgentRef, StateReport)>,
}

impl std::fmt::Debug for Terminals {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("Terminals")
            .field("live", &self.live.len())
            .finish_non_exhaustive()
    }
}

impl Terminals {
    pub(crate) fn new(wake: SyncSender<Input>) -> Self {
        let (queue, pumped) = PumpQueue::open(wake);
        Self {
            live: HashMap::new(),
            pumped,
            queue,
            palette: XTERM_PALETTE,
            generations: 0,
            watchers: Watchers::default(),
            program: Vec::new(),
        }
    }

    #[tracing::instrument(skip_all, fields(terminal = terminal.terminal.as_u64()))]
    pub(crate) fn open(
        &mut self,
        terminal: AgentRef,
        launch: TerminalLaunch,
        shared: Arc<Shared>,
        outbox: &mut Vec<EventKind>,
    ) {
        if let Some(replaced) = self.live.remove(&terminal) {
            replaced.kill();
        }
        self.program.push((terminal.clone(), StateReport::Reset));
        self.generations += 1;
        let generation = Generation(self.generations);
        let mut engine = match VtEngine::new(DEFAULT_COLS.into(), DEFAULT_ROWS.into()) {
            Ok(engine) => engine,
            Err(error) => {
                let error = format!("{ENGINE_FAILED}: {error}");
                return Self::refuse(terminal, &shared, &error, outbox);
            }
        };
        engine.push_text_lines(&launch.prefill);
        let (writer_tx, inbox) = channel();
        if let Some(typed) = launch.typed {
            drop(writer_tx.send(PtyInput::Bytes(typed)));
        }
        let cancelled = Arc::new(AtomicBool::new(false));
        let session = LiveSession {
            engine,
            writer_tx,
            killer: None,
            cancelled: Arc::clone(&cancelled),
            state: ProcessRun::Running,
            last_output: Instant::now(),
            cwd: None,
            first_input: FirstInput::default(),
        };
        let opened = Opened {
            generation,
            session,
            harness: launch.harness,
            shared,
            tap: launch.tap,
        };
        self.live.insert(terminal.clone(), Terminal::new(opened));
        let placed = Placed {
            program: launch.program,
            args: launch.args,
            cwd: launch.cwd,
            vars: launch.vars,
            opener: None,
        };
        let mut pump = self.queue.of(generation);
        let env = terminal.environment.clone();
        let id = terminal.terminal;
        let spawned = std::thread::Builder::new()
            .name(THREAD_IO_NAME.to_owned())
            .spawn(move || {
                let placed = match placed.place(launch.place) {
                    Ok(placed) => placed,
                    Err(error) => {
                        let failure = format!("{PLACEMENT_FAILED}: {error}");
                        pump.deliver(PumpMsg::SpawnFailed(env, id, failure));
                        return;
                    }
                };
                run_spawn_job(SpawnJob {
                    env,
                    id,
                    program: placed.program,
                    args: placed.args,
                    cwd: placed.cwd,
                    vars: placed.vars,
                    pump,
                    cancelled,
                    inbox,
                    opener: placed.opener,
                });
            });
        if let Err(error) = spawned {
            self.ended(&terminal, outbox, |live| live.fail(error.to_string()));
        }
    }

    pub(crate) fn refuse(
        terminal: AgentRef,
        shared: &Shared,
        error: &str,
        outbox: &mut Vec<EventKind>,
    ) {
        let run = ProcessRun::Failed {
            error: error.to_owned(),
        };
        shared.set_status(TerminalStatus {
            run: run.clone(),
            ..TerminalStatus::default()
        });
        outbox.push(EventKind::TerminalEnded(TerminalSummary {
            terminal,
            run,
            program: Vec::new(),
        }));
    }

    pub(crate) fn take_program_reports(&mut self) -> Vec<(AgentRef, StateReport)> {
        std::mem::take(&mut self.program)
    }

    pub(crate) fn runs(&self, terminal: &AgentRef) -> bool {
        self.live
            .get(terminal)
            .is_some_and(|live| live.run().is_running())
    }

    pub(crate) fn state(&self, terminal: &AgentRef) -> Option<AgentState> {
        self.live.get(terminal).and_then(Terminal::state)
    }

    pub(crate) fn cwd(&self, terminal: &AgentRef) -> Option<PathBuf> {
        self.live.get(terminal).and_then(Terminal::cwd)
    }

    pub(crate) fn close_environment(&mut self, environment: &str) {
        let closing: Vec<_> = self
            .live
            .keys()
            .filter(|key| key.environment.as_str() == environment)
            .cloned()
            .collect();
        for key in closing {
            self.close(&key);
        }
    }

    pub(crate) fn close(&mut self, terminal: &AgentRef) -> bool {
        self.watchers.forget(terminal);
        self.live.remove(terminal).map(Terminal::kill).is_some()
    }

    pub(crate) fn watch(&mut self, terminal: &AgentRef) -> Option<TerminalWatch> {
        self.live
            .contains_key(terminal)
            .then(|| self.watchers.watch(terminal))
    }

    pub(crate) fn unwatch(&mut self, terminal: &AgentRef, id: WatchId) {
        self.watchers.unwatch(terminal, id);
    }

    pub(crate) fn pumped(&mut self, outbox: &mut Vec<EventKind>) -> bool {
        for _ in 0..MAX_PUMP_PER_BATCH {
            let Ok(Pumped { generation, msg }) = self.pumped.try_recv() else {
                return false;
            };
            self.apply(generation, msg, outbox);
        }
        true
    }

    fn apply(&mut self, generation: Generation, msg: PumpMsg, outbox: &mut Vec<EventKind>) {
        let (environment, terminal) = match &msg {
            PumpMsg::Output(env, id, _)
            | PumpMsg::Ready(env, id, ..)
            | PumpMsg::Exited(env, id, _)
            | PumpMsg::SpawnFailed(env, id, _) => (env.clone(), *id),
        };
        let key = AgentRef {
            environment,
            terminal,
        };
        if self
            .live
            .get(&key)
            .is_none_or(|live| live.generation != generation)
        {
            return;
        }
        match msg {
            PumpMsg::Output(_, _, bytes) => {
                let Some(live) = self.live.get_mut(&key) else {
                    return;
                };
                self.watchers.heard(&key, &bytes);
                let classified_state = live.feed(&bytes);
                self.program.extend(
                    live.program_signals()
                        .iter()
                        .filter_map(program::state_report)
                        .map(|report| (key.clone(), report)),
                );
                if let Some(state) = classified_state {
                    outbox.push(classified(key, state));
                }
            }
            PumpMsg::Ready(_, _, cwd, _, killer) => {
                if let Some(live) = self.live.get_mut(&key) {
                    live.ready(cwd, killer);
                }
            }
            PumpMsg::Exited(_, _, code) => self.ended(&key, outbox, |live| live.exit(code)),
            PumpMsg::SpawnFailed(_, _, error) => self.ended(&key, outbox, |live| live.fail(error)),
        }
    }

    fn ended(
        &mut self,
        key: &AgentRef,
        outbox: &mut Vec<EventKind>,
        end: impl FnOnce(&mut Terminal),
    ) {
        let Some(live) = self.live.get_mut(key) else {
            return;
        };
        end(live);
        outbox.push(EventKind::TerminalEnded(TerminalSummary {
            terminal: key.clone(),
            run: live.run().clone(),
            program: Vec::new(),
        }));
    }

    pub(crate) fn execute(
        &mut self,
        command: TerminalCommand,
        outbox: &mut Vec<EventKind>,
    ) -> Option<Reply> {
        let terminal = match &command {
            TerminalCommand::Write { terminal, .. }
            | TerminalCommand::Resize { terminal, .. }
            | TerminalCommand::Scroll { terminal, .. }
            | TerminalCommand::Close { terminal } => terminal.clone(),
            TerminalCommand::Open { .. }
            | TerminalCommand::OpenMissing { .. }
            | TerminalCommand::Type { .. }
            | TerminalCommand::Watch { .. }
            | TerminalCommand::Unwatch { .. }
            | TerminalCommand::Seen { .. }
            | TerminalCommand::Unknown => return None,
        };
        if let TerminalCommand::Close { terminal } = command {
            return Some(if self.close(&terminal) {
                Reply::Accepted
            } else {
                refused(ErrorCode::NotFound, UNKNOWN_TERMINAL)
            });
        }
        let Some(live) = self.live.get_mut(&terminal) else {
            return Some(refused(ErrorCode::NotFound, UNKNOWN_TERMINAL));
        };
        match command {
            TerminalCommand::Write { bytes, by, .. } => {
                if live.write(bytes, by) == Written::Lost && !live.run().is_running() {
                    self.ended(&terminal, outbox, |_| {});
                }
            }
            TerminalCommand::Resize { size, .. } => {
                if size.cols == 0
                    || size.rows == 0
                    || size.cols > MAX_TERMINAL_COLS
                    || size.rows > MAX_TERMINAL_ROWS
                    || size.cell_width_px > MAX_CELL_PX
                    || size.cell_height_px > MAX_CELL_PX
                {
                    return Some(refused(ErrorCode::Invalid, BAD_TERMINAL_SIZE));
                }
                live.resize(size);
            }
            TerminalCommand::Scroll { scroll, .. } => live.scroll(scroll),
            TerminalCommand::Close { .. }
            | TerminalCommand::Open { .. }
            | TerminalCommand::OpenMissing { .. }
            | TerminalCommand::Type { .. }
            | TerminalCommand::Watch { .. }
            | TerminalCommand::Unwatch { .. }
            | TerminalCommand::Seen { .. }
            | TerminalCommand::Unknown => {}
        }
        Some(Reply::Accepted)
    }

    pub(crate) fn act(
        &mut self,
        terminal: &AgentRef,
        action: TerminalAction,
        outbox: &mut Vec<EventKind>,
    ) {
        let Some(live) = self.live.get_mut(terminal) else {
            action.unanswered();
            return;
        };
        if live.act(action) == Written::Lost && !live.run().is_running() {
            self.ended(terminal, outbox, |_| {});
        }
    }

    pub(crate) fn recolor(&mut self, palette: AnsiPalette) {
        if palette == self.palette {
            return;
        }
        self.palette = palette;
        self.live.values_mut().for_each(Terminal::recolor);
    }

    pub(crate) fn tick(&mut self, now: Instant, outbox: &mut Vec<EventKind>) {
        for (key, live) in &mut self.live {
            if let Some(state) = live.reclassify(now) {
                outbox.push(classified(key.clone(), state));
            }
        }
    }

    pub(crate) fn render(&mut self, outbox: &mut Vec<EventKind>) {
        for (key, live) in &mut self.live {
            if live.render(&self.palette) {
                outbox.push(EventKind::TerminalChanged {
                    terminal: key.clone(),
                });
            }
        }
    }

    pub(crate) fn metas(
        &mut self,
        now: Instant,
        settling: Settling,
        kept: impl Fn(&AgentRef) -> bool,
    ) -> Vec<(AgentRef, TerminalMeta)> {
        self.live
            .iter_mut()
            .filter(|(key, live)| kept(key) && live.meta_due(now, settling == Settling::Now))
            .map(|(key, live)| (key.clone(), live.meta(now)))
            .collect()
    }

    pub(crate) fn snapshot(&self) -> Vec<TerminalSummary> {
        self.live
            .iter()
            .map(|(terminal, live)| TerminalSummary {
                terminal: terminal.clone(),
                run: live.run().clone(),
                program: Vec::new(),
            })
            .collect()
    }

    pub(crate) fn stop(&mut self) {
        self.watchers.clear();
        self.live.drain().for_each(|(_, live)| live.kill());
    }
}

const fn classified(terminal: AgentRef, state: krad_domain::AgentState) -> EventKind {
    EventKind::TerminalClassified(TerminalClassified { terminal, state })
}

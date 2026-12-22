#[cfg(test)]
mod tests;
mod view;
#[cfg(test)]
use view::color_line;
#[cfg(test)]
use view::scaled_view;
pub(crate) use view::{editor_view, view};
mod clipboard;
pub(crate) use clipboard::copy_output;
mod direct;
pub(crate) mod split;
use split::Slot;
mod profiles;
pub(crate) use profiles::{detect_profiles, profiles, Profile};
mod offer;
pub(crate) use offer::Offer;
mod find;
pub(crate) use find::FIELD;
mod grid;
pub(crate) mod start;

use crate::{
    ui::tokens::{ink, label, mono, DIM, FG, RAISED},
    State,
};
use rune::Tx;
use std::sync::{
    mpsc::{channel, Receiver, Sender, TryRecvError},
    Arc,
};

const GREEN: u32 = 0x006b_d586;
const RED: u32 = 0x00f1_7471;
const YELLOW: u32 = 0x00fd_e280;
const CYAN: u32 = 0x0065_d9eb;
const TERM_FONT: f32 = 13.;
const LINE_HEIGHT: f32 = 22.;
const INPUT_HEIGHT: f32 = 38.;
const PROMPT_SCAN_LIMIT: usize = 80;
pub(crate) const INPUT_KEY: &str = "terminal-command";
const START_KEY: &str = "terminal-start";
const UNAVAILABLE: &str = "Runtime unavailable · Read only";

pub(crate) enum Action {
    Start,
    Profile(Profile),
    Write(Vec<u8>),
    Key(krad_runtime::TerminalAction),
    Resize(krad_domain::GridSize),
}

pub(crate) enum Update {
    Idle,
    Running,
    Lines(krad_runtime::TerminalTail),
    Error(String),
}

pub(crate) struct Query {
    pub(crate) wake: Option<rune::Waker>,
    pub(crate) profile_dir: Option<std::path::PathBuf>,
    pub(crate) target: start::Target,
    pub(crate) input: Receiver<Action>,
    history_request: Receiver<find::Reply>,
    pub(crate) output: Sender<Update>,
}

#[derive(Default, PartialEq, Eq)]
enum Status {
    #[default]
    Idle,
    Connecting,
    Running,
    Error(String),
}

pub(crate) struct Model {
    slot: Slot,
    pub(crate) copy_mode: krad_domain::CopyMode,
    pub(crate) font: krad_domain::FontChoice,
    target: Option<start::Target>,
    input: Option<Sender<Action>>,
    output: Option<Receiver<Update>>,
    status: Status,
    grid: grid::Grid,
    history_request: Option<Sender<find::Reply>>,
    search: Option<find::Search>,
    lines: Arc<[String]>,
    cursor: Option<(usize, usize)>,
    paste: Option<Arc<[String]>>,
    focus_agent: Option<krad_domain::TerminalId>,
}

impl Default for Model {
    fn default() -> Self {
        Self {
            slot: Slot::Main,
            copy_mode: krad_domain::CopyMode::default(),
            font: krad_domain::FontChoice::default(),
            target: None,
            input: None,
            output: None,
            status: Status::Idle,
            grid: grid::Grid::default(),
            history_request: None,
            search: None,
            lines: Arc::default(),
            cursor: None,
            paste: None,
            focus_agent: None,
        }
    }
}

impl Model {
    pub(crate) fn focus_agent(&mut self, id: krad_domain::TerminalId) {
        self.focus_agent = Some(id);
    }
    pub(super) fn attached(&self, id: krad_domain::TerminalId) -> bool {
        self.connected() && self.target.as_ref().is_some_and(|t| t.key.terminal == id)
    }
    pub(crate) fn sync_target(&mut self, target: Option<start::Target>) -> Option<Query> {
        if self.target == target {
            return None;
        }
        self.disconnect();
        let next = target?;
        let (action_tx, action_rx) = channel();
        let (update_tx, update_rx) = channel();
        self.target = Some(next.clone());
        self.input = Some(action_tx);
        let (sender, history_request) = channel();
        self.history_request = Some(sender);
        self.output = Some(update_rx);
        self.status = Status::Connecting;
        Some(Query {
            wake: None,
            profile_dir: None,
            target: next,
            input: action_rx,
            history_request,
            output: update_tx,
        })
    }

    pub(crate) fn disconnect(&mut self) {
        if self.target.take().is_some() {
            self.search = None;
        }
        self.history_request = None;
        self.input = None;
        self.output = None;
        self.status = Status::Idle;
        self.paste = None;
        self.grid.reset();
        self.lines = Arc::default();
        self.cursor = None;
    }

    pub(crate) fn connected(&self) -> bool {
        self.input.is_some()
    }

    pub(crate) fn unavailable(&mut self) {
        self.input = None;
        self.output = None;
        self.paste = None;
        self.status = Status::Error(UNAVAILABLE.into());
    }

    pub(crate) fn poll(&mut self, tx: &mut Tx) -> bool {
        let mut changed = false;
        loop {
            let next = self.output.as_ref().map(Receiver::try_recv);
            match next {
                Some(Ok(update)) => {
                    changed |= !matches!(update, Update::Lines(_))
                        || self
                            .search
                            .as_ref()
                            .and_then(find::Search::snapshot)
                            .is_none();
                    self.apply(update);
                }
                Some(Err(TryRecvError::Disconnected)) => {
                    self.input = None;
                    self.output = None;
                    if matches!(self.status, Status::Connecting | Status::Running) {
                        self.status = Status::Idle;
                    }
                    changed = true;
                    break;
                }
                Some(Err(TryRecvError::Empty)) | None => break,
            }
        }
        if self.status != Status::Running {
            self.paste = None;
        }
        self.sync_grid(grid::PACE);
        if self.status == Status::Running {
            if let Some(wait) = self.grid.pending_delay(std::time::Instant::now()) {
                tx.wake_after(wait);
            }
        }
        changed
    }

    fn apply(&mut self, update: Update) {
        match update {
            Update::Idle => {
                self.status = Status::Idle;
            }
            Update::Running => {
                self.status = Status::Running;
                self.sync_grid(grid::PACE);
            }
            Update::Lines(tail) => {
                self.lines = tail.lines.into();
                self.cursor = tail.cursor.map(|p| (p.row, p.col));
            }
            Update::Error(message) => {
                self.status = Status::Error(message);
                self.input = None;
                self.output = None;
            }
        }
    }

    pub(crate) fn can_start(&self, id: krad_domain::TerminalId) -> bool {
        self.attached(id) && self.status == Status::Idle
    }

    pub(crate) fn open_when_ready(
        &mut self,
        id: krad_domain::TerminalId,
        profile: Option<Profile>,
        focus: bool,
        tx: &mut Tx,
    ) -> bool {
        if self.target.as_ref().is_none_or(|t| t.key.terminal != id)
            || self.status == Status::Connecting
        {
            return false;
        }
        if self.connected() {
            self.start(profile.map_or(Action::Start, Action::Profile));
            if focus {
                tx.focus(INPUT_KEY, false);
            }
        }
        true
    }

    pub(crate) fn start_shell(&mut self) {
        self.start(Action::Start);
    }

    fn start(&mut self, action: Action) {
        if !matches!(self.status, Status::Idle) {
            return;
        }
        let Some(input) = &self.input else {
            return;
        };
        if input.send(action).is_ok() {
            self.status = Status::Connecting;
        } else {
            self.input = None;
            self.output = None;
            self.status = Status::Error("Terminal disconnected.".into());
        }
    }
}

#[cfg(all(test, unix))]
#[path = "../../../tests/flows/terminal_pty/suite.rs"]
mod pty;

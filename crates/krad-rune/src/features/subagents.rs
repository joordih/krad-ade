use super::{
    attention::ago,
    chat::{self, Messages, WorkerInfo, WorkerKind, WorkerTarget},
};
use crate::ui::glyphs::{Glyph, Mark};
use crate::{
    ui::motion,
    ui::tokens::{button, icon, ink, label, DARK, DIM, FG, GOLD, GREEN, RED, SOFT},
    State,
};
use krad_domain::{Effort, SessionId, TerminalId};
use krad_protocol::{AgentRef, ChatAsk, HistoryAsk};
use rune::{col, el, row, El, ScrollSpec, TextEdit, Tx};
use std::time::{Duration, SystemTime};

mod composer;
mod list;
mod report;
mod timeline;
use composer::composer;
#[cfg(test)]
pub(crate) use composer::{DRAFT, SEND_LABEL, STOP_LABEL};
pub(crate) use list::list;
pub(crate) use report::cards;
pub(crate) use timeline::{flush, started_by, Started};

const LOGO: f32 = 28.;
const DOT: f32 = 8.;
const SUBHEADER: f32 = 44.;
const CONTROL: f32 = 28.;
const MESSAGE_ESTIMATE: f32 = 72.;
const BACK_ICON: Mark = Mark::new(Glyph::ChevronLeft, "M10 3 5 8l5 5");
const OPEN_ICON: Mark = Mark::new(Glyph::External, "M6 3h7v7M13 3 4 12");
pub(crate) const BACK: &str = "Back to subagents";
pub(crate) const FULL: &str = "Open in its own session";
const A_SECOND: Duration = Duration::from_secs(1);
const NO_TIME: &str = "0s";
const SEPARATOR: &str = " · ";
const BLUE: u32 = 0x75_b9fb;
const CLOSED_NOTE: &str = "This subagent is closed. Ask the chat to reopen it to go on.";

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Subagent {
    pub(crate) chat: AgentRef,
    pub(crate) place: Option<String>,
    pub(crate) session: Option<SessionId>,
    pub(crate) name: String,
    pub(crate) harness: String,
    pub(crate) kind: WorkerKind,
    pub(crate) status: String,
    pub(crate) model: String,
    pub(crate) effort: Option<Effort>,
    pub(crate) line: String,
    pub(crate) since: Option<SystemTime>,
    pub(crate) until: Option<SystemTime>,
    pub(crate) is_live: bool,
    pub(crate) history: Option<HistoryAsk>,
}

impl Subagent {
    pub(crate) fn open(&self) -> Option<WorkerInfo> {
        Some(WorkerInfo {
            target: self.target()?,
            name: self.name.clone(),
            status: self.status.clone(),
            harness: self.harness.clone(),
            kind: self.kind,
        })
    }

    fn target(&self) -> Option<WorkerTarget> {
        Some(WorkerTarget {
            session: self.session?,
            chat: self.chat.clone(),
        })
    }

    pub(crate) fn is_running(&self) -> bool {
        self.kind == WorkerKind::Running
    }

    fn is_active(&self) -> bool {
        matches!(self.kind, WorkerKind::Running | WorkerKind::Waiting)
    }

    fn took(&self, now: SystemTime) -> Option<String> {
        Some(elapsed(self.since?, self.until.unwrap_or(now)))
    }

    fn setup(&self) -> String {
        let effort = self.effort.map(Effort::label);
        [Some(self.model.as_str()), effort]
            .into_iter()
            .flatten()
            .filter(|part| !part.is_empty())
            .collect::<Vec<_>>()
            .join(SEPARATOR)
    }

    fn outcome(&self) -> &str {
        if self.kind == WorkerKind::Done && self.session.is_some() && self.until.is_some() {
            "Done"
        } else {
            &self.status
        }
    }

    fn detail(&self) -> String {
        let last = if self.line.is_empty() || self.kind != WorkerKind::Done {
            self.outcome()
        } else {
            &self.line
        };
        [self.place.as_deref().unwrap_or_default(), &self.model, last]
            .into_iter()
            .filter(|part| !part.is_empty())
            .collect::<Vec<_>>()
            .join(SEPARATOR)
    }

    fn help(&self, now: SystemTime) -> String {
        let mut parts = vec![
            self.harness.clone(),
            self.setup(),
            self.place.clone().unwrap_or_default(),
            self.outcome().to_owned(),
        ];
        parts.extend(self.took(now));
        parts.retain(|part| !part.is_empty());
        parts.join(SEPARATOR)
    }
}

fn elapsed(since: SystemTime, until: SystemTime) -> String {
    if until.duration_since(since).unwrap_or_default() < A_SECOND {
        return NO_TIME.to_owned();
    }
    ago(until, since)
}

fn tally(agents: &[&Subagent]) -> String {
    [
        (WorkerKind::Running, "working"),
        (WorkerKind::Waiting, "waiting"),
        (WorkerKind::Done, "done"),
        (WorkerKind::Error, "failed"),
    ]
    .into_iter()
    .filter_map(
        |(kind, name)| match agents.iter().filter(|agent| agent.kind == kind).count() {
            0 => None,
            n => Some(format!("{n} {name}")),
        },
    )
    .collect::<Vec<_>>()
    .join(SEPARATOR)
}

fn headcount(count: usize) -> String {
    match count {
        1 => "1 subagent".to_owned(),
        n => format!("{n} subagents"),
    }
}

const fn tint(kind: WorkerKind) -> u32 {
    match kind {
        WorkerKind::Running => BLUE,
        WorkerKind::Waiting => GOLD,
        WorkerKind::Done => GREEN,
        WorkerKind::Error => RED,
    }
}

fn logo(harness: &str, kind: WorkerKind) -> El {
    el().size(LOGO, LOGO)
        .center()
        .child(crate::ui::provider::mark(harness))
        .child(
            el().absolute(LOGO - DOT - 1., LOGO - DOT - 1.)
                .size(DOT, DOT)
                .radius(DOT / 2.)
                .fill(ink(tint(kind)))
                .border(1.5, ink(DARK)),
        )
}

pub(crate) fn row_key(chat: &AgentRef) -> String {
    format!("subagent-{}-{}", chat.environment.as_str(), chat.terminal.0)
}

#[derive(Clone, Copy)]
pub(crate) struct Opened<'a> {
    pub(crate) agent: &'a Subagent,
    pub(crate) messages: Result<&'a Messages, &'a str>,
    pub(crate) draft: &'a TextEdit,
    pub(crate) ask: Option<(&'a ChatAsk, usize)>,
    pub(crate) response: &'a chat::Model,
    pub(crate) problem: Option<&'a str>,
    pub(crate) now: SystemTime,
}

fn control(name: &'static str, path: Mark) -> El {
    button(name)
        .help(name)
        .press_on_return()
        .size(CONTROL, CONTROL)
        .child(icon(path, 16., SOFT))
}

fn subheader(agent: &Subagent, now: SystemTime) -> El {
    let mut state = agent.outcome().to_owned();
    if let Some(took) = agent.took(now) {
        state = format!("{state} · {took}");
    }
    let mut bar = row()
        .key("subagent-header")
        .h(SUBHEADER)
        .px(10.)
        .gap(6.)
        .center_y()
        .child(control(BACK, BACK_ICON).on_press(|s: &mut State| s.home.close_subagent()))
        .child(logo(&agent.harness, agent.kind))
        .child(
            label(&agent.name, 14., FG)
                .grow(1.)
                .w(0.)
                .min_w(0.)
                .truncate_fade(),
        )
        .child(label(state, 12., DIM).max_w(180.).truncate_fade());
    if let Some(target) = agent.target() {
        bar = bar.child(
            control(FULL, OPEN_ICON).on_press(move |s: &mut State| s.home.open_worker(&target)),
        );
    }
    bar
}

fn transcript(id: TerminalId, messages: &Messages) -> El {
    let messages = messages.clone();
    let count = messages.len();
    col()
        .key(format!("subagent-messages-{}", id.0))
        .grow(1.)
        .min_h(0.)
        .selection_group(true)
        .scroll(ScrollSpec::stick_bottom())
        .child(
            col()
                .w_full()
                .growth(motion::ANSWERS)
                .virtual_rows_version(count)
                .virtual_rows(
                    count,
                    MESSAGE_ESTIMATE,
                    move |_: &State, i| format!("subagent-message-{}-{i}", id.0).into(),
                    move |s: &State, i| {
                        let row = col().w_full().px(16.).py(8.).child(chat::adjacent_message(
                            &s.home.chat,
                            id.0,
                            &messages,
                            i,
                        ));
                        motion::writing(row, messages.is_written_at(i), 0.)
                    },
                ),
        )
}

pub(crate) fn view(opened: &Opened<'_>) -> El {
    let agent = opened.agent;
    let id = agent.chat.terminal;
    let body = match opened.messages {
        Ok(messages) if messages.len() > 0 => transcript(id, messages),
        Ok(_) => col()
            .grow(1.)
            .center()
            .child(label("No messages yet", 13., DIM)),
        Err(status) => col()
            .grow(1.)
            .center()
            .px(24.)
            .child(label(status, 13., DIM).wrap()),
    };
    let mut dock = col().w_full().px(12.).pb(12.).gap(8.);
    if let Some(problem) = opened.problem {
        dock = dock.child(label(problem, 13., RED).wrap().selectable(true));
    }
    dock = if let Some((ask, count)) = opened.ask {
        dock.child(chat::ask_card(opened.response, ask, count))
    } else if agent.session.is_some() {
        dock.children(composer::queued(opened.messages))
            .child(composer(opened))
    } else {
        dock.child(label(CLOSED_NOTE, 13., DIM).wrap())
    };
    let mounted = agent.chat.clone();
    let left = agent.chat.clone();
    col()
        .key(format!("subagent-chat-{}", id.0))
        .grow(1.)
        .min_h(0.)
        .on_mount(move |s: &mut State, tx: &mut Tx| {
            s.home.bridge.mount_neighbor(mounted.clone(), None, tx);
        })
        .on_unmount(move |s: &mut State, _: &mut Tx| s.home.bridge.unmount_neighbor(&left))
        .child(subheader(agent, opened.now))
        .child(body)
        .child(dock)
}

#[cfg(test)]
mod tests;

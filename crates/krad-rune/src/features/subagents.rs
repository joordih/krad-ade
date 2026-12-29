use super::{
    attention::ago,
    chat::{self, Messages, WorkerInfo, WorkerKind, WorkerTarget},
};
use crate::runtime::bridge::{Beside, Bridge};
use crate::ui::glyphs::{Glyph, Mark};
use crate::{
    ui::tokens::{button, icon, ink, label, DARK, DIM, FG, GOLD, GREEN, RED, SOFT},
    State,
};
use krad_domain::{Effort, SessionId};
use krad_protocol::{AgentRef, HistoryAsk};
use rune::{col, el, row, El, Tx};
use std::{
    sync::Arc,
    time::{Duration, SystemTime},
};

mod list;
mod report;
mod timeline;
pub(crate) use list::list;
pub(crate) use report::cards;
pub(crate) use timeline::{flush, started_by, Started};

const LOGO: f32 = 28.;
const DOT: f32 = 8.;
const SUBHEADER: f32 = 44.;
const CONTROL: f32 = 28.;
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

pub(crate) struct Opened<'a> {
    pub(crate) agent: &'a Subagent,
    pub(crate) messages: Result<Messages, &'a str>,
    pub(crate) bridge: &'a Bridge,
    pub(crate) chat: &'a chat::Model,
    pub(crate) width: f32,
    pub(crate) reduced: bool,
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

fn conversation(opened: &Opened<'_>) -> El {
    let agent = opened.agent;
    let messages = match &opened.messages {
        Ok(messages) => messages.clone(),
        Err(status) => {
            let status = label(*status, 13., DIM).wrap();
            if agent.session.is_none() {
                return col().grow(1.).center().px(24.).child(status);
            }
            Messages::Saved(Arc::default(), 0)
        }
    };
    if agent.session.is_none() {
        return chat::timeline(
            opened.chat,
            messages,
            false,
            chat::Earlier::None,
            opened.reduced,
        );
    }
    let asks = opened.bridge.asks_beside(&agent.chat);
    opened.bridge.beside_view(
        opened.chat,
        &Beside {
            chat: &agent.chat,
            messages,
            status: opened.messages.as_ref().err().copied(),
            model_label: &agent.model,
            effort: agent.effort,
            working: agent.is_running(),
            width: opened.width,
            reduced: opened.reduced,
        },
        &asks,
    )
}

pub(crate) fn view(opened: &Opened<'_>) -> El {
    let agent = opened.agent;
    let id = agent.chat.terminal;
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
        .child(conversation(opened))
        .children(agent.session.is_none().then(|| {
            row()
                .w_full()
                .px(12.)
                .pb(12.)
                .child(label(CLOSED_NOTE, 13., DIM).wrap())
        }))
}

#[cfg(test)]
mod tests;

use super::{
    attention::ago,
    chat::{self, Messages, WorkerInfo, WorkerKind, WorkerTarget},
};
use crate::ui::glyphs::{Glyph, Mark};
use crate::{
    ui::tokens::{button, icon, ink, label, DARK, DIM, FG, GOLD, GREEN, RAISED, RED, SOFT},
    ui::{motion, theme::wash},
    State,
};
use krad_domain::{Effort, SessionId, TerminalId};
use krad_protocol::{AgentRef, ChatAsk, HistoryAsk};
use rune::{
    col, el, row, spacer, text_input, El, Key, KeyEvent, Mods, ScrollSpec, TextEdit, TextStyle, Tx,
};
use std::time::SystemTime;

mod report;
mod timeline;
pub(crate) use report::cards;
pub(crate) use timeline::{started_by, timeline_row};

const ROW_HEIGHT: f32 = 52.;
const LOGO: f32 = 28.;
const DOT: f32 = 8.;
const FOOTER: f32 = 36.;
const SUBHEADER: f32 = 44.;
const CONTROL: f32 = 28.;
const INPUT: f32 = 52.;
const INPUT_TOP: f32 = 12.;
const SEND: f32 = 32.;
const STOP: f32 = 10.;
const MESSAGE_ESTIMATE: f32 = 72.;
const BACK_ICON: Mark = Mark::new(Glyph::ChevronLeft, "M10 3 5 8l5 5");
const OPEN_ICON: Mark = Mark::new(Glyph::External, "M6 3h7v7M13 3 4 12");
const SEND_ICON: Mark = Mark::new(Glyph::ArrowUp, "M7 11.5v-9M3 6.5l4-4 4 4");
pub(crate) const DRAFT: &str = "subagent-draft";
pub(crate) const BACK: &str = "Back to subagents";
pub(crate) const FULL: &str = "Open in its own session";
pub(crate) const SEND_LABEL: &str = "Send to subagent";
pub(crate) const STOP_LABEL: &str = "Stop subagent";
const BLUE: u32 = 0x75_b9fb;
const EMPTY: &str = "No subagents yet";
const EMPTY_HINT: &str = "Ask for one in the chat and name its harness and model.";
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

    fn took(&self, now: SystemTime) -> Option<String> {
        Some(ago(self.until.unwrap_or(now), self.since?))
    }

    fn setup(&self) -> String {
        let effort = self.effort.map(Effort::label);
        [Some(self.model.as_str()), effort]
            .into_iter()
            .flatten()
            .filter(|part| !part.is_empty())
            .collect::<Vec<_>>()
            .join(" · ")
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
            .join(" · ")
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
        parts.join(" · ")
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

fn entry(agent: &Subagent, now: SystemTime) -> El {
    let chat = agent.chat.clone();
    let when = agent
        .until
        .map(|until| format!("{} ago", ago(now, until)))
        .filter(|_| !agent.is_running());
    let mut times = col().items_end();
    if let Some(took) = agent.took(now) {
        times = times.child(label(took, 12., SOFT));
    }
    if let Some(when) = when {
        times = times.child(label(when, 12., DIM));
    }
    row()
        .key(row_key(&chat))
        .label(format!("{}, {}", agent.name, agent.outcome()))
        .help(agent.help(now))
        .role("button")
        .focusable(true)
        .press_on_return()
        .h(ROW_HEIGHT)
        .px(8.)
        .gap(10.)
        .radius(8.)
        .center_y()
        .hover_fill(wash().alpha(0.06))
        .child(logo(&agent.harness, agent.kind))
        .child(
            col()
                .grow(1.)
                .w(0.)
                .min_w(0.)
                .child(label(&agent.name, 14., FG).truncate_fade())
                .child(label(agent.detail(), 12., DIM).truncate_fade()),
        )
        .child(times)
        .on_press(move |s: &mut State| {
            s.home.open_subagent(&chat);
        })
}

fn summary(agents: &[Subagent]) -> String {
    let count = |kind: WorkerKind| agents.iter().filter(|agent| agent.kind == kind).count();
    let mut parts: Vec<String> = [
        (WorkerKind::Running, "running"),
        (WorkerKind::Waiting, "waiting"),
        (WorkerKind::Done, "done"),
        (WorkerKind::Error, "failed"),
    ]
    .into_iter()
    .filter_map(|(kind, name)| match count(kind) {
        0 => None,
        n => Some(format!("{n} {name}")),
    })
    .collect();
    parts.push(match agents.len() {
        1 => "1 subagent".to_owned(),
        n => format!("{n} subagents"),
    });
    parts.join(" · ")
}

pub(crate) fn list(agents: &[Subagent], now: SystemTime) -> El {
    if agents.is_empty() {
        return col()
            .grow(1.)
            .center()
            .gap(4.)
            .px(24.)
            .child(label(EMPTY, 14., SOFT))
            .child(label(EMPTY_HINT, 13., DIM).wrap());
    }
    let mut rows = col()
        .key("subagent-list")
        .grow(1.)
        .min_h(0.)
        .padding(8.)
        .gap(2.)
        .scroll(ScrollSpec::default());
    for agent in agents.iter().rev() {
        rows = rows.child(entry(agent, now));
    }
    col().grow(1.).min_h(0.).child(rows).child(
        row()
            .key("subagent-summary")
            .h(FOOTER)
            .px(16.)
            .center_y()
            .child(label(summary(agents), 12., DIM).truncate_fade()),
    )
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

fn send_control(agent: &Subagent, can_send: bool) -> El {
    let shape = |name: &'static str| button(name).size(SEND, SEND).radius(8.);
    if agent.is_running() {
        return shape(STOP_LABEL)
            .press_on_return()
            .fill(ink(FG))
            .hover_fill(ink(SOFT))
            .child(el().size(STOP, STOP).radius(2.).fill(ink(DARK)))
            .on_press(|s: &mut State| s.home.stop_subagent());
    }
    if !can_send {
        return shape(SEND_LABEL)
            .focusable(false)
            .fill(wash().alpha(0.08))
            .child(icon(SEND_ICON, 14., DIM));
    }
    shape(SEND_LABEL)
        .press_on_return()
        .fill(ink(FG))
        .hover_fill(ink(SOFT))
        .child(icon(SEND_ICON, 14., DARK))
        .on_press(|s: &mut State| s.home.send_to_subagent())
}

fn composer(opened: &Opened<'_>) -> El {
    let agent = opened.agent;
    let can_send = agent.kind != WorkerKind::Running && !opened.draft.text.trim().is_empty();
    let mut setup = agent.setup();
    if setup.is_empty() {
        setup.clone_from(&agent.harness);
    }
    col()
        .key("subagent-composer")
        .w_full()
        .radius(10.)
        .fill(ink(RAISED))
        .border(1., wash().alpha(0.1))
        .child(crate::ui::field::growing(
            text_input(opened.draft, TextStyle::new(14., 400.).lh(20.))
                .key(DRAFT)
                .label("Message this subagent")
                .placeholder("Message this subagent…", ink(DIM))
                .color(ink(FG))
                .px(14.)
                .on_edit(|s: &mut State| s.home.subagent_draft())
                .on_input_key(|s: &mut State, event: &KeyEvent, _: &mut Tx| {
                    if event.key != Key::Enter || event.mods != Mods::default() {
                        return false;
                    }
                    s.home.send_to_subagent();
                    true
                }),
            INPUT,
            INPUT_TOP,
        ))
        .child(
            row()
                .w_full()
                .padding(8.)
                .gap(6.)
                .center_y()
                .child(crate::ui::provider::mark(&agent.harness))
                .child(label(setup, 13., SOFT).min_w(0.).shrink().truncate_fade())
                .child(spacer())
                .child(send_control(agent, can_send)),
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
        dock.child(composer(opened))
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

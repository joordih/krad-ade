use super::{elapsed, headcount, logo, tally, tint, Subagent, DOT, LOGO};
use crate::ui::glyphs::{Glyph, Mark};
use crate::{
    features::chat::{ring, Messages, Model, WorkerKind},
    ui::tokens::{icon, ink, label, DARK, DIM, FG, GOLD, RED, SOFT},
    ui::{motion, theme::wash},
    State,
};
use krad_domain::{AgentTool, ChatMessage, TerminalId, ToolCall};
use rune::{col, el, row, El};
use std::{f32::consts::FRAC_PI_2, time::SystemTime};

const HEIGHT: f32 = 40.;
const NAME_MAX: f32 = 320.;
const STATE_ICON: f32 = 12.;
const CHEVRON: f32 = 12.;
const GROUP_HEIGHT: f32 = 44.;
const MAX_LOGOS: usize = 3;
const LOGO_STEP: f32 = 18.;
const STARTED_LEAD: &str = "Started worker ";
const STARTED_IN: &str = " in ";
const STARTED_HERE: &str = "a session of its own";
const ELSEWHERE_LEAD: &str = "the ";
const ELSEWHERE_END: &str = " environment; add ";
const OPEN: Mark = Mark::new(Glyph::ChevronRight, "m4.5 3 3 3-3 3");
const CHECK: Mark = Mark::new(Glyph::Check, "m2 6.5 2.8 2.8L10 3.2");

fn is_spawn(call: &ToolCall) -> bool {
    AgentTool::called(&call.name) == Some(AgentTool::Spawn)
}

enum Outcome<'a> {
    Started {
        terminal: TerminalId,
        elsewhere: Option<&'a str>,
    },
    Failed,
    Unknown,
}

fn started(text: &str) -> Option<Outcome<'_>> {
    let (_, told) = text.split_once(STARTED_LEAD)?;
    let (terminal, spot) = told.split_once(STARTED_IN)?;
    let elsewhere = if spot.starts_with(STARTED_HERE) {
        None
    } else {
        let (name, _) = spot
            .strip_prefix(ELSEWHERE_LEAD)?
            .split_once(ELSEWHERE_END)?;
        Some(name.trim())
    };
    Some(Outcome::Started {
        terminal: TerminalId(terminal.parse().ok()?),
        elsewhere,
    })
}

fn outcome<'a>(message: &'a ChatMessage, call: &ToolCall) -> Outcome<'a> {
    let output = call.id.as_ref().and_then(|id| message.tool_outputs.get(id));
    match output {
        None => Outcome::Unknown,
        Some(output) if output.failure.is_some() => Outcome::Failed,
        Some(output) if output.text.trim().is_empty() => Outcome::Unknown,
        Some(output) => started(&output.text).unwrap_or(Outcome::Failed),
    }
}

fn worker_at<'a>(
    agents: &'a [Subagent],
    terminal: TerminalId,
    elsewhere: Option<&str>,
) -> Option<&'a Subagent> {
    agents.iter().find(|agent| {
        agent.chat.terminal == terminal
            && match elsewhere {
                None => agent.place.is_none(),
                Some(name) => agent.chat.environment.as_str() == name,
            }
    })
}

fn sole_namesake<'a>(
    agents: &'a [Subagent],
    source: &Messages,
    name: &str,
) -> Option<&'a Subagent> {
    let mut claimed = Vec::new();
    let mut unknown = 0;
    for message in (0..source.len()).map(|index| source.at(index)) {
        for call in message.tools().filter(|call| is_spawn(call)) {
            match outcome(message, call) {
                Outcome::Started {
                    terminal,
                    elsewhere,
                } => {
                    let worker = worker_at(agents, terminal, elsewhere);
                    claimed.extend(worker.map(|agent| &agent.chat));
                }
                Outcome::Unknown if call.summary == name => unknown += 1,
                Outcome::Unknown | Outcome::Failed => {}
            }
        }
    }
    if unknown != 1 {
        return None;
    }
    let mut free = agents
        .iter()
        .filter(|agent| agent.name == name && !claimed.contains(&&agent.chat));
    let only = free.next()?;
    free.next().is_none().then_some(only)
}

pub(crate) fn started_by<'a>(
    agents: &'a [Subagent],
    source: &Messages,
    message: usize,
    call: &ToolCall,
) -> Option<&'a Subagent> {
    if agents.is_empty() || !is_spawn(call) {
        return None;
    }
    match outcome(source.at(message), call) {
        Outcome::Started {
            terminal,
            elsewhere,
        } => worker_at(agents, terminal, elsewhere),
        Outcome::Failed => None,
        Outcome::Unknown => sole_namesake(agents, source, &call.summary),
    }
}

fn state_icon(kind: WorkerKind) -> El {
    match kind {
        WorkerKind::Running => ring(STATE_ICON, true),
        WorkerKind::Done => icon(CHECK, STATE_ICON, tint(kind)),
        WorkerKind::Waiting | WorkerKind::Error => crate::ui::dot(tint(kind)),
    }
}

fn timeline_row(agent: &Subagent, (index, part): (usize, usize), now: SystemTime) -> El {
    let chat = agent.chat.clone();
    let color = match agent.kind {
        WorkerKind::Waiting => GOLD,
        WorkerKind::Error => RED,
        WorkerKind::Running | WorkerKind::Done => DIM,
    };
    let took = agent.took(now).unwrap_or_default();
    row()
        .key(format!("chat-subagent-{index}-{part}"))
        .label(format!("Open {}, {}", agent.name, agent.outcome()))
        .help(agent.help(now))
        .role("button")
        .focusable(true)
        .press_on_return()
        .w_full()
        .h(HEIGHT)
        .pr(6.)
        .gap(10.)
        .radius(8.)
        .center_y()
        .hover_fill(wash().alpha(0.05))
        .child(logo(&agent.harness, agent.kind))
        .child(
            label(&agent.name, 14., FG)
                .max_w(NAME_MAX)
                .min_w(0.)
                .shrink()
                .truncate_fade(),
        )
        .child(
            label(agent.detail(), 13., color)
                .grow(1.)
                .w(0.)
                .min_w(0.)
                .truncate_fade(),
        )
        .child(label(took, 12., SOFT))
        .child(
            el().size(STATE_ICON, STATE_ICON)
                .center()
                .child(state_icon(agent.kind)),
        )
        .on_press(move |s: &mut State| {
            s.home.open_subagent(&chat);
        })
}

pub(crate) struct Started<'a> {
    pub(crate) agent: &'a Subagent,
    pub(crate) part: usize,
}

pub(super) fn span(agents: &[&Subagent], now: SystemTime) -> Option<String> {
    let since = agents.iter().filter_map(|agent| agent.since).min()?;
    let until = if agents.iter().any(|agent| agent.is_active()) {
        now
    } else {
        agents.iter().filter_map(|agent| agent.until).max()?
    };
    Some(elapsed(since, until))
}

fn pressing(agents: &[&Subagent]) -> u32 {
    [WorkerKind::Waiting, WorkerKind::Error, WorkerKind::Running]
        .into_iter()
        .find(|kind| agents.iter().any(|agent| agent.kind == *kind))
        .map_or(DIM, tint)
}

fn logos(agents: &[&Subagent]) -> El {
    let mut harnesses: Vec<&str> = Vec::new();
    for agent in agents {
        if !harnesses.contains(&agent.harness.as_str()) {
            harnesses.push(&agent.harness);
        }
    }
    harnesses.truncate(MAX_LOGOS);
    let mut left = 0.;
    let mut stack = el();
    for harness in &harnesses {
        stack = stack.child(
            el().absolute(left, 0.)
                .size(LOGO, LOGO)
                .radius(LOGO / 2.)
                .fill(ink(DARK))
                .border(1., wash().alpha(0.1))
                .center()
                .child(crate::ui::provider::mark(harness)),
        );
        left += LOGO_STEP;
    }
    stack.size(left - LOGO_STEP + LOGO, LOGO)
}

fn group(model: &Model, index: usize, started: &[Started<'_>], now: SystemTime) -> El {
    let first = started.first().map_or(0, |started| started.part);
    let key = (index, first);
    let is_open = model.is_output_expanded(key);
    let seat = model.seat;
    let agents: Vec<_> = started.iter().map(|started| started.agent).collect();
    let title = headcount(agents.len());
    let counts = tally(&agents);
    let head = row()
        .key(format!("chat-subagents-{index}-{first}"))
        .label(format!("{title}, {counts}"))
        .role("button")
        .expanded(is_open)
        .focusable(true)
        .press_on_return()
        .w_full()
        .h(GROUP_HEIGHT)
        .pr(6.)
        .gap(10.)
        .radius(8.)
        .center_y()
        .hover_fill(wash().alpha(0.05))
        .child(logos(&agents))
        .child(
            col()
                .grow(1.)
                .w(0.)
                .min_w(0.)
                .child(label(title, 14., FG).truncate_fade())
                .child(label(counts, 12., pressing(&agents)).truncate_fade()),
        )
        .child(label(span(&agents, now).unwrap_or_default(), 12., SOFT))
        .child(
            icon(OPEN, CHEVRON, SOFT)
                .rotate(if is_open { FRAC_PI_2 } else { 0. })
                .rotate_motion(motion::FOLD),
        )
        .on_press(move |s: &mut State| seat.chat_mut(s).toggle_output(key));
    let body = col().w_full().child(head);
    if !is_open {
        return body;
    }
    body.child(
        col().w_full().pl(LOGO + DOT).children(
            started
                .iter()
                .map(|started| timeline_row(started.agent, (index, started.part), now)),
        ),
    )
}

pub(crate) fn flush(body: El, model: &Model, index: usize, started: &mut Vec<Started<'_>>) -> El {
    let now = SystemTime::now();
    let shown = match started.as_slice() {
        [] => return body,
        [only] => timeline_row(only.agent, (index, only.part), now),
        several => group(model, index, several, now),
    };
    started.clear();
    body.child(shown)
}

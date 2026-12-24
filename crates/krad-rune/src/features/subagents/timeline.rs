use super::{logo, tint, Subagent};
use crate::ui::glyphs::{Glyph, Mark};
use crate::{
    features::chat::{ring, Messages, WorkerKind},
    ui::theme::wash,
    ui::tokens::{icon, label, DIM, FG, GOLD, RED, SOFT},
    State,
};
use krad_domain::{AgentTool, AnswerPart, ToolCall};
use rune::{el, row, El};
use std::time::SystemTime;

const HEIGHT: f32 = 40.;
const NAME_MAX: f32 = 320.;
const STATE_ICON: f32 = 12.;
const CHECK: Mark = Mark::new(Glyph::Check, "m2 6.5 2.8 2.8L10 3.2");

fn is_spawn(call: &ToolCall) -> bool {
    AgentTool::called(&call.name) == Some(AgentTool::Spawn)
}

fn later_namesakes(source: &Messages, (local, part): (usize, usize), name: &str) -> usize {
    (local..source.len())
        .map(|index| {
            let skipped = if index == local { part + 1 } else { 0 };
            source
                .at(index)
                .parts
                .iter()
                .skip(skipped)
                .filter(|part| match part {
                    AnswerPart::Tool(call) => is_spawn(call) && call.summary == name,
                    _ => false,
                })
                .count()
        })
        .sum()
}

pub(crate) fn started_by<'a>(
    agents: &'a [Subagent],
    source: &Messages,
    place: (usize, usize),
    call: &ToolCall,
) -> Option<&'a Subagent> {
    if !is_spawn(call) || !agents.iter().any(|agent| agent.name == call.summary) {
        return None;
    }
    agents
        .iter()
        .rev()
        .filter(|agent| agent.name == call.summary)
        .nth(later_namesakes(source, place, &call.summary))
}

fn state_icon(kind: WorkerKind) -> El {
    match kind {
        WorkerKind::Running => ring(STATE_ICON, true),
        WorkerKind::Done => icon(CHECK, STATE_ICON, tint(kind)),
        WorkerKind::Waiting | WorkerKind::Error => crate::ui::dot(tint(kind)),
    }
}

pub(crate) fn timeline_row(agent: &Subagent, (index, part): (usize, usize), now: SystemTime) -> El {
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

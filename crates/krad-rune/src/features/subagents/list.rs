use super::{headcount, logo, row_key, tally, tint, Subagent, A_SECOND, SEPARATOR};
use crate::{
    features::{attention::ago, chat::WorkerKind},
    ui::theme::wash,
    ui::tokens::{label, DIM, FG, SOFT},
    State,
};
use rune::{col, row, El, ScrollSpec};
use std::{cmp::Reverse, time::SystemTime};

const ROW_HEIGHT: f32 = 52.;
const FOOTER: f32 = 36.;
const EMPTY: &str = "No subagents yet";
const EMPTY_HINT: &str = "Ask for one in the chat and name its harness and model.";
const JUST_NOW: &str = "just now";

fn state(kind: WorkerKind) -> Option<&'static str> {
    match kind {
        WorkerKind::Running => Some("Running"),
        WorkerKind::Waiting => Some("Waiting"),
        WorkerKind::Error => Some("Failed"),
        WorkerKind::Done => None,
    }
}

fn finished(agent: &Subagent, now: SystemTime) -> Option<String> {
    let until = agent.until.filter(|_| !agent.is_active())?;
    if now.duration_since(until).unwrap_or_default() < A_SECOND {
        return Some(JUST_NOW.to_owned());
    }
    Some(format!("{} ago", ago(now, until)))
}

pub(super) fn latest(agent: &Subagent) -> String {
    let last = match agent.kind {
        WorkerKind::Waiting | WorkerKind::Error => agent.status.as_str(),
        WorkerKind::Done if agent.line.is_empty() => agent.outcome(),
        WorkerKind::Running | WorkerKind::Done => agent.line.as_str(),
    };
    [
        agent.place.as_deref().unwrap_or_default(),
        &agent.model,
        last,
    ]
    .into_iter()
    .filter(|part| !part.is_empty())
    .collect::<Vec<_>>()
    .join(SEPARATOR)
}

pub(super) fn ordered(agents: &[Subagent]) -> Vec<&Subagent> {
    let mut ordered: Vec<_> = agents.iter().rev().collect();
    ordered.sort_by_key(|agent| {
        let at = if agent.is_active() {
            agent.since
        } else {
            agent.until
        };
        (!agent.is_active(), Reverse(at))
    });
    ordered
}

fn entry(agent: &Subagent, now: SystemTime) -> El {
    let chat = agent.chat.clone();
    let mut clock = row().gap(4.).center_y();
    let state = state(agent.kind);
    if let Some(state) = state {
        clock = clock.child(label(state, 12., tint(agent.kind)));
    }
    if let Some(took) = agent.took(now) {
        let took = match state {
            Some(_) => format!("· {took}"),
            None => took,
        };
        clock = clock.child(label(took, 12., SOFT));
    }
    let mut times = col().items_end().child(clock);
    if let Some(finished) = finished(agent, now) {
        times = times.child(label(finished, 12., DIM));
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
                .child(label(latest(agent), 12., DIM).truncate_fade()),
        )
        .child(times)
        .on_press(move |s: &mut State| {
            s.home.open_subagent(&chat);
        })
}

pub(super) fn summary(agents: &[&Subagent]) -> String {
    [tally(agents), headcount(agents.len())].join(SEPARATOR)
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
    let agents = ordered(agents);
    let rows = col()
        .key("subagent-list")
        .grow(1.)
        .min_h(0.)
        .padding(8.)
        .gap(2.)
        .scroll(ScrollSpec::default())
        .children(agents.iter().map(|agent| entry(agent, now)));
    col().grow(1.).min_h(0.).child(rows).child(
        row()
            .key("subagent-summary")
            .h(FOOTER)
            .px(16.)
            .center_y()
            .child(label(summary(&agents), 12., DIM).truncate_fade()),
    )
}

use super::{
    chevron_turn, factor, icon, label, mono, Messages, Model, State, CHEVRON_RIGHT, DIM, ERROR,
    GREEN, SOFT,
};
use crate::features::artifacts;
use krad_domain::{
    AgentTool, AnswerPart, ArtifactTool, ChatMessage, ShownOutput, ToolCall, ToolKind,
};
use rune::{col, el, row, El};
use std::collections::BTreeMap;

const fn artifact_tool_label(tool: ArtifactTool) -> &'static str {
    match tool {
        ArtifactTool::Create => "Create artifact",
        ArtifactTool::Update => "Update artifact",
        ArtifactTool::Read => "Read artifact",
    }
}

fn krad_tool_label(name: &str) -> Option<&'static str> {
    AgentTool::called(name)
        .map(agent_tool_label)
        .or_else(|| ArtifactTool::called(name).map(artifact_tool_label))
}

const fn agent_tool_label(tool: AgentTool) -> &'static str {
    match tool {
        AgentTool::Spawn => "Start subagent",
        AgentTool::Wait => "Check subagent",
        AgentTool::Read => "Read subagent",
        AgentTool::Send => "Message subagent",
        AgentTool::Close => "Close subagent",
        AgentTool::List => "List subagents",
    }
}

pub(super) fn tool_verb(call: &ToolCall) -> &str {
    if let Some(label) = krad_tool_label(&call.name) {
        return label;
    }
    match call.kind {
        ToolKind::Read => "Read",
        ToolKind::Edit => "Edit",
        ToolKind::Search => "Search",
        ToolKind::Shell => "Run",
        ToolKind::Fetch => "Fetch",
        ToolKind::Subagent => "Agent",
        ToolKind::Checklist => "Tasks",
        ToolKind::Question => "Ask",
        ToolKind::Plan => "Plan",
        ToolKind::Other => call.name.as_str(),
    }
}

fn plural_files(count: usize) -> String {
    if count == 1 {
        "1 file".to_owned()
    } else {
        format!("{count} files")
    }
}

pub(super) fn tool_line(call: &ToolCall) -> String {
    let mut lines = call
        .summary
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty());
    let verb = tool_verb(call);
    let Some(first) = lines.next() else {
        return verb.to_owned();
    };
    let more = if lines.next().is_some() { " …" } else { "" };
    format!("{verb} {first}{more}")
}

pub(in crate::features::chat) fn tool_group_summary(calls: &[(usize, &ToolCall)]) -> String {
    if let [(_, single)] = calls {
        return krad_tool_label(&single.name).map_or_else(|| single.name.clone(), str::to_owned);
    }
    let mut explored = 0usize;
    let mut edited = 0usize;
    let mut other = 0usize;
    for (_, call) in calls {
        match call.kind {
            ToolKind::Read | ToolKind::Search => explored += 1,
            ToolKind::Edit => edited += 1,
            _ => other += 1,
        }
    }
    if explored == 0 && edited == 0 {
        return format!("Ran {} tools", calls.len());
    }
    let mut parts = Vec::new();
    if explored > 0 {
        parts.push(format!("Explored {}", plural_files(explored)));
    }
    if edited > 0 {
        if parts.is_empty() {
            parts.push(format!("Edited {}", plural_files(edited)));
        } else {
            parts.push(format!("edited {edited}"));
        }
    }
    if other > 0 {
        let noun = if other == 1 { "tool" } else { "tools" };
        parts.push(format!("ran {other} {noun}"));
    }
    parts.join(", ")
}

fn tool_step_details(call: &ToolCall, output: Option<&ShownOutput>) -> Option<El> {
    let has_output = output.is_some_and(|o| !o.text.is_empty() || o.failure.is_some());
    let has_multi_edits = call.edits.len() > 1;
    if !has_output && !has_multi_edits {
        return None;
    }
    let mut details = col().min_w(0.).gap(4.).pl(12.).py(2.);
    if has_multi_edits {
        for file in &call.edits {
            details = details.child(mono(&file.path, 12.5, SOFT).wrap());
        }
    }
    if let Some(output) = output {
        if !output.text.is_empty() {
            details = details.child(mono(&output.text, 12.5, SOFT).wrap().selectable(true));
        }
        if let Some(error) = &output.failure {
            details = details.child(label(error, 13., ERROR).wrap());
        }
    }
    Some(details)
}

fn tool_step(
    m: &Model,
    message: &ChatMessage,
    key: (usize, usize),
    call: &ToolCall,
    single: bool,
    group_open: bool,
) -> El {
    let output = call.id.as_ref().and_then(|id| message.tool_outputs.get(id));
    let target = if call.summary.is_empty() {
        call.edits.first().map_or("", |edit| edit.path.as_str())
    } else {
        call.summary.as_str()
    };
    let seat = m.seat;
    let mut header = row()
        .gap(8.)
        .center_y()
        .child(label(tool_verb(call), 13., DIM));
    if !target.is_empty() {
        header = header.child(mono(target, 12.5, SOFT).min_w(0.).shrink().truncate_fade());
    }
    if output.and_then(|o| o.failure.as_ref()).is_some() {
        header = header.child(label("Error", 12.5, ERROR));
    } else if !call.edits.is_empty() {
        let (added, removed) = call.edits.iter().fold((0usize, 0usize), |(a, r), edit| {
            let (ea, er) = edit.counts();
            (a + ea, r + er)
        });
        if added > 0 {
            header = header.child(mono(format!("+{added}"), 12.5, GREEN));
        }
        if removed > 0 {
            header = header.child(mono(format!("−{removed}"), 12.5, ERROR));
        }
    }
    let has_details =
        output.is_some_and(|o| !o.text.is_empty() || o.failure.is_some()) || call.edits.len() > 1;
    if has_details && !single {
        header = header
            .key(format!("chat-tool-step-{}-{}", key.0, key.1))
            .focusable(group_open)
            .role("button")
            .label(call.name.clone())
            .expanded(m.expanded_outputs.contains(&key))
            .radius(4.)
            .hover_fill(crate::ui::theme::wash().alpha(0.05))
            .on_press(move |s: &mut State| seat.chat_mut(s).toggle_output(key));
    }
    let show_details = single || m.expanded_outputs.contains(&key);
    let mut step = col().min_w(0.).gap(4.).child(header);
    if show_details {
        if let Some(details) = tool_step_details(call, output) {
            step = step.child(details);
        }
    }
    step
}

fn tool_group(m: &Model, source: &Messages, local: usize, calls: &[(usize, &ToolCall)]) -> El {
    let index = source.from() + local;
    let first_part = calls.first().map_or(0, |(part_index, _)| *part_index);
    let group_key = (index, first_part);
    let open = m.expanded.contains(&group_key);
    let summary = tool_group_summary(calls);
    let single = calls.len() == 1;
    let seat = m.seat;
    let title = row()
        .key(format!("chat-tool-{index}-{first_part}"))
        .min_h(24.)
        .center_y()
        .gap(6.)
        .focusable(true)
        .role("button")
        .expanded(open)
        .label(summary.clone())
        .child(label(summary, 14., SOFT))
        .child(
            icon(CHEVRON_RIGHT, 12., SOFT)
                .rotate(chevron_turn(open))
                .rotate_motion(crate::ui::motion::FOLD),
        )
        .on_press(move |s: &mut State| seat.chat_mut(s).toggle(group_key));
    let mut steps = row()
        .key(format!("chat-tool-steps-{index}-{first_part}"))
        .animated_height_auto(open, crate::ui::motion::FOLD)
        .clip_rounded(0.)
        .pl(2.)
        .gap(11.);
    let body = col().gap(6.).child(title);
    if !open {
        if !m.closing.contains(&group_key) {
            return body.child(steps);
        }
        steps = steps.on_drawn_layout_tx(move |s: &mut State, bounds, tx| {
            if bounds[3] <= 0. {
                seat.chat_mut(s).closing.remove(&group_key);
            } else {
                tx.live_only();
            }
        });
    }
    let message = source.at(local);
    let mut list = col().min_w(0.).grow(1.).pt(4.).pb(2.).gap(4.);
    if calls.len() > INLINE_STEPS {
        list = windowed_steps(seat, list, source.clone(), local, calls, open);
    } else {
        for &(part_index, call) in calls {
            list = list.child(tool_step(
                m,
                message,
                (index, part_index),
                call,
                single,
                open,
            ));
        }
    }
    body.child(
        steps
            .child(el().w(1.).my(6.).fill(crate::ui::theme::wash().alpha(0.08)))
            .child(list),
    )
}

fn artifact_cards(source: &Messages, local: usize, calls: &[(usize, &ToolCall)]) -> Vec<El> {
    let message = source.at(local);
    let index = source.from() + local;
    let mut latest = BTreeMap::new();
    for (_, call) in calls {
        let Some(id) = &call.id else { continue };
        let output = message.tool_outputs.get(id);
        if let Some(info) = artifacts::saved(call, output) {
            latest.insert(info.id, (id, info));
        }
    }
    latest
        .values()
        .map(|(id, info)| artifacts::card(index, id, info))
        .collect()
}

pub(super) fn flush_tools(
    body: El,
    m: &Model,
    source: &Messages,
    local: usize,
    pending_tools: &mut Vec<(usize, &ToolCall)>,
) -> El {
    if pending_tools.is_empty() {
        return body;
    }
    let group = tool_group(m, source, local, pending_tools);
    let cards = match m.seat {
        super::Seat::Main => artifact_cards(source, local, pending_tools),
        super::Seat::Subagent => Vec::new(),
    };
    pending_tools.clear();
    body.child(group).children(cards)
}

// Keep small groups in the message row so they can use the normal scroll fast path.
const INLINE_STEPS: usize = 16;
const STEP_HEIGHT: f32 = 20.;

fn windowed_steps(
    seat: crate::features::chat::Seat,
    list: El,
    source: Messages,
    local: usize,
    calls: &[(usize, &ToolCall)],
    open: bool,
) -> El {
    let index = source.from() + local;
    // Thinking parts can interrupt a run of tools without ending the group.
    let parts: Vec<_> = calls.iter().map(|(part, _)| *part).collect();
    let first = parts[0];
    let list = list
        .growth(rune::GrowthSpec::default())
        .virtual_rows_version((index, parts[0], parts.len(), factor().to_bits()));
    list.key(format!("chat-tool-list-{index}-{}", parts[0]))
        .virtual_rows(
            parts.len(),
            STEP_HEIGHT * factor(),
            move |_: &State, row| format!("tool-row-{index}-{first}-{row}").into(),
            move |s: &State, row| {
                let part = parts[row];
                let message = source.at(local);
                let AnswerPart::Tool(call) = &message.parts[part] else {
                    return el();
                };
                tool_step(seat.chat(s), message, (index, part), call, false, open)
            },
        )
}

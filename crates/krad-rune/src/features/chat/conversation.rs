use super::{pictures, ring, Earlier, Model, COPY_FEEDBACK, ERROR, GREEN};
use crate::ui::glyphs::{Glyph, Mark};
use crate::{
    features::subagents::{self, Subagent},
    ui::thumbnail,
    ui::tokens::{icon, ink, DIM, FG, SOFT},
    State,
};
use krad_domain::{AnswerPart, AskVerdict, ChatMessage, Mention, Speaker, ToolCall};
use markdown::arrival;
pub(crate) use markdown::{assistant_text, Place};
use rune::{col, row, spacer, El, ScrollSpec, Tx};
use std::{
    f32::consts::FRAC_PI_2,
    time::{Instant, SystemTime},
};

mod actions;
mod markdown;
mod references;
mod tools;
use super::{Messages, ReplyId};
use crate::ui::text_scale::chat as factor;
#[cfg(test)]
pub(super) use tools::tool_group_summary;
use tools::{flush_tools, tool_verb};

const IMAGE_GAP: f32 = 8.;
const IMAGES_PER_ROW: usize = 4;
pub(super) const BUBBLE: u32 = 0x2e_2e2e;

fn label(value: impl Into<String>, size: f32, color: u32) -> El {
    let scale = factor();
    rune::text(value.into())
        .font(rune::TextStyle::new(size * scale, 400.).lh(20. * scale))
        .color(ink(color))
}

fn mono(value: impl Into<String>, size: f32, color: u32) -> El {
    let scale = factor();
    rune::text(value.into())
        .font(
            rune::TextStyle::new(size * scale, 400.)
                .mono()
                .lh(20. * scale),
        )
        .color(ink(color))
}

const HISTORY: &str = "chat-history";
const BODY_WIDTH: f32 = 620.;
const BODY_GUTTER: f32 = 24.;
pub(super) const PROMPT_WIDTH: f32 = 460.;
const WORKING_RING: f32 = 12.;
const WORKING: &str = "Working…";
const SHOW_EARLIER: &str = "Show earlier messages";
const LOADING_EARLIER: &str = "Loading earlier messages…";
const COPY: Mark = Mark::new(Glyph::Copy, "M7 5.5h5q1.5 0 1.5 1.5v5q0 1.5-1.5 1.5H7q-1.5 0-1.5-1.5V7q0-1.5 1.5-1.5ZM10.5 3.5v-.5a.5.5 0 0 0-.5-.5H3a.5.5 0 0 0-.5.5v7a.5.5 0 0 0 .5.5h.5");
const CHECK: Mark = Mark::new(Glyph::Check, "m3.5 8.5 3 3 6-7");
const CHEVRON_RIGHT: Mark = Mark::new(Glyph::ChevronRight, "m4.5 3 3 3-3 3");
const CHECK_SCALE: f32 = 0.7;
const CHECK_GROW: rune::Curve = crate::ui::motion::critical(0.15);
const CHECK_EXIT: rune::Curve = rune::Curve::tween(0., rune::Easing::LINEAR);
const COPY_REPLY: &str = "Copy reply";
const COPY_VIEW: f32 = 16.;

fn chevron_turn(open: bool) -> f32 {
    if open {
        FRAC_PI_2
    } else {
        0.
    }
}

fn prompt_body() -> El {
    col()
        .max_w(PROMPT_WIDTH)
        .shrink()
        .min_w(0.)
        .fill(ink(BUBBLE))
        .radius(10.)
        .gap(6.)
        .px(14.)
        .py(10.)
}

fn prompt_text(current: &str) -> El {
    let mut shown = String::with_capacity(current.len());
    let mut named = Vec::new();
    let mut at = 0;
    for token in pictures::tokens(current) {
        shown.push_str(&current[at..token.range.start]);
        let start = shown.len();
        shown.push_str(token.name);
        named.push((start..shown.len(), String::new()));
        at = token.range.end;
    }
    shown.push_str(&current[at..]);
    let text = named
        .iter()
        .fold(label(shown.as_str(), 14., FG), |text, (range, _)| {
            text.inline_icon(range.start, pictures::glyph())
        });
    references::decorate(text, &shown, &named)
        .min_w(0.)
        .wrap_anywhere()
        .selectable(true)
}

fn prompt_images(message: &ChatMessage, index: usize) -> Option<El> {
    let images: Vec<_> = message
        .mentions
        .iter()
        .filter_map(|mention| match mention {
            Mention::Image(image) => Some(image),
            Mention::Path(_) => None,
        })
        .collect();
    if images.is_empty() {
        return None;
    }
    let names: Vec<&str> = pictures::tokens(&message.text)
        .map(|token| token.name)
        .collect();
    let mut rows = col().key(format!("prompt-images-{index}")).gap(IMAGE_GAP);
    for (line, chunk) in images.chunks(IMAGES_PER_ROW).enumerate() {
        let mut tiles = row().gap(IMAGE_GAP);
        for (at, image) in chunk.iter().enumerate() {
            let at = line * IMAGES_PER_ROW + at;
            let name = names
                .get(at)
                .map_or_else(|| format!("Image {}", at + 1), |name| (*name).to_owned());
            tiles = tiles.child(thumbnail::tile(
                format!("prompt-image-{index}-{at}"),
                &name,
                super::format_label(image.format),
                thumbnail::of_file(&image.path).as_ref(),
            ));
        }
        rows = rows.child(tiles);
    }
    Some(rows)
}

fn question(message: &ChatMessage, index: usize) -> El {
    let mut body = prompt_body().children(prompt_images(message, index));
    let history = crate::features::chat::start::split_history(&message.text);
    let current = history.map_or(message.text.as_str(), |(_, question)| question);
    if !current.is_empty() {
        body = body.child(prompt_text(current).key("current-question"));
    }
    row().child(spacer()).child(body)
}

pub(crate) fn adjacent_message(model: &Model, scope: u64, messages: &Messages, local: usize) -> El {
    let message = messages.at(local);
    let index = messages.from() + local;
    if message.speaker == Speaker::User {
        return question(message, index);
    }
    let live = messages.is_written_at(local);
    let words = |text: &str, part| {
        let place = Place {
            scope,
            message: index,
            part,
        };
        let arrival = arrival(live, part + 1 >= message.parts.len());
        assistant_text(model, text, place, arrival)
    };
    let mut body = col().gap(8.);
    let mut has_text = false;
    for (position, part) in message.parts.iter().enumerate() {
        match part {
            AnswerPart::Text(text) => {
                has_text = true;
                body = body.child(words(text, position));
            }
            AnswerPart::Tool(call) => {
                let title = if call.summary.is_empty() {
                    tool_verb(call).to_owned()
                } else {
                    format!("{} {}", tool_verb(call), call.summary)
                };
                body = body.child(label(title, 13., SOFT).truncate());
            }
            AnswerPart::Ask(ask) => body = body.child(label(ask.subject.clone(), 13., SOFT).wrap()),
            AnswerPart::Thinking(_) => {}
        }
    }
    if !has_text && !message.text.is_empty() {
        body = body.child(words(&message.text, 0));
    }
    if let Some(error) = &message.error {
        body = body.child(label(error, 13., ERROR).wrap());
    } else if message.running && !ends_in_text(message) {
        body = body.child(label(WORKING, 13., DIM));
    }
    body
}

fn bubble(
    model: &Model,
    message: &ChatMessage,
    index: usize,
    at_start: bool,
    editable: bool,
) -> El {
    if let Some(reports) = crate::features::subagents::cards(model, &message.text, index) {
        return reports;
    }
    let editing = model.editing.as_ref().filter(|edit| edit.is_at(message));
    let question = match editing {
        Some(editing) => super::editing::view(editing),
        None if editable && message.rewind.is_some() => col()
            .w_full()
            .items_end()
            .gap(4.)
            .child(question(message, index).w_full())
            .child(actions::edit(index)),
        None => question(message, index),
    };
    let history = crate::features::chat::start::split_history(&message.text);
    if let Some((quoted, _)) = history {
        return col()
            .w_full()
            .gap(16.)
            .child(handoff::divider(model, index, quoted, at_start))
            .child(question);
    }
    question
}

mod handoff;

fn ends_in_text(message: &ChatMessage) -> bool {
    match message.parts.last() {
        Some(part) => matches!(part, AnswerPart::Text(_)),
        None => !message.text.is_empty(),
    }
}

fn is_live(model: &Model, message: &ChatMessage) -> bool {
    message.running || model.stream.is_active()
}

fn is_writing(model: &Model, message: &ChatMessage) -> bool {
    message.running || model.stream.is_writing()
}

fn answer(
    (m, agents): (&Model, &[Subagent]),
    source: &Messages,
    local: usize,
    animate: bool,
    forkable: bool,
) -> El {
    let message = source.at(local);
    let index = source.from() + local;
    let is_tail = local + 1 == source.len() && matches!(source, Messages::Live(_));
    let live = is_tail && is_live(m, message);
    let words = |text: &str, part: usize| {
        let shown = if animate {
            m.stream.prefix(part, text)
        } else {
            text
        };
        let arrival = arrival(live, part + 1 >= message.parts.len());
        assistant_text(m, shown, Place::main((index, part)), arrival)
    };
    let mut body = col().gap(10.);
    let mut has_text = false;
    let mut pending_tools: Vec<(usize, &ToolCall)> = Vec::new();
    let uses_tools = message
        .parts
        .iter()
        .any(|part| matches!(part, AnswerPart::Tool(_)));
    for (part_index, part) in message.parts.iter().enumerate() {
        match part {
            AnswerPart::Thinking(_) => {}
            AnswerPart::Tool(call) => {
                let place = (local, part_index);
                let Some(agent) = subagents::started_by(agents, source, place, call) else {
                    pending_tools.push((part_index, call));
                    continue;
                };
                body = flush_tools(body, m, source, local, &mut pending_tools);
                let key = (index, part_index);
                body = body.child(subagents::timeline_row(agent, key, SystemTime::now()));
            }
            AnswerPart::Text(text) => {
                body = flush_tools(body, m, source, local, &mut pending_tools);
                has_text = true;
                body = body.child(words(text, part_index));
            }
            AnswerPart::Ask(outcome) if outcome.verdict == AskVerdict::Allowed && uses_tools => {}
            AnswerPart::Ask(outcome) => {
                body = flush_tools(body, m, source, local, &mut pending_tools);
                let status = match outcome.verdict {
                    AskVerdict::Allowed => "Allowed",
                    AskVerdict::AllowedAlways => "Always allowed",
                    AskVerdict::Denied => "Denied",
                    AskVerdict::Answered => "Answered",
                    AskVerdict::PlanApproved(_) => "Plan approved",
                    AskVerdict::PlanRejected => "Plan rejected",
                    AskVerdict::Cancelled => "Cancelled",
                };
                body = body.child(ask_outcome(&outcome.subject, status, (index, part_index)));
            }
        }
    }
    body = flush_tools(body, m, source, local, &mut pending_tools);
    if !message.text.is_empty() {
        if !has_text {
            body = body.child(words(&message.text, message.parts.len()));
        }
        if !live {
            let reply = source.clone();
            let mut bar = row()
                .gap(2.)
                .child(copy_button(m, ReplyId::Live(index), move |tx| {
                    tx.copy(&reply.at(local).text);
                }));
            if forkable {
                bar = bar.child(actions::fork(index));
            }
            body = body.child(bar);
        }
    }
    body
}

fn ask_outcome(subject: &str, status: &str, (message, part): (usize, usize)) -> El {
    row()
        .key(format!("ask-outcome-{message}-{part}"))
        .w_full()
        .min_w(0.)
        .gap(8.)
        .center_y()
        .help(subject.to_owned())
        .child(label(status, 13., SOFT))
        .child(
            label(subject.lines().next().unwrap_or_default(), 13., DIM)
                .min_w(0.)
                .shrink()
                .truncate(),
        )
}

#[derive(Clone, Copy)]
struct CopyLook {
    label: &'static str,
    size: f32,
    icon: f32,
}

impl CopyLook {
    const REPLY: Self = Self {
        label: COPY_REPLY,
        size: 28.,
        icon: 16.,
    };

    const fn small(label: &'static str) -> Self {
        Self {
            label,
            size: 24.,
            icon: 14.,
        }
    }
}

fn copy_button(model: &Model, id: ReplyId, copy: impl Fn(&mut Tx) + 'static) -> El {
    copy_control(model, id, CopyLook::REPLY, copy)
}

fn copy_control(
    model: &Model,
    id: ReplyId,
    look: CopyLook,
    copy: impl Fn(&mut Tx) + 'static,
) -> El {
    let copied = model.is_copied(id);
    let name = match id {
        ReplyId::Live(i) => format!("reply-{i}"),
        ReplyId::Restored(i) => format!("restored-reply-{i}"),
        ReplyId::Block(block) => format!("block-{block:x}"),
    };
    row()
        .key(format!("copy-{name}"))
        .size(look.size, look.size)
        .center()
        .focusable(true)
        .role("button")
        .label(look.label)
        .help(look.label)
        .radius(6.)
        .hover_fill(crate::ui::theme::wash().alpha(0.06))
        .child(if copied {
            copy_icon(CHECK, look.icon, FG)
                .key(format!("copied-{name}"))
                .transition(rune::Transition::scale(CHECK_SCALE))
                .transition_motion(CHECK_GROW, CHECK_EXIT)
        } else {
            copy_icon(COPY, look.icon, DIM).key(format!("copy-icon-{name}"))
        })
        .on_press(move |s: &mut State, tx: &mut Tx| {
            copy(tx);
            s.home.chat.copied = Some((id, Instant::now()));
            tx.wake_after(COPY_FEEDBACK);
        })
}

fn copy_icon(mark: Mark, size: f32, color: u32) -> El {
    mark.view(COPY_VIEW, size, color)
}

fn active_tool_label(source: &super::Messages) -> String {
    let Some(last) = source.len().checked_sub(1).map(|i| source.at(i)) else {
        return WORKING.to_owned();
    };
    if last.speaker != Speaker::Assistant {
        return WORKING.to_owned();
    }
    let Some(AnswerPart::Tool(call)) = last
        .parts
        .iter()
        .rev()
        .find(|part| !matches!(part, AnswerPart::Thinking(_)))
    else {
        return WORKING.to_owned();
    };
    if call.summary.is_empty() {
        format!("{}…", tool_verb(call))
    } else {
        format!("{} {}", tool_verb(call), call.summary)
    }
}

fn earlier_row(local: bool, earlier: Earlier) -> Option<El> {
    let shown = if local { Earlier::Available } else { earlier };
    let row = row().key("chat-earlier").center().min_h(32.).radius(6.);
    match shown {
        Earlier::None => None,
        Earlier::Loading => Some(row.child(label(LOADING_EARLIER, 13., DIM))),
        Earlier::Available | Earlier::Local => Some(
            row.focusable(true)
                .role("button")
                .label(SHOW_EARLIER)
                .hover_fill(crate::ui::theme::wash().alpha(0.06))
                .child(label(SHOW_EARLIER, 13., SOFT))
                .on_press(move |s: &mut State| {
                    s.home
                        .chat
                        .show_earlier(if local { Earlier::None } else { earlier });
                }),
        ),
    }
}

mod pages;
pub(super) use pages::Page;
mod rows;
pub(super) use rows::ROWS;

pub(crate) fn timeline(
    m: &Model,
    source: super::Messages,
    busy: bool,
    earlier: Earlier,
    reduced: bool,
) -> El {
    let live = match &source {
        super::Messages::Live(chat) => Some((chat.tail.from, chat.tail.len)),
        super::Messages::Saved(..) => None,
    };
    if let Some(page) = pages::view(m, live) {
        return page;
    }
    let count = source.len();
    if m.reading.restoring
        && source.from() > 0
        && count < m.window()
        && (matches!(source, super::Messages::Live(_))
            || matches!(earlier, Earlier::Local | Earlier::Loading))
    {
        return col().key("chat-restoring").grow(1.).center().child(label(
            LOADING_EARLIER,
            13.,
            DIM,
        ));
    }
    let first = count.saturating_sub(m.visible);
    let mut list = col()
        .w_full()
        .max_w(BODY_WIDTH + 2. * BODY_GUTTER)
        .px(BODY_GUTTER)
        .pt(12.)
        .pb(24.)
        .gap(16.);
    if let Some(row) = earlier_row(first > 0, earlier) {
        list = list.child(row);
    }
    if count == 0 && !busy {
        list = list.child(
            row()
                .center()
                .child(label("Start a conversation", 14., DIM)),
        );
    }
    let working = busy.then(|| active_tool_label(&source));
    if first < count {
        list = list.child(rows::list(source, first, reduced));
    }
    if let Some(status) = working {
        list = list.child(
            row()
                .key("chat-working")
                .center_y()
                .min_h(20.)
                .gap(10.)
                .child(ring(WORKING_RING, true))
                .child(label(status, 14., DIM).min_w(0.).shrink().truncate_fade()),
        );
    }
    rows::viewport(m)
        .key(HISTORY)
        .grow(1.)
        .min_h(0.)
        .w_full()
        .items_center()
        .scroll(ScrollSpec::stick_bottom())
        .child(list)
}

#[cfg(test)]
mod tests;

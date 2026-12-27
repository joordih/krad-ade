use super::{Opened, Subagent};
use crate::ui::glyphs::{Glyph, Mark};
use crate::{
    features::chat::Messages,
    ui::theme::wash,
    ui::tokens::{button, icon, ink, label, DARK, DIM, FG, RAISED, SOFT},
    State,
};
use rune::{col, el, row, spacer, text_input, El, Key, KeyEvent, Mods, TextStyle, Tx};

const INPUT: f32 = 52.;
const SEND: f32 = 32.;
const STOP: f32 = 10.;
const SEND_ICON: Mark = Mark::new(Glyph::ArrowUp, "M7 11.5v-9M3 6.5l4-4 4 4");
const QUEUED: &str = "After this turn";
pub(crate) const DRAFT: &str = "subagent-draft";
pub(crate) const SEND_LABEL: &str = "Send to subagent";
pub(crate) const STOP_LABEL: &str = "Stop subagent";

fn shape(name: &'static str) -> El {
    button(name).size(SEND, SEND).radius(8.).help(name)
}

fn stop_control() -> El {
    shape(STOP_LABEL)
        .press_on_return()
        .fill(wash().alpha(0.08))
        .hover_fill(wash().alpha(0.14))
        .child(el().size(STOP, STOP).radius(2.).fill(ink(FG)))
        .on_press(|s: &mut State| s.home.stop_subagent())
}

fn send_control(can_send: bool) -> El {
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

fn controls(agent: &Subagent, can_send: bool) -> El {
    let mut controls = row().gap(6.).center_y();
    if agent.is_running() {
        controls = controls.child(stop_control());
    }
    if can_send || !agent.is_running() {
        controls = controls.child(send_control(can_send));
    }
    controls
}

pub(super) fn queued(messages: Result<&Messages, &str>) -> Vec<El> {
    let Ok(Messages::Live(chat)) = messages else {
        return Vec::new();
    };
    chat.state
        .queued
        .iter()
        .enumerate()
        .map(|(index, prompt)| {
            row()
                .key(format!("subagent-queued-{index}"))
                .w_full()
                .px(4.)
                .gap(8.)
                .center_y()
                .help(prompt.text.clone())
                .child(label(QUEUED, 12., DIM))
                .child(
                    label(prompt.text.lines().next().unwrap_or_default(), 13., SOFT)
                        .grow(1.)
                        .w(0.)
                        .min_w(0.)
                        .truncate_fade(),
                )
        })
        .collect()
}

pub(super) fn composer(opened: &Opened<'_>) -> El {
    let agent = opened.agent;
    let can_send = !opened.draft.text.trim().is_empty();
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
        .child(
            text_input(opened.draft, TextStyle::new(14., 400.).lh(20.))
                .key(DRAFT)
                .label("Message this subagent")
                .placeholder("Message this subagent…", ink(DIM))
                .color(ink(FG))
                .h(INPUT)
                .px(14.)
                .pt(12.)
                .on_edit(|s: &mut State| s.home.subagent_draft())
                .on_input_key(|s: &mut State, event: &KeyEvent, _: &mut Tx| {
                    if event.key != Key::Enter || event.mods != Mods::default() {
                        return false;
                    }
                    s.home.send_to_subagent();
                    true
                }),
        )
        .child(
            row()
                .w_full()
                .padding(8.)
                .gap(6.)
                .center_y()
                .child(crate::ui::provider::mark(&agent.harness))
                .child(label(setup, 13., SOFT).min_w(0.).shrink().truncate_fade())
                .child(spacer())
                .child(controls(agent, can_send)),
        )
}

use super::{can_pick_model, modes, selected_model, switch_block, Picker, DRAFT};
use crate::{
    features::chat::{
        count_f32,
        effort::slider::{Change, Slider},
        start::deck,
        ComposerAction, Meta, Model, ModelChoice, Seat, DARK, DISABLED, ERROR, LIGHT, SURFACE,
    },
    runtime::model_id::CustomRule,
    ui::tokens::{ink, label, mono, DIM, FG, RAISED},
    State,
};
use rune::{
    col, el, row, text_input, Color, Curve, El, Key, KeyEvent, Mods, ScrollSpec, Shadow, TextStyle,
    Transition, Tx,
};

const PICKER_WIDTH: f32 = 320.;
pub(super) const SMALL_PICKER_WIDTH: f32 = 180.;
const PICKER_ITEM_HEIGHT: f32 = 32.;
const PICKER_PADDING: f32 = 5.;
const PICKER_CHROME: f32 = 12.;
const PICKER_MAX_VISIBLE: usize = 8;
const PICKER_GAP: f32 = 8.;
const HOVER_ITEM: u32 = 0x2e_2e2e;
const CUSTOM_INPUT_HEIGHT: f32 = 28.;
const CUSTOM_NOTE_HEIGHT: f32 = 18.;
const CUSTOM_GAP: f32 = 4.;
const CUSTOM_PLACEHOLDER: &str = "Custom model ID";
const CUSTOM_NOTE: &str = "Enter to use this ID";
const CUSTOM_USE: &str = "Use";
const EFFORT_TRACK: &str = "chat-effort-track";
const SUBAGENT_EFFORT_TRACK: &str = "subagent-chat-effort-track";
pub(super) const CUSTOM_MODEL: &str = "chat-model-custom";

pub(super) fn popover_shell(key: &'static str, width: f32, count: usize) -> El {
    let mut shell = col()
        .hover_group_pointer()
        .w(width)
        .key(key)
        .transition(Transition::scale(0.96))
        .transition_motion(crate::ui::motion::PICKER, Curve::linear(0.))
        .box_shadow(Shadow {
            y: 16.,
            blur: 48.,
            spread: -6.,
            color: Color::BLACK.alpha(0.60),
            ..Shadow::default()
        })
        .padding(PICKER_PADDING)
        .radius(8.)
        .fill(ink(SURFACE))
        .border(1., crate::ui::theme::wash().alpha(0.1));
    if count > PICKER_MAX_VISIBLE {
        shell = shell
            .max_h(popover_height(count))
            .scroll(ScrollSpec::default());
    }
    shell
}

fn popover_height(count: usize) -> f32 {
    count_f32(count.min(PICKER_MAX_VISIBLE)) * PICKER_ITEM_HEIGHT + PICKER_CHROME
}

pub(super) fn highlight(key: &'static str, width: f32, hover: usize) -> El {
    el().key(key)
        .absolute(
            PICKER_PADDING - 1.,
            PICKER_PADDING - 1. + PICKER_ITEM_HEIGHT * count_f32(hover),
        )
        .size(width - 2. * PICKER_PADDING, PICKER_ITEM_HEIGHT)
        .radius(6.)
        .fill(ink(HOVER_ITEM))
        .group_fill(Color::TRANSPARENT)
        .frame_motion(crate::ui::motion::INSTANT)
}

pub(super) fn option(key: String, name: impl Into<String>) -> El {
    row()
        .key(key)
        .label(name)
        .role("button")
        .hover_fill(ink(HOVER_ITEM))
        .focusable(true)
        .h(PICKER_ITEM_HEIGHT)
        .radius(6.)
        .gap(10.)
        .px(10.)
        .center_y()
}

fn use_typed_model(seat: Seat, rule: CustomRule, s: &mut State, tx: &mut Tx) {
    let Ok(id) = rule.validate(&seat.chat(s).custom_id.text) else {
        return;
    };
    seat.chat_mut(s).close_popovers();
    seat.chat_mut(s).pending_action = Some(ComposerAction::SetModel(id));
    tx.focus(seat.key(DRAFT), false);
}

fn custom_key(seat: Seat, rule: CustomRule, s: &mut State, event: &KeyEvent, tx: &mut Tx) -> bool {
    if event.mods != Mods::default() {
        return false;
    }
    match event.key {
        Key::Enter => {
            use_typed_model(seat, rule, s, tx);
            true
        }
        Key::Escape => {
            seat.chat_mut(s).close_popovers();
            tx.focus(seat.key(DRAFT), false);
            true
        }
        _ => false,
    }
}

fn custom_note(m: &Model, rule: CustomRule) -> El {
    let note = match rule.validate(&m.custom_id.text) {
        Err(problem) if !m.custom_id.text.trim().is_empty() => label(problem.message(), 12., ERROR),
        _ if rule == CustomRule::ProviderQualified => label(rule.hint(), 12., DIM),
        _ => label(CUSTOM_NOTE, 12., DIM),
    };
    note.key("chat-model-custom-note")
        .h(CUSTOM_NOTE_HEIGHT)
        .px(10.)
        .truncate_fade()
}

fn custom_use_button(m: &Model, rule: CustomRule) -> El {
    let seat = m.seat;
    let valid = rule.validate(&m.custom_id.text).is_ok();
    let button = row()
        .key("chat-model-custom-use")
        .label(CUSTOM_USE)
        .role("button")
        .h(CUSTOM_INPUT_HEIGHT)
        .px(10.)
        .radius(6.)
        .center()
        .fill(ink(if valid { LIGHT } else { DISABLED }))
        .child(label(CUSTOM_USE, 13., if valid { DARK } else { DIM }));
    if !valid {
        return button;
    }
    button
        .focusable(true)
        .on_press(move |s: &mut State, tx: &mut Tx| use_typed_model(seat, rule, s, tx))
}

fn custom_entry(m: &Model, rule: CustomRule) -> El {
    let seat = m.seat;
    let input = text_input(&m.custom_id, TextStyle::new(13., 400.).lh(18.))
        .key(seat.key(CUSTOM_MODEL))
        .label(CUSTOM_PLACEHOLDER)
        .on_edit(move |s: &mut State| &mut seat.chat_mut(s).custom_id)
        .on_input_key(move |s: &mut State, event, tx| custom_key(seat, rule, s, event, tx))
        .placeholder(CUSTOM_PLACEHOLDER, ink(DIM))
        .color(ink(FG))
        .h(CUSTOM_INPUT_HEIGHT)
        .grow(1.)
        .min_w(0.)
        .px(10.)
        .pt(5.)
        .radius(6.)
        .fill(ink(RAISED));
    col()
        .key("chat-model-custom-entry")
        .w_full()
        .pt(CUSTOM_GAP)
        .gap(CUSTOM_GAP)
        .child(
            row()
                .w_full()
                .gap(6.)
                .center_y()
                .child(input)
                .child(custom_use_button(m, rule)),
        )
        .child(custom_note(m, rule))
}

fn agent_rail(m: &Model, meta: &Meta<'_>) -> Option<El> {
    if m.seat != Seat::Main || meta.agents.is_empty() || switch_block(m, meta).is_some() {
        return None;
    }
    let current = meta.harness;
    Some(deck::rail(meta.agents.iter().enumerate().map(
        move |(index, (agent, name))| {
            let agent = *agent;
            let is_on = current == Some(agent);
            let chip = deck::chip(format!("chat-agent-{index}"), name, is_on);
            if is_on {
                return chip;
            }
            chip.on_press(move |s: &mut State, tx: &mut Tx| {
                s.home.chat.close_popovers();
                s.home.switch_agent(agent, tx);
            })
        },
    )))
}

fn model_option(seat: Seat, index: usize, choice: &ModelChoice, is_selected: bool) -> El {
    let id = choice.id.clone();
    option(
        format!("chat-model-option-{index}"),
        format!("{} · {}", choice.provider, choice.name),
    )
    .fill(if is_selected {
        ink(HOVER_ITEM)
    } else {
        Color::TRANSPARENT
    })
    .group_fill(Color::TRANSPARENT)
    .child(crate::ui::provider::mark(&choice.provider))
    .child(
        label(&choice.name, 14., FG)
            .grow(1.)
            .min_w(0.)
            .shrink()
            .truncate_fade(),
    )
    .child(mono(&choice.context, 12., DIM))
    .on_press(move |s: &mut State| {
        seat.chat_mut(s).close_popovers();
        seat.chat_mut(s).pending_action = Some(ComposerAction::SetModel(id.clone()));
    })
}

fn model_popover(m: &Model, meta: &Meta<'_>, rule: Option<CustomRule>) -> El {
    let selected = selected_model(meta);
    let mut models = col().hover_group_pointer().children(
        meta.models
            .iter()
            .enumerate()
            .map(|(index, choice)| model_option(m.seat, index, choice, selected == Some(index))),
    );
    if meta.models.len() > PICKER_MAX_VISIBLE {
        models = models
            .max_h(count_f32(PICKER_MAX_VISIBLE) * PICKER_ITEM_HEIGHT)
            .scroll(ScrollSpec::default());
    }
    let mut menu = popover_shell("chat-model-picker", PICKER_WIDTH, 0);
    if let Some(rail) = agent_rail(m, meta) {
        menu = menu.gap(CUSTOM_GAP).child(rail).child(deck::divider());
    }
    menu.child(models)
        .children(rule.map(|rule| custom_entry(m, rule)))
}

pub(super) const fn effort_track(seat: Seat) -> &'static str {
    match seat {
        Seat::Main => EFFORT_TRACK,
        Seat::Subagent => SUBAGENT_EFFORT_TRACK,
    }
}

fn slide_effort(seat: Seat, s: &mut State, change: Change) {
    let chat = seat.chat_mut(s);
    if let Some(effort) = chat.effort.apply(change) {
        chat.pending_action = Some(ComposerAction::SetEffort(effort));
    }
}

fn effort_popover(m: &Model, meta: &Meta<'_>) -> El {
    Slider {
        track: effort_track(m.seat),
        stop: "chat-effort-option",
        levels: meta.efforts,
        effort: meta.effort,
        slide: m.effort,
        act: match m.seat {
            Seat::Main => |s, change, _| slide_effort(Seat::Main, s, change),
            Seat::Subagent => |s, change, _| slide_effort(Seat::Subagent, s, change),
        },
    }
    .view(meta.panel_width.unwrap_or(f32::INFINITY))
    .key("chat-effort-picker")
}

pub(super) fn picker(m: &Model, meta: &Meta<'_>) -> Option<El> {
    let (popup, control) = match m.picker? {
        picker @ (Picker::Agent | Picker::Model)
            if can_pick_model(meta) || !meta.agents.is_empty() =>
        {
            (
                model_popover(m, meta, meta.harness.and_then(CustomRule::for_harness)),
                if picker == Picker::Agent {
                    "chat-harness"
                } else {
                    "chat-model"
                },
            )
        }
        Picker::Effort if !meta.efforts.is_empty() => (effort_popover(m, meta), "chat-effort"),
        Picker::Mode(hover) if modes::offers(meta) => {
            (modes::popover(m.seat, meta, hover), modes::CONTROL)
        }
        _ => return None,
    };
    let anchor = if super::is_compact(meta) {
        "composer-face"
    } else {
        control
    };
    let popup = popup.anchored_fit(
        m.seat.key(anchor),
        rune::Side::Top,
        rune::Align::Start,
        PICKER_GAP,
    );
    Some(match m.seat {
        Seat::Main => popup.anchored_in(crate::features::editor::CHAT_PANEL),
        Seat::Subagent => popup,
    })
}

use super::{can_pick_model, permission_mode_label, Picker, DRAFT, PERMISSION_MODES};
use crate::{
    features::chat::{
        count_f32, ComposerAction, Meta, Model, ModelChoice, DARK, DISABLED, ERROR, LIGHT, SURFACE,
    },
    runtime::model_id::CustomRule,
    ui::tokens::{ink, label, mono, DIM, FG, RAISED},
    State,
};
use krad_domain::Effort;
use rune::{
    col, el, row, text_input, Color, Curve, El, Key, KeyEvent, Mods, ScrollSpec, Shadow, TextStyle,
    Transition, Tx,
};

const PICKER_WIDTH: f32 = 320.;
const SMALL_PICKER_WIDTH: f32 = 180.;
const PICKER_ITEM_HEIGHT: f32 = 32.;
const PICKER_PADDING: f32 = 5.;
const PICKER_CHROME: f32 = 12.;
const PICKER_MAX_VISIBLE: usize = 8;
const PICKER_GAP: f32 = 8.;
const HOVER_ITEM: u32 = 0x2e_2e2e;
const CUSTOM_INPUT_HEIGHT: f32 = 28.;
const CUSTOM_NOTE_HEIGHT: f32 = 18.;
const CUSTOM_GAP: f32 = 4.;
const CUSTOM_HEIGHT: f32 = CUSTOM_INPUT_HEIGHT + CUSTOM_NOTE_HEIGHT + 2. * CUSTOM_GAP;
const CUSTOM_PLACEHOLDER: &str = "Custom model ID";
const CUSTOM_NOTE: &str = "Enter to use this ID";
const CUSTOM_USE: &str = "Use";
pub(super) const CUSTOM_MODEL: &str = "chat-model-custom";

fn popover_shell(key: &'static str, width: f32, count: usize) -> El {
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

fn highlight(key: &'static str, width: f32, hover: usize) -> El {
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

fn option(key: String, name: impl Into<String>) -> El {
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

fn use_typed_model(rule: CustomRule, s: &mut State, tx: &mut Tx) {
    let Ok(id) = rule.validate(&s.home.chat.custom_id.text) else {
        return;
    };
    s.home.chat.close_popovers();
    s.home.chat.pending_action = Some(ComposerAction::SetModel(id));
    tx.focus(DRAFT, false);
}

fn custom_key(rule: CustomRule, s: &mut State, event: &KeyEvent, tx: &mut Tx) -> bool {
    if event.mods != Mods::default() {
        return false;
    }
    match event.key {
        Key::Enter => {
            use_typed_model(rule, s, tx);
            true
        }
        Key::Escape => {
            s.home.chat.close_popovers();
            tx.focus(DRAFT, false);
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
        .on_press(move |s: &mut State, tx: &mut Tx| use_typed_model(rule, s, tx))
}

fn custom_entry(m: &Model, rule: CustomRule) -> El {
    let input = text_input(&m.custom_id, TextStyle::new(13., 400.).lh(18.))
        .key(CUSTOM_MODEL)
        .label(CUSTOM_PLACEHOLDER)
        .on_edit(|s: &mut State| &mut s.home.chat.custom_id)
        .on_input_key(move |s: &mut State, event, tx| custom_key(rule, s, event, tx))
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

fn model_popover(m: &Model, models: &[ModelChoice], hover: usize, rule: Option<CustomRule>) -> El {
    let mut menu = popover_shell("chat-model-picker", PICKER_WIDTH, models.len());
    if rule.is_some() && models.len() > PICKER_MAX_VISIBLE {
        menu = menu.max_h(popover_height(models.len()) + CUSTOM_HEIGHT);
    }
    if !models.is_empty() {
        let clamped = hover.min(models.len() - 1);
        menu = menu.child(highlight("chat-model-selection", PICKER_WIDTH, clamped));
    }
    for (index, choice) in models.iter().enumerate() {
        let id = choice.id.clone();
        menu = menu.child(
            option(
                format!("chat-model-option-{index}"),
                format!("{} · {}", choice.provider, choice.name),
            )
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
                s.home.chat.close_popovers();
                s.home.chat.pending_action = Some(ComposerAction::SetModel(id.clone()));
            }),
        );
    }
    if let Some(rule) = rule {
        menu = menu.child(custom_entry(m, rule));
    }
    menu
}

fn effort_popover(hover: usize) -> El {
    let clamped = hover.min(Effort::ALL.len().saturating_sub(1));
    let mut menu =
        popover_shell("chat-effort-picker", SMALL_PICKER_WIDTH, Effort::ALL.len()).child(
            highlight("chat-effort-selection", SMALL_PICKER_WIDTH, clamped),
        );
    for (index, effort) in Effort::ALL.into_iter().enumerate() {
        menu = menu.child(
            option(format!("chat-effort-option-{index}"), effort.label())
                .child(label(effort.label(), 14., FG))
                .on_press(move |s: &mut State| {
                    s.home.chat.pending_action = Some(ComposerAction::SetEffort(effort));
                    s.home.chat.close_popovers();
                }),
        );
    }
    menu
}

fn mode_popover(hover: usize) -> El {
    let clamped = hover.min(PERMISSION_MODES.len().saturating_sub(1));
    let mut menu = popover_shell(
        "chat-mode-picker",
        SMALL_PICKER_WIDTH,
        PERMISSION_MODES.len(),
    )
    .child(highlight(
        "chat-mode-selection",
        SMALL_PICKER_WIDTH,
        clamped,
    ));
    for (index, mode) in PERMISSION_MODES.into_iter().enumerate() {
        let name = permission_mode_label(mode);
        menu = menu.child(
            option(format!("chat-mode-option-{index}"), name)
                .child(label(name, 14., FG))
                .on_press(move |s: &mut State| {
                    s.home.chat.pending_action = Some(ComposerAction::SetPermissionMode(mode));
                    s.home.chat.close_popovers();
                }),
        );
    }
    menu
}

pub(super) fn picker(m: &Model, meta: &Meta<'_>) -> Option<El> {
    let (popup, control) = match m.picker? {
        Picker::Model(hover) if can_pick_model(meta) => (
            model_popover(
                m,
                meta.models,
                hover,
                meta.harness.and_then(CustomRule::for_harness),
            ),
            "chat-model",
        ),
        Picker::Effort(hover) if meta.effort.is_some() => (effort_popover(hover), "chat-effort"),
        Picker::Mode(hover) if meta.permission_mode.is_some() => (mode_popover(hover), "chat-mode"),
        _ => return None,
    };
    let anchor = if meta.panel_width.is_some() {
        "composer-face"
    } else {
        control
    };
    Some(popup.anchored_fit(anchor, rune::Side::Top, rune::Align::Start, PICKER_GAP))
}

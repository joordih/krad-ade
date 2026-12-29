use super::picker::{highlight, option, popover_shell, SMALL_PICKER_WIDTH};
use super::{picker_face, toolbar_button, Picker};
use crate::ui::glyphs::{Glyph, Mark};
use crate::{
    features::chat::{ComposerAction, Meta, Model, Seat, SHIELD},
    ui::tokens::{icon, label, FG, SOFT},
    State,
};
use krad_domain::PermissionMode;
use rune::El;

pub(super) const CONTROL: &str = "chat-mode";
const PERMISSION_MODES: [PermissionMode; 4] = [
    PermissionMode::Manual,
    PermissionMode::AcceptEdits,
    PermissionMode::Plan,
    PermissionMode::Auto,
];
const SHORT_NAME: usize = 8;
const SHORT_WIDTH: f32 = 92.;
const LONG_WIDTH: f32 = 114.;

struct Offer {
    name: String,
    action: ComposerAction,
}

struct Offers {
    modes: Vec<Offer>,
    current: usize,
    name: String,
    permission: Option<PermissionMode>,
}

const fn permission_label(mode: PermissionMode) -> &'static str {
    match mode {
        PermissionMode::Manual => "Manual",
        PermissionMode::AcceptEdits => "Accept edits",
        PermissionMode::Plan => "Plan",
        PermissionMode::Auto => "Auto",
        PermissionMode::DontAsk => "Don't ask",
        PermissionMode::BypassPermissions => "Bypass",
    }
}

const fn mark(mode: Option<PermissionMode>) -> Mark {
    match mode {
        Some(PermissionMode::Plan) => Mark::new(Glyph::Plan, "M4 3H12M4 8H12M4 13H9"),
        Some(PermissionMode::AcceptEdits) => {
            Mark::new(Glyph::Edit, "M10.5 3L13 5.5L6 12.5L3 13L3.5 10Z")
        }
        _ => Mark::new(
            Glyph::Shield,
            "M8 2L13 4V8C13 11 11 13 8 14C5 13 3 11 3 8V4Z",
        ),
    }
}

fn offered(meta: &Meta<'_>) -> Option<Offers> {
    if let Some(modes) = meta.agent_modes.filter(|modes| !modes.available.is_empty()) {
        return Some(Offers {
            current: modes
                .available
                .iter()
                .position(|mode| mode.id == modes.current)
                .unwrap_or_default(),
            name: modes
                .current_mode()
                .map_or_else(|| modes.current.0.clone(), |mode| mode.name.clone()),
            permission: modes.current.permission(),
            modes: modes
                .available
                .iter()
                .map(|mode| Offer {
                    name: mode.name.clone(),
                    action: ComposerAction::SetAgentMode(mode.id.clone()),
                })
                .collect(),
        });
    }
    let current = meta.permission_mode?;
    Some(Offers {
        current: PERMISSION_MODES
            .iter()
            .position(|mode| *mode == current)
            .unwrap_or_default(),
        name: permission_label(current).to_owned(),
        permission: Some(current),
        modes: PERMISSION_MODES
            .into_iter()
            .map(|mode| Offer {
                name: permission_label(mode).to_owned(),
                action: ComposerAction::SetPermissionMode(mode),
            })
            .collect(),
    })
}

pub(super) fn offers(meta: &Meta<'_>) -> bool {
    meta.permission_mode.is_some()
        || meta
            .agent_modes
            .is_some_and(|modes| !modes.available.is_empty())
}

pub(super) fn width(meta: &Meta<'_>) -> f32 {
    offered(meta).map_or(0., |offers| {
        if offers.name.chars().count() > SHORT_NAME {
            LONG_WIDTH
        } else {
            SHORT_WIDTH
        }
    })
}

pub(super) fn control(m: &Model, meta: &Meta<'_>, tight: bool) -> Option<El> {
    let offers = offered(meta)?;
    let initial = offers.current;
    let seat = m.seat;
    let face = picker_face(
        toolbar_button(
            seat.key(CONTROL),
            "Permission mode",
            matches!(m.picker, Some(Picker::Mode(_))),
        )
        .help(format!("Permission mode: {}", offers.name)),
        tight,
        icon(mark(offers.permission), 16., SOFT),
        &offers.name,
        (!super::is_compact(meta)).then(|| icon(SHIELD, 14., SOFT)),
    );
    Some(face.on_press(move |s: &mut State| {
        let open = !matches!(seat.chat_mut(s).picker, Some(Picker::Mode(_)));
        seat.chat_mut(s).close_popovers();
        if open {
            seat.chat_mut(s).picker = Some(Picker::Mode(initial));
        }
    }))
}

pub(super) fn popover(seat: Seat, meta: &Meta<'_>, hover: usize) -> El {
    let modes = offered(meta).map_or_else(Vec::new, |offers| offers.modes);
    let count = modes.len();
    let mut menu = popover_shell("chat-mode-picker", SMALL_PICKER_WIDTH, count).child(highlight(
        "chat-mode-selection",
        SMALL_PICKER_WIDTH,
        hover.min(count.saturating_sub(1)),
    ));
    for (index, Offer { name, action }) in modes.into_iter().enumerate() {
        menu = menu.child(
            option(format!("chat-mode-option-{index}"), &name)
                .child(label(&name, 14., FG).truncate_fade())
                .on_press(move |s: &mut State| {
                    seat.chat_mut(s).pending_action = Some(action.clone());
                    seat.chat_mut(s).close_popovers();
                }),
        );
    }
    menu
}

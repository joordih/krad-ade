use super::{
    attachments, col, icon, ink, label, picker, row, spacer, El, Kind, Model, ModelOffer,
    PermissionMode, State, DIM, FG, PERMISSIONS,
};
use crate::ui::glyphs::{Glyph, Mark};

const MODEL_NAME_WIDTH: f32 = 220.;
const COMPACT: f32 = 640.;
const DISABLED: u32 = 0x3a_3a3a;
const CONTROL_TEXT: u32 = 0xdb_dbdb;
const LIGHT: u32 = 0xed_e8e4;
const DARK: u32 = 0x12_1212;

const fn permission_label(mode: PermissionMode) -> &'static str {
    match mode {
        PermissionMode::AcceptEdits => "Accept edits",
        PermissionMode::Manual => "Manual",
        PermissionMode::Auto => "Auto",
        PermissionMode::Plan => "Plan",
        PermissionMode::DontAsk => "Don't ask",
        PermissionMode::BypassPermissions => "Bypass permissions",
    }
}

fn permissions(m: &Model, pending: bool, limit: f32) -> El {
    let perm_index = PERMISSIONS
        .iter()
        .position(|(mode, _, _)| *mode == m.permission_mode)
        .unwrap_or_default();
    let perm_name = permission_label(m.permission_mode);
    picker::trigger(
        Kind::Permission,
        perm_name.to_owned(),
        perm_index,
        m,
        pending,
    )
    .child(
        label(perm_name, 14., CONTROL_TEXT)
            .max_w(limit)
            .truncate_fade(),
    )
    .child(picker::chevron())
}

fn send_button(enabled: bool) -> El {
    let mut send = row()
        .key("Send")
        .label("Send")
        .role("button")
        .size(32., 32.)
        .center()
        .radius(8.)
        .fill(ink(if enabled { LIGHT } else { DISABLED }))
        .child(icon(
            Mark::new(Glyph::ArrowUp, "M7 11.5v-9M3 6.5l4-4 4 4"),
            14.,
            if enabled { DARK } else { DIM },
        ));
    if enabled {
        send = send
            .focusable(true)
            .on_press(|s: &mut State| s.home.create_chat());
    }
    send
}

pub(super) fn stacked(m: &Model, width: f32) -> bool {
    m.switching() && width < 326.
}

pub(super) fn controls(
    m: &Model,
    offers: &[ModelOffer],
    pending: bool,
    connected: bool,
    width: f32,
) -> El {
    let enabled = connected && m.can_start(pending) && m.picker.is_none();
    let harness_index = m
        .providers()
        .position(|h| h == m.harness)
        .unwrap_or_default();
    let harness_name = m.provider_name(m.harness);
    let compact = width < COMPACT;
    let dense = m.switching() && width < 480.;
    let limit = if dense {
        if stacked(m, width) {
            (width - 118.).max(40.)
        } else {
            (width - 182.) / 2.
        }
    } else if compact {
        ((width - 210.) / 3.).max(40.)
    } else {
        110.
    };
    let harness_btn = picker::trigger(
        Kind::Harness,
        harness_name.to_owned(),
        harness_index,
        m,
        pending,
    );
    let harness_btn = if dense {
        harness_btn
            .px(4.)
            .gap(3.)
            .child(crate::ui::provider::mark(harness_name))
    } else {
        harness_btn.child(
            label(harness_name, 14., CONTROL_TEXT)
                .max_w(limit)
                .truncate_fade(),
        )
    }
    .child(picker::chevron());
    let active = m.active_model(offers);
    let model_btn = picker::trigger(
        Kind::Model,
        format!("{} / {}", active.provider, active.name),
        active.row,
        m,
        pending,
    )
    .children((!compact).then(|| crate::ui::provider::mark(&active.provider)))
    .child(
        label(
            if width < 480. && m.choice.is_none() {
                "Model".to_owned()
            } else {
                active.name
            },
            14.,
            FG,
        )
        .max_w(if dense {
            limit
        } else if compact {
            limit + 12.
        } else {
            (width - 495.).min(MODEL_NAME_WIDTH)
        })
        .truncate_fade(),
    )
    .child(picker::chevron());
    let perm_btn = permissions(m, pending, limit);
    let fit = |item: El| {
        if dense {
            item.px(4.).gap(3.).min_w(0.).shrink()
        } else {
            item
        }
    };
    let actions = |bar: El| {
        bar.child(fit(perm_btn))
            .child(spacer())
            .children(connected.then(|| m.voice.control(pending)))
            .child(send_button(enabled))
    };
    let line = || row().gap(4.).center_y();
    if stacked(m, width) {
        return col()
            .padding(8.)
            .gap(4.)
            .child(line().child(harness_btn).child(fit(model_btn)))
            .child(actions(line()));
    }
    let mut bar = line().padding(8.);
    if connected && !m.switching() {
        bar = bar.child(attachments::button(pending));
    }
    actions(bar.child(harness_btn).child(fit(model_btn)))
}

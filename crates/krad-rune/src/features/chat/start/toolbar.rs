use super::{
    attachments, col, icon, ink, label, picker, row, spacer, Effort, El, Kind, Model, ModelOffer,
    PermissionMode, State, DIM, FG, PERMISSIONS,
};
use crate::features::chat::composer::{effort_label, effort_mark, effort_position};
use crate::features::chat::Seat;
use crate::ui::glyphs::{Glyph, Mark};

const MODEL_NAME_WIDTH: f32 = 220.;
const COMPACT: f32 = 640.;
const NAMED_EFFORT: f32 = 700.;
const EFFORT_NAME_WIDTH: f32 = 72.;
const EFFORT_MARK_WIDTH: f32 = 28.;
const COMPACT_LABEL_WIDTH: f32 = 36.;
const LABEL_WIDTH: f32 = 110.;
const LABEL_WIDTH_BESIDE_EFFORT: f32 = 90.;
const DISABLED: u32 = 0x3a_3a3a;
const CONTROL_TEXT: u32 = 0xdb_dbdb;
const LIGHT: u32 = 0xed_e8e4;
const DARK: u32 = 0x12_1212;

pub(super) const fn permission_label(mode: PermissionMode) -> &'static str {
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

#[derive(Clone, Copy)]
enum EffortFace {
    Hidden,
    Dense,
    Mark,
    Named,
}

impl EffortFace {
    fn of(levels: &[Effort], width: f32, dense: bool) -> Self {
        if levels.is_empty() {
            Self::Hidden
        } else if dense {
            Self::Dense
        } else if width < NAMED_EFFORT {
            Self::Mark
        } else {
            Self::Named
        }
    }

    const fn room(self) -> f32 {
        match self {
            Self::Hidden => 0.,
            Self::Dense => 32.,
            Self::Mark => 60.,
            Self::Named => 130.,
        }
    }
}

fn effort(m: &Model, levels: &[Effort], pending: bool, face: EffortFace) -> Option<El> {
    if matches!(face, EffortFace::Hidden) {
        return None;
    }
    let chosen = m.active_effort(levels);
    let item = picker::trigger(
        Kind::Effort,
        format!("Effort: {}", chosen.map_or("Default", Effort::label)),
        effort_position(chosen, levels),
        m,
        pending,
    )
    .child(effort_mark(chosen, levels));
    Some(match face {
        EffortFace::Named => item
            .child(
                label(effort_label(chosen), 14., CONTROL_TEXT)
                    .max_w(EFFORT_NAME_WIDTH)
                    .truncate_fade(),
            )
            .child(picker::chevron()),
        EffortFace::Hidden | EffortFace::Dense | EffortFace::Mark => {
            item.w(EFFORT_MARK_WIDTH).px(0.).center()
        }
    })
}

pub(super) fn send_button(enabled: bool) -> El {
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

fn label_limit(m: &Model, width: f32, dense: bool, face: EffortFace) -> f32 {
    let room = face.room();
    if dense {
        return if stacked(m, width) {
            (width - 118. - room).max(40.)
        } else {
            (width - 182. - room) / 2.
        };
    }
    if width < COMPACT {
        return ((width - 210. - room) / 3.).max(COMPACT_LABEL_WIDTH);
    }
    match face {
        EffortFace::Hidden => LABEL_WIDTH,
        EffortFace::Dense | EffortFace::Mark | EffortFace::Named => LABEL_WIDTH_BESIDE_EFFORT,
    }
}

fn model_limit(width: f32, dense: bool, limit: f32, face: EffortFace) -> f32 {
    if dense {
        return limit;
    }
    if width < COMPACT {
        return limit + 12.;
    }
    (width - 495. - face.room() + 2. * (LABEL_WIDTH - limit)).min(MODEL_NAME_WIDTH)
}

fn model_button(m: &Model, offers: &[ModelOffer], pending: bool, width: f32, limit: f32) -> El {
    let active = m.active_model(offers);
    picker::trigger(
        Kind::Model,
        format!("{} / {}", active.provider, active.name),
        active.row,
        m,
        pending,
    )
    .children((width >= COMPACT).then(|| crate::ui::provider::mark(&active.provider)))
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
        .max_w(limit)
        .truncate_fade(),
    )
    .child(picker::chevron())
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
    let dense = m.switching() && width < 480.;
    let levels = m.effort_levels(offers);
    let face = EffortFace::of(&levels, width, dense);
    let limit = label_limit(m, width, dense, face);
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
    let model_btn = model_button(
        m,
        offers,
        pending,
        width,
        model_limit(width, dense, limit, face),
    );
    let effort_btn = effort(m, &levels, pending, face);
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
            .children(connected.then(|| m.voice.control(pending, Seat::Main)))
            .child(send_button(enabled))
    };
    let line = || row().gap(4.).center_y();
    if stacked(m, width) {
        return col()
            .padding(8.)
            .gap(4.)
            .child(
                line()
                    .child(harness_btn)
                    .child(fit(model_btn))
                    .children(effort_btn),
            )
            .child(actions(line()));
    }
    let mut bar = line().padding(8.);
    if connected && !m.switching() {
        bar = bar.child(attachments::button(pending));
    }
    actions(
        bar.child(harness_btn)
            .child(fit(model_btn))
            .children(effort_btn),
    )
}

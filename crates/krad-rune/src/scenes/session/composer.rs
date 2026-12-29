use super::{
    button, col, dot, el, icon, ink, label, mono, row, spacer, Color, El, Model, Phase, State,
    AMBER, DIM, FG, GREEN, PROMPT, RAISED, RED, SOFT,
};
use crate::ui::glyphs::{Glyph, Mark};
const MODELS: [(&str, &str, &str); 5] = [
    ("anthropic", "Claude Opus 5.5", "200k"),
    ("anthropic", "Claude Sonnet 5.5", "1M"),
    ("openai", "gpt-5.2 codex", "400k"),
    ("opencode", "Sonnet 5.5", "1M"),
    ("gateway", "gemini 3 pro", "1M"),
];
const LIGHT: u32 = 0x00ed_e8e4;
const DARK: u32 = 0x0012_1212;
const SURFACE: u32 = 0x001c_1c1c;
fn workers(m: &Model, width: f32) -> El {
    let idx = m.worker_step();
    let bus = match m.phase {
        Phase::Testing => 2,
        Phase::Merged => 3,
        Phase::Denied => 4,
        Phase::Permission => 1,
        _ => 0,
    };
    let mut list = col()
        .w(width - 20.)
        .h(93.)
        .px(13.)
        .py(7.)
        .corners([10., 10., 0., 0.])
        .fill(ink(SURFACE))
        .border_sides([1., 1., 0., 1.], Color::srgba(0xffff_ff14));
    for (name, words, step, agent) in [
        (
            "theme tokens",
            &["Editing theme.rs", "Editing tokens.rs", "cargo check"][..],
            idx,
            "codex",
        ),
        (
            "session list",
            &["Running tests", "Reading list.rs", "Editing list.rs"][..],
            idx,
            "claude",
        ),
        (
            "bus",
            &[
                "Writing bus tests",
                "Waiting for permission",
                "Running tests",
                "Done, merged into lead",
                "Denied",
            ][..],
            bus,
            "claude",
        ),
    ] {
        let status = match (name, m.phase) {
            ("bus", Phase::Permission) => dot(AMBER),
            ("bus", Phase::Merged) => icon(
                Mark::new(Glyph::Check, "m1.5 5.5 2.2 2.2L8.5 2.5"),
                10.,
                GREEN,
            ),
            ("bus", Phase::Denied) => dot(RED),
            _ => super::indicators::ring(10., true),
        };
        list = list.child(
            row()
                .h(26.)
                .gap(10.)
                .center_y()
                .child(el().size(10., 10.).center().child(status))
                .child(label(name, 13., SOFT).w(110.))
                .child(super::indicators::reel(name, words, step, 13.))
                .child(mono(agent, 12., DIM)),
        );
    }
    list
}
fn permission() -> El {
    let mut actions = row().gap(6.);
    for (title, phase) in [
        ("Allow once", Phase::Testing),
        ("Always for cargo test", Phase::Testing),
        ("Deny", Phase::Denied),
    ] {
        let mut action = button(title).px(12.).on_press(move |s: &mut State| {
            s.session.phase = phase;
            s.session.elapsed = 0.;
        });
        if title == "Allow once" {
            action = action.fill(ink(LIGHT));
        } else if phase == Phase::Testing {
            action = action.px(13.).border(1., Color::WHITE.alpha(0.1));
        }
        let caption = match title {
            "Allow once" => label(title, 14., DARK).font(rune::TextStyle::new(14., 500.).lh(20.)),
            "Deny" => label(title, 14., SOFT),
            _ => label(title, 14., FG),
        };
        actions = actions.child(action.child(caption));
    }
    col()
        .h(152.)
        .py(15.)
        .px(17.)
        .gap(10.)
        .radius(10.)
        .fill(ink(RAISED))
        .border(1., Color::WHITE.alpha(0.1))
        .child(row().gap(8.).center_y().child(dot(AMBER)).child(label(
            "bus worker wants to run a command",
            14.,
            SOFT,
        )))
        .child(
            row()
                .h(40.)
                .center_y()
                .border(1., Color::WHITE.alpha(0.08))
                .px(13.)
                .fill(ink(DARK))
                .radius(6.)
                .child(mono("cargo test -p krad-runtime -- bus::", 13., FG)),
        )
        .child(actions.mt(2.))
}
pub(crate) fn controls(m: &Model, new: bool, reduced: bool) -> El {
    let down = || {
        icon(
            Mark::new(Glyph::ChevronDown, "m2.5 4 2.5 2.5L7.5 4"),
            10.,
            DIM,
        )
    };
    let enabled = !new && m.phase == Phase::Idle;
    let mut send = button("Send")
        .w(32.)
        .radius(8.)
        .fill(ink(if enabled { LIGHT } else { 0x003a_3a3a }))
        .child(icon(
            Mark::new(Glyph::ArrowUp, "M7 11.5v-9M3 6.5l4-4 4 4"),
            14.,
            if enabled { DARK } else { DIM },
        ));
    if enabled {
        send = send.on_press(move |s: &mut State| {
            if reduced {
                s.session.phase = Phase::Permission;
                s.session.visible = super::REPLY.len();
            } else {
                s.session.phase = Phase::Working;
            }
            s.session.elapsed = 0.;
            s.session.picker = None;
        });
    }
    let mut model = button("Model");
    if m.picker.is_some() {
        let active = Color::srgba(0xffff_ff1a);
        model = model.fill(active).hover_fill(active);
    }
    row()
        .gap(4.)
        .padding(8.)
        .center_y()
        .child(el().size(32., 32.).center().child(icon(
            Mark::new(Glyph::Add, "M8 3v10M3 8h10"),
            16.,
            DIM,
        )))
        .child(
            row()
                .gap(6.)
                .px(8.)
                .center_y()
                .child(label("Claude Code", 14., 0x00db_dbdb))
                .child(down()),
        )
        .child(
            model
                .gap(6.)
                .px(8.)
                .child(label("anthropic /", 14., DIM))
                .child(label(MODELS[m.selection].1, 14., FG))
                .child(down())
                .on_press(|s: &mut State| {
                    s.session.picker = if s.session.picker.is_none() {
                        Some(1)
                    } else {
                        None
                    }
                }),
        )
        .child(
            row()
                .gap(6.)
                .px(8.)
                .center_y()
                .child(label(
                    if new { "Accept edits" } else { "High" },
                    14.,
                    0x00db_dbdb,
                ))
                .child(down()),
        )
        .child(spacer())
        .child(send)
}
pub(crate) fn picker(hover: usize) -> El {
    let mut menu = col()
        .child(
            el().key("model-selection")
                .absolute(
                    4.,
                    4. + 32. * f32::from(u8::try_from(hover).unwrap_or_default()),
                )
                .size(310., 32.)
                .radius(6.)
                .fill(ink(0x002e_2e2e))
                .frame_motion(crate::ui::motion::INSTANT),
        )
        .w(320.)
        .key("model-picker")
        .transition(rune::Transition::scale(0.96))
        .transition_motion(crate::ui::motion::PICKER, rune::Curve::linear(0.))
        .box_shadow(rune::Shadow {
            y: 16.,
            blur: 48.,
            spread: -6.,
            color: Color::BLACK.alpha(0.60),
            ..rune::Shadow::default()
        })
        .padding(5.)
        .radius(8.)
        .fill(ink(SURFACE))
        .border(1., Color::WHITE.alpha(0.1));
    for (i, (provider, model, context)) in MODELS.iter().copied().enumerate() {
        let item = button(model)
            .gap(10.)
            .px(10.)
            .child(label(provider, 14., DIM).w(72.))
            .child(label(model, 14., FG))
            .child(spacer())
            .child(mono(context, 12., DIM))
            .on_hover(move |s: &mut State| s.session.picker = Some(i))
            .on_press(move |s: &mut State| {
                s.session.selection = i;
                s.session.picker = None;
            });
        menu = menu.child(item);
    }
    menu
}
pub(super) fn dock(m: &Model, panel: f32, reduced: bool) -> El {
    let width = (panel - 24.).min(644.);
    let face = if m.phase == Phase::Permission {
        permission().key("permission")
    } else {
        let idle = m.phase == Phase::Idle;
        col()
            .w(width)
            .h(106.)
            .key("prompt")
            .padding(1.)
            .radius(10.)
            .fill(ink(RAISED))
            .border(1., Color::WHITE.alpha(0.1))
            .child(col().px(16.).h(48.).child(el().h(14.)).child(label(
                if idle {
                    PROMPT
                } else {
                    "Ask anything, / for commands, @ for context..."
                },
                14.,
                if idle { FG } else { DIM },
            )))
            .child(controls(m, false, reduced))
    };
    let mut dock = col()
        .w(width)
        .child(row().px(10.).child(workers(m, width)))
        .child(
            col()
                .key("composer-face")
                .animated_height(
                    if m.phase == Phase::Permission {
                        152.
                    } else {
                        106.
                    },
                    if m.phase == Phase::Permission {
                        crate::ui::motion::MORPH
                    } else {
                        crate::ui::motion::MORPH_EXIT
                    },
                )
                .clip_rounded(10.)
                .child(face),
        );
    if let Some(h) = m.picker {
        dock = dock.child(picker(h).absolute(150., -83.));
    }
    col().items_center().child(dock).child(el().h(12.))
}

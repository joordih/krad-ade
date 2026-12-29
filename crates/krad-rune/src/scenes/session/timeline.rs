use super::{
    badge, button, col, el, icon, ink, label, mono, row, spacer, Color, El, Model, Phase, State,
    TextStyle, DIM, FG, GREEN, PROMPT, RAISED, REPLY, SOFT, TABS,
};
use crate::ui::glyphs::{Glyph, Mark};
const FIRST:&str="Move session state out of the GPUI layer and put an event bus between the runtime and the views.";
const ANSWER:&str="Three crates moved as they were. The sidebar and the session list now read from the bus instead of calling cx.notify, so the runtime runs without a window. I split the rest across three workers.";
pub(super) fn header(m: &Model) -> El {
    row()
        .h(52.)
        .pl(16.)
        .pr(12.)
        .gap(8.)
        .center_y()
        .child(badge("K"))
        .child(label("krad-ade", 14., DIM))
        .child(label("/", 14., 0x005c_5c5c))
        .child(label(TABS[m.tab].1, 14., FG).font(TextStyle::new(14., 500.)))
        .child(label("···", 14., DIM))
        .child(spacer())
        .child(super::indicators::ring(
            14.,
            matches!(m.phase, Phase::Working | Phase::Streaming),
        ))
        .child(super::indicators::counter(m))
        .child(
            button("Replay demo")
                .size(28., 28.)
                .ml(8.)
                .child(icon(
                    Mark::new(Glyph::Refresh, "M3 8a5 5 0 1 0 1.5-3.5M3 2.5v2.5h2.5"),
                    16.,
                    DIM,
                ))
                .on_press(|s: &mut State| s.session = Model::default()),
        )
}
fn bubble(value: &str) -> El {
    row().child(spacer()).child(
        col()
            .w(488.)
            .fill(ink(RAISED))
            .radius(10.)
            .px(14.)
            .py(10.)
            .child(label(value, 14., FG).w_full().wrap()),
    )
}
fn tools(open: bool) -> El {
    let mut group = col().gap(6.).child(
        row()
            .h(24.)
            .key("tools")
            .center_y()
            .gap(6.)
            .child(label("Explored 3 files, edited 1", 14., SOFT))
            .child(icon(
                if open {
                    Mark::new(Glyph::ChevronDown, "M3 4.5 6 7.5 9 4.5")
                } else {
                    Mark::new(Glyph::ChevronRight, "m4.5 3 3 3-3 3")
                },
                12.,
                SOFT,
            ))
            .on_press(|s: &mut State| s.session.tools = !s.session.tools),
    );
    {
        let mut list = col().pt(4.).pb(2.).gap(4.);
        for (verb, file, result) in [
            ("Read", "runtime/src/session.rs", ""),
            ("Search", "cx.notify", "38 results"),
            ("Read", "krad-ui/src/sidebar.rs", ""),
            ("Edit", "runtime/src/bus.rs", "+64"),
        ] {
            list = list.child(
                row()
                    .gap(8.)
                    .child(label(verb, 13., DIM))
                    .child(mono(file, 12.5, SOFT))
                    .child(if verb == "Edit" {
                        mono(result, 12.5, GREEN)
                    } else {
                        label(result, 13., DIM)
                    }),
            );
        }
        group = group.child(
            row()
                .key("tool-steps")
                .animated_height_auto(open, crate::ui::motion::FOLD)
                .clip_rounded(0.)
                .px(2.)
                .gap(11.)
                .child(el().w(1.).my(6.).fill(Color::WHITE.alpha(0.08)))
                .child(list),
        );
    }
    group
}
pub(super) fn messages(m: &Model, width: f32) -> El {
    const CODE_SIZE: f32 = 13.;
    let copy = button("Copy reply")
        .size(28., 28.)
        .child(if m.copy_left > 0. {
            icon(Mark::new(Glyph::Check, "m3.5 8.5 3 3 6-7"), 16., FG)
        } else {
            icon(Mark::new(Glyph::Copy, "M7 5.5h5q1.5 0 1.5 1.5v5q0 1.5-1.5 1.5H7q-1.5 0-1.5-1.5V7q0-1.5 1.5-1.5ZM10.5 3.5v-.5a.5.5 0 0 0-.5-.5H3a.5.5 0 0 0-.5.5v7a.5.5 0 0 0 .5.5h.5"),16.,DIM)
        })
        .on_press(|s: &mut State, tx: &mut rune::Tx| {
            tx.copy(ANSWER);
            s.session.copy_left = 2.;
        });
    let mut body = col()
        .px(((width - 620.) / 2.).max(24.))
        .pt(12.)
        .pb(24.)
        .gap(16.)
        .grow(1.)
        .child(bubble(FIRST))
        .child(tools(m.tools))
        .child(
            col()
                .gap(10.)
                .child(
                    rune::rich(
                        ANSWER,
                        vec![rune::Span::new(107, 116)
                            .mono()
                            .size(CODE_SIZE)
                            .color(ink(0x00c3_d4fd))],
                    )
                    .color(ink(FG))
                    .font(TextStyle::new(14., 400.).lh(20.))
                    .w_full()
                    .mb(-crate::ui::text_scale::code_offset(CODE_SIZE))
                    .wrap(),
                )
                .child(copy),
        );
    if m.phase != Phase::Idle {
        body = body.child(bubble(PROMPT));
    }
    if matches!(m.phase, Phase::Working | Phase::Streaming) {
        body = body.child(super::indicators::working(m));
    }
    if m.visible > 0 {
        body = body.child(label(&REPLY[..m.visible], 14., FG).w_full().wrap());
    }
    body.key("conversation")
        .min_h(0.)
        .scroll(rune::ScrollSpec::stick_bottom())
}

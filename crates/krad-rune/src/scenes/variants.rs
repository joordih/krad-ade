use crate::{
    scenes::chrome::shell,
    ui::widgets::{
        c, clipped_panel as panel, compact_body, dot, hair, heading, label, mono,
        sized_button as button, space, strip, ACTIVE, BODY, CARD, DARK, GREEN, MARK, MUTED, RED,
        SUB, WHITE,
    },
    Page, State,
};
use rune::{col, row, Cx, El};

const DIVIDER: u32 = 0x23_2323;
const LOG_BORDER: u32 = 0x1f_1f1f;
const TOAST_WIDTH: f32 = 333.;
const TOAST_HEIGHT: f32 = 42.;
const TOAST_BOTTOM: f32 = 24.;
const PANEL_INSET: f32 = 8.;
const RUN_PADDING: f32 = 12.;

#[derive(Default)]
pub(crate) struct Model {
    winner: Option<usize>,
}

struct Attempt {
    id: &'static str,
    harness: &'static str,
    model: &'static str,
    extra: &'static str,
    stats: [&'static str; 5],
    result: u32,
    files: &'static [(&'static str, &'static str, &'static str)],
    summary: &'static str,
    log: [&'static str; 6],
}
const ATTEMPTS: [Attempt; 4] = [
    Attempt {
        id: "A",
        harness: "Codex",
        model: "gpt-5.2",
        extra: "No extra instruction",
        stats: ["46/48", "+301 −120", "$1.10", "412k", "9m 12s"],
        result: RED,
        files: &[
            ("picker/mod.rs", "+140", "−60"),
            ("picker/rows.rs", "+120", "−40"),
            ("composer/bar.rs", "+41", "−20"),
        ],
        summary: concat!(
            "Rewrote the picker as a virtual list. Two snapshot tests ",
            "fail on the provider marks in light mode."
        ),
        log: [
            "> read picker/mod.rs",
            "> edit picker/rows.rs (4 hunks)",
            "> cargo test -p krad-ui picker",
            "test picker::marks_light ... FAILED",
            "test picker::marks_dark ... FAILED",
            "46 passed; 2 failed",
        ],
    },
    Attempt {
        id: "B",
        harness: "Claude Code",
        model: "Opus 5.5",
        extra: "Reuse the composer chip",
        stats: ["48/48", "+232 −96", "$1.80", "298k", "7m 40s"],
        result: GREEN,
        files: &[
            ("picker/mod.rs", "+98", "−52"),
            ("picker/provider.rs", "+86", "−10"),
            ("composer/bar.rs", "+48", "−34"),
        ],
        summary: concat!(
            "Context window shows on every row; provider badge reuses ",
            "the composer chip. Arrow keys and type-ahead work without the pointer."
        ),
        log: [
            "> read composer/bar.rs",
            "> edit picker/provider.rs",
            "> edit picker/mod.rs (3 hunks)",
            "> cargo test -p krad-ui picker",
            "48 passed; 0 failed",
            "> headless snapshot picker ok",
        ],
    },
    Attempt {
        id: "C",
        harness: "opencode",
        model: "Sonnet 5.5",
        extra: "No extra instruction",
        stats: ["48/48", "+410 −88", "$0.90", "520k", "12m 03s"],
        result: GREEN,
        files: &[
            ("picker/mod.rs", "+210", "−40"),
            ("picker/search.rs", "+150", "−18"),
            ("theme/tokens.rs", "+50", "−30"),
        ],
        summary: concat!(
            "Adds fuzzy search across providers. Changes two theme tokens ",
            "the editor also uses."
        ),
        log: [
            "> grep ProviderMark",
            "> edit picker/search.rs",
            "> edit theme/tokens.rs",
            "> cargo test -p krad-ui",
            "48 passed; 0 failed",
            "note: touched shared tokens",
        ],
    },
    Attempt {
        id: "D",
        harness: "Gateway",
        model: "gemini 3 pro",
        extra: "Keep it under 200 lines",
        stats: ["47/48", "+168 −74", "$0.40", "190k", "6m 55s"],
        result: crate::ui::widgets::GOLD,
        files: &[
            ("picker/mod.rs", "+120", "−58"),
            ("picker/rows.rs", "+48", "−16"),
        ],
        summary: concat!(
            "Smallest change. One flaky test in the keyboard suite passed ",
            "on retry."
        ),
        log: [
            "> read picker/mod.rs",
            "> edit picker/rows.rs",
            "> cargo test -p krad-ui picker",
            "test keys::type_ahead ... FAILED",
            "retry: keys::type_ahead ... ok",
            "47 passed; 1 flaky",
        ],
    },
];
fn metrics(a: &Attempt) -> El {
    let [tests, diff, cost, tokens, time] = a.stats;
    let checks = if a.result == GREEN {
        ("Checks", "pass", GREEN)
    } else {
        ("Checks", "fail", RED)
    };
    let mut table = col().gap(1.).fill(c(DIVIDER)).radius(8.).clip_rounded(8.);
    for group in [
        [
            ("Tests", tests, a.result),
            ("Diff", diff, BODY),
            ("Cost", cost, BODY),
        ],
        [("Tokens", tokens, BODY), ("Time", time, BODY), checks],
    ] {
        let mut line = row().gap(1.);
        for (name, value, color) in group {
            line = line.child(
                col()
                    .w(0.)
                    .grow(1.)
                    .px(12.)
                    .py(10.)
                    .fill(c(CARD))
                    .child(label(name, 12., MUTED))
                    .child(mono(value, 14., color)),
            );
        }
        table = table.child(line);
    }
    table
}
fn attempt(index: usize, a: &Attempt, winner: Option<usize>, available: f32) -> El {
    let won = winner == Some(index);
    let mut heading_row = strip(8.)
        .child(
            row()
                .size(20., 20.)
                .center()
                .radius(4.)
                .fill(c(MARK))
                .child(mono(a.id, 11., WHITE)),
        )
        .child(heading(a.harness, 14.))
        .child(label(a.model, 14., MUTED))
        .child(space());
    if won {
        heading_row = heading_row.child(label("Winner", 12., GREEN));
    }
    let mut files = col().gap(2.);
    for (name, add, remove) in a.files {
        files = files.child(
            strip(8.)
                .h(26.)
                .child(mono(name, 12.5, SUB))
                .child(space())
                .child(mono(add, 12., GREEN))
                .child(mono(remove, 12., RED)),
        );
    }
    let mut log = col()
        .grow(1.)
        .min_h(0.)
        .radius(8.)
        .border(1., c(LOG_BORDER))
        .padding(13.)
        .fill(c(DARK))
        .child(compact_body(a.summary, BODY).wrap().mb(9.));
    for entry in a.log {
        log = log.child(mono(entry, 12., MUTED));
    }
    let pick = button(
        if won {
            "Merge into group"
        } else {
            "Keep this one"
        },
        32.,
        12.,
        true,
    )
    .key(format!("keep-{}", a.id))
    .focusable(true)
    .on_press(move |s: &mut State| s.variants.winner = Some(index));
    let actions = strip(6.)
        .child(pick)
        .child(button("Open diff", 32., 12., false));
    let width = match winner {
        None => (available - 3.) / 4.,
        Some(_) if won => available * 0.5,
        _ => 0.,
    };
    let body = col()
        .min_w(300.)
        .h_full()
        .gap(12.)
        .px(8.)
        .py(4.)
        .child(heading_row)
        .child(label(a.extra, 13., MUTED))
        .child(metrics(a))
        .child(files)
        .child(log)
        .child(actions);
    col()
        .key(a.id)
        .w(width)
        .frame_motion(crate::ui::motion::REFLOW)
        .clip_rounded(0.)
        .child(body)
}
fn reset(s: &mut State) {
    s.variants.winner = None;
}
pub(crate) fn view(s: &State, cx: &mut Cx<State>) -> El {
    let winner = s.variants.winner;
    let hint = if winner.is_some() {
        ""
    } else {
        "Pick a winner, the others are discarded with their worktrees"
    };
    let header = strip(10.)
        .h(56.)
        .pl(20.)
        .pr(16.)
        .child(heading("Model picker redesign", 14.))
        .child(label(
            "Variant run · 4 attempts · started 12 min ago",
            13.,
            MUTED,
        ))
        .child(space())
        .child(label(hint, 13., MUTED))
        .child(
            row()
                .key("reset")
                .h(30.)
                .center()
                .px(10.)
                .radius(6.)
                .hover(hair())
                .on_press(reset)
                .child(label("Reset", 13., SUB)),
        );
    let prompt = label(
        concat!(
            "Redesign the composer model picker: provider marks, context window per model, ",
            "keyboard first. Keep the public picker API."
        ),
        13.,
        SUB,
    )
    .ml(20.)
    .mb(14.);
    let panel_width = cx.window_size().0 - 2. * PANEL_INSET;
    let available = (panel_width - 2. * RUN_PADDING).max(3.);
    let mut columns = row().grow(1.).min_h(0.).padding(RUN_PADDING);
    for (i, a) in ATTEMPTS.iter().enumerate() {
        if i > 0 {
            let divider = rune::el().w(1.);
            columns = columns.child(if winner.is_none() || winner == Some(i) {
                divider.fill(c(DIVIDER))
            } else {
                divider
            });
        }
        columns = columns.child(attempt(i, a, winner, available));
    }
    let mut body = panel()
        .grow(1.)
        .child(header)
        .child(prompt)
        .child(rune::el().h(1.).fill(hair()))
        .child(columns);
    if let Some(i) = winner {
        let undo = row()
            .key("undo")
            .px(8.)
            .h(26.)
            .center()
            .hover(hair())
            .on_press(reset)
            .child(label("Undo", 13., 0xa2_bc_ff));
        body = body.child(
            strip(10.)
                .key("toast")
                .absolute(
                    (panel_width - TOAST_WIDTH) * 0.5,
                    crate::ui::content_height(cx) - TOAST_HEIGHT - TOAST_BOTTOM,
                )
                .frame_motion(crate::ui::motion::SETTLE)
                .size(TOAST_WIDTH, TOAST_HEIGHT)
                .pl(15.)
                .pr(9.)
                .radius(8.)
                .border(1., c(0x3a_3a3a))
                .fill(c(ACTIVE))
                .shadow(16., 48., c(0).alpha(0.6))
                .child(dot(GREEN))
                .child(label(
                    &format!("Variant {} kept. 3 worktrees discarded.", ATTEMPTS[i].id),
                    13.,
                    WHITE,
                ))
                .child(undo),
        );
    }
    shell(
        cx.chrome_insets(),
        Page::Variants,
        row().grow(1.).child(body),
    )
}
#[cfg(test)]
mod tests {
    use crate::{
        test_support::{press, scene},
        Page,
    };
    #[test]
    fn undo_keeps_the_four_original_attempts() {
        let mut rt = scene(Page::Variants);
        press(&mut rt, "keep-C");
        assert_eq!(rt.state.variants.winner, Some(2));
        press(&mut rt, "undo");
        assert_eq!(rt.state.variants.winner, None);
        for _ in 0..45 {
            rt.frame(1. / 60.);
        }
        press(&mut rt, "keep-D");
        assert_eq!(rt.state.variants.winner, Some(3));
        press(&mut rt, "reset");
        assert_eq!(rt.state.variants.winner, None);
    }
}

use crate::{
    scenes::kraddie::PROFILES,
    ui::widgets::{
        box_el, button, c, dot, label, line, medium, mono, panel, small, space, switch, BAD, BODY,
        FG, GOOD, INSET, MUTED, SELECTED, SUB,
    },
    Page, State,
};
use rune::{col, el, row, Color, Cx, El, Tx};
use std::time::{Duration, SystemTime};
const RUN_DURATION: Duration = Duration::from_millis(2200);
const CARD: u32 = 0x1a_1a_1a;
const HIST_OK: u32 = 0x2c_6b_3f;
const HIST_BAD: u32 = 0x7a_1f_23;
const HIST_NONE: u32 = 0x2e_2e_2e;
const RUNS: [(&str, &str, &str, &str); 8] = [
    (
        "Nightly deps audit",
        "Every day at 03:00",
        "++++-+++++++",
        "03:04",
    ),
    (
        "Advisory watch",
        "On GitHub security advisory",
        "++....+.....",
        "4 days ago",
    ),
    (
        "Review every MR",
        "On merge request opened",
        "+++++++++-++",
        "2h ago",
    ),
    (
        "Pipeline triage",
        "On pipeline failed",
        "+-++........",
        "yesterday",
    ),
    (
        "Changelog keeper",
        "On merge to main",
        "++++++++....",
        "today",
    ),
    ("Release notes draft", "Manual", "............", "never"),
    (
        "Rounds",
        "After 2 h quiet, read only",
        "++++++......",
        "1h ago",
    ),
    (
        "Docs freshness",
        "Every Monday at 09:00",
        "+++-++......",
        "Monday",
    ),
];
#[derive(Default)]
pub(crate) struct Model {
    selected: Option<usize>,
    finish: Option<SystemTime>,
}
fn card(model: &Model, i: usize) -> El {
    let (name, trigger, runs, last) = RUNS[i];
    let profile = &PROFILES[i / 2];
    let mut history = row().center_y().gap(4.).mt(4.).h(20.);
    for status in runs.bytes() {
        history = history.child(box_el(
            8.,
            2.,
            match status {
                b'+' => HIST_OK,
                b'-' => HIST_BAD,
                _ => HIST_NONE,
            },
        ));
    }
    let enabled = i != 5;
    col()
        .key(name)
        .w(454.66666)
        .gap(6.)
        .padding(14.)
        .radius(10.)
        .fill(c(if model.selected == Some(i) {
            SELECTED
        } else {
            CARD
        }))
        .opacity(if enabled { 1. } else { 0.55 })
        .role("button")
        .label(name)
        .focusable(true)
        .on_press(move |s: &mut State| {
            s.automations.selected = Some(i);
            s.automations.finish = None;
        })
        .child(
            row()
                .gap(10.)
                .center_y()
                .child(
                    box_el(22., 6., profile.bg)
                        .center()
                        .child(box_el(8., 2., profile.ink)),
                )
                .child(medium(name))
                .child(space())
                .child(switch(enabled, true)),
        )
        .child(label(trigger, 13., SUB))
        .child(history.child(space()).child(label(last, 12., MUTED)))
}
fn close(s: &mut State) {
    s.automations.selected = None;
}
static DAILY: rune::Icon = rune::Icon::svg(
    "daily",
    r#"<svg viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.2"><circle cx="8" cy="8" r="5.5"/><path d="M8 5v3l2 1.5"/></svg>"#,
);
static EVENT: rune::Icon = rune::Icon::svg(
    "event",
    r#"<svg viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.2"><path d="M9 2 4 9h4l-1 5 5-7H8z"/></svg>"#,
);
static CLOSE: rune::Icon = rune::Icon::svg(
    "routine-close",
    r#"<svg viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.2"><path d="m4 4 8 8m0-8-8 8"/></svg>"#,
);
const INSTRUCTIONS:&str="Run cargo audit and cargo deny. For each advisory, open one merge request with the smallest bump that fixes it. If nothing changed, say so and stop.";
fn triggers() -> El {
    let trigger = |symbol: &'static rune::Icon, title: &'static str| {
        row()
            .h(38.)
            .px(11.)
            .gap(10.)
            .center_y()
            .radius(6.)
            .border(1., Color::WHITE.alpha(0.1))
            .child(rune::icon(symbol, 14.).color(c(MUTED)))
            .child(label(title, 14., FG))
    };
    col()
        .gap(6.)
        .child(small("Triggers"))
        .child(
            trigger(&DAILY, "Every day at 03:00")
                .child(space())
                .child(mono("0 3 * * *", 12., MUTED)),
        )
        .child(trigger(&EVENT, "GitHub security advisory on krad-ade"))
}
fn sheet(model: &Model, i: usize, cx: &mut Cx<State>) -> El {
    let content = col().padding(20.).gap(18.).child(triggers()).child(
        col().gap(6.).child(small("Instructions")).child(
            col()
                .h(118.)
                .radius(6.)
                .px(13.)
                .py(11.)
                .fill(c(INSET))
                .border(1., Color::WHITE.alpha(0.08))
                .child(label(INSTRUCTIONS, 14., BODY).wrap().w_full()),
        ),
    );
    let mut info = row().gap(24.);
    for (k, v) in [
        ("Harness", "Claude Code · Opus 5.5"),
        ("Permission mode", "Accept edits"),
        ("Works in", "New worktree"),
    ] {
        info = info.child(col().gap(4.).child(small(k)).child(label(v, 13., FG)));
    }
    col()
        .key("routine-sheet")
        .absolute(894., 8.)
        .size(522., 832.)
        .padding(1.)
        .transition(rune::Transition::offset(560., 0.))
        .transition_motion(crate::ui::motion::GLIDE, crate::ui::motion::GLIDE_EXIT)
        .radius(10.)
        .fill(c(0x1c_1c_1c))
        .border(1., Color::WHITE.alpha(0.1))
        .box_shadow(rune::Shadow {
            x: 0.,
            y: 16.,
            blur: 48.,
            spread: -6.,
            color: Color::BLACK.alpha(0.6),
            inset: false,
        })
        .child(
            row()
                .h(56.)
                .pl(20.)
                .pr(12.)
                .gap(10.)
                .center_y()
                .child(medium(RUNS[i].0))
                .child(small(PROFILES[i / 2].name))
                .child(space())
                .child(
                    row()
                        .key("close-routine")
                        .size(32., 32.)
                        .center()
                        .radius(6.)
                        .hover(Color::WHITE.alpha(0.06))
                        .label("Close")
                        .focusable(true)
                        .on_press(close)
                        .child(rune::icon(&CLOSE, 16.).color(c(SUB))),
                ),
        )
        .child(line())
        .child(content.child(info).child(run_history(model, cx)))
}
fn run_history(model: &Model, cx: &mut Cx<State>) -> El {
    let mut history = col().gap(2.).child(
        row()
            .center_y()
            .mb(4.)
            .child(small("Runs"))
            .child(space())
            .child(
                button("Run now", false)
                    .px(11.)
                    .h(28.)
                    .key("run-now")
                    .focusable(true)
                    .on_press(|s: &mut State, tx: &mut Tx| {
                        s.automations.finish = Some(tx.wall_time() + RUN_DURATION);
                    }),
            ),
    );
    if let Some(deadline) = model.finish {
        let pending = cx.wall_time() < deadline;
        if pending {
            cx.wake_at_wall_time(deadline);
        }
        history = history.child(history_row(
            if pending {
                "Running · manual"
            } else {
                "Manual · nothing to update"
            },
            "now",
            if pending { MUTED } else { GOOD },
        ));
    }
    for (t, at, color) in [
        ("Ran on schedule, no changes", "03:04", GOOD),
        ("Opened !414 tokio 1.48", "yesterday", GOOD),
        ("cargo deny failed to fetch", "Mon", BAD),
        ("Ran on schedule, no changes", "Sun", GOOD),
    ] {
        history = history.child(history_row(t, at, color));
    }
    history
}
fn history_row(t: &'static str, at: &'static str, ink: u32) -> El {
    row()
        .h(35.)
        .pt(1.)
        .child(
            el().absolute(0., 0.)
                .h(1.)
                .w_full()
                .fill(Color::WHITE.alpha(0.04)),
        )
        .center_y()
        .gap(10.)
        .child(dot(ink))
        .child(label(t, 13., BODY))
        .child(space())
        .child(mono(at, 12., MUTED))
}
pub(crate) fn view(s: &State, cx: &mut Cx<State>) -> El {
    let model = &s.automations;
    let mut body = panel().w_full().clip_rounded(10.).child(
        row()
            .h(56.)
            .px(20.)
            .gap(12.)
            .center_y()
            .child(medium("Automations"))
            .child(small("8 routines across 4 Kraddies"))
            .child(space())
            .child(button("New automation", true)),
    );
    let mut grid = col().mt(4.).px(20.).gap(10.);
    for start in (0..RUNS.len()).step_by(3) {
        let mut cards = row().gap(10.);
        for i in start..(start + 3).min(RUNS.len()) {
            cards = cards.child(card(model, i));
        }
        grid = grid.child(cards);
    }
    body = body.child(grid);
    if let Some(i) = model.selected {
        body = body
            .child(
                el().absolute(0., 0.)
                    .w_full()
                    .h_full()
                    .fill(Color::BLACK.alpha(103. / 255.))
                    .radius(10.)
                    .key("routine-scrim")
                    .transition(rune::Transition::opacity())
                    .transition_motion(crate::ui::motion::SETTLE, crate::ui::motion::SETTLE_EXIT)
                    .label("Close sheet")
                    .on_press(close),
            )
            .child(sheet(model, i, cx));
    }
    crate::scenes::chrome::shell(cx.chrome_insets(), Page::Automations, body)
}

#[test]
fn routine_sheet_resets_transient_run_on_selection() {
    use crate::test_support::{press, scene};
    let mut rt = scene(Page::Automations);
    press(&mut rt, "Advisory watch");
    assert_eq!(rt.state.automations.selected, Some(1));
    for _ in 0..30 {
        rt.frame(1. / 60.);
    }
    press(&mut rt, "run-now");
    assert!(rt.state.automations.finish.is_some());
    press(&mut rt, "close-routine");
    assert_eq!(rt.state.automations.selected, None);
    for _ in 0..30 {
        rt.frame(1. / 60.);
    }
    press(&mut rt, "Rounds");
    assert_eq!(rt.state.automations.selected, Some(6));
    assert!(rt.state.automations.finish.is_none());
}

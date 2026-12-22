mod details;
use crate::ui::widgets as parts;
use crate::{scenes::chrome::shell, Page, State};
use parts::{
    c, clipped_panel as panel, dot, font, hair, heading, label, mono, space, strip, BODY, DARK,
    FAINT, GOLD, GREEN, MUTED, RED, SUB, WHITE,
};
use rune::{col, el, row, Cx, El};

#[derive(Default)]
pub(crate) struct Model {
    request: usize,
    tab: usize,
    approved: bool,
    resolved: [bool; 2],
}

static APPROVED: rune::Icon = rune::Icon::svg(
    "review-approved",
    r#"<svg width="14" height="14" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.5"><path d="m3.5 8.5 3 3 6-7"/></svg>"#,
);
static BRANCH_ARROW: rune::Icon = rune::Icon::svg(
    "review-branch-arrow",
    r#"<svg width="12" height="12" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.2"><path d="m6 4 4 4-4 4"/></svg>"#,
);

const REQUESTS: [(&str, &str, &str, &str, u32); 6] = [
    ("Split runtime from UI", "!412", "jordi", "2h", GREEN),
    (
        "ACP v2 transport behind a flag",
        "!409",
        "bus worker",
        "5h",
        GOLD,
    ),
    ("Kraddie studio layers", "!405", "Iris", "1d", GREEN),
    ("Fix SSH reconnect backoff", "!401", "jordi", "2d", RED),
    ("Notes graph view", "!398", "Moss", "3d", GREEN),
    ("Toolchain picker for JDKs", "!392", "jordi", "4d", MUTED),
];
fn requests(m: &Model) -> El {
    let header = strip(8.)
        .h(52.)
        .pl(16.)
        .child(heading("Merge requests", 14.))
        .child(label("gitlab · krad/krad-ade", 13., MUTED));
    let mut list = col().px(8.).gap(2.).child(
        parts::selection(
            "request-selection",
            m.request,
            [8., 0.],
            [0., 66.],
            [304., 64.],
        )
        .radius(8.),
    );
    for (i, (title, id, author, when, color)) in REQUESTS.into_iter().enumerate() {
        let active = i == m.request;
        let first = strip(8.)
            .child(label(title, 14., if active { WHITE } else { SUB }))
            .child(space())
            .child(dot(color));
        let second = strip(8.)
            .child(mono(id, 12., MUTED))
            .child(label(author, 12., MUTED))
            .child(space())
            .child(label(when, 12., MUTED));
        let item = col()
            .key(id)
            .h(64.)
            .padding(10.)
            .gap(4.)
            .radius(8.)
            .on_press(move |s: &mut State| s.review.request = i)
            .child(first)
            .child(second);
        list = list.child(item);
    }
    panel().w(320.).child(header).child(list)
}
fn header(m: &Model) -> El {
    let meta = strip(8.)
        .child(mono("!412", 13., MUTED))
        .child(label("by jordi", 13., MUTED))
        .child(label("·", 13., FAINT))
        .child(mono("runtime-split", 13., SUB))
        .child(rune::icon(&BRANCH_ARROW, 12.).color(c(MUTED)))
        .child(mono("main", 13., SUB))
        .child(label("·", 13., FAINT))
        .child(label("14 commits", 13., MUTED));
    let title = col()
        .grow(1.)
        .gap(6.)
        .child(heading("Split runtime from UI", 16.))
        .child(meta);
    let mut approve = strip(6.)
        .key("approve")
        .px(15.)
        .h(32.)
        .radius(6.)
        .border(1., hair())
        .focusable(true)
        .on_press(|s: &mut State| s.review.approved = !s.review.approved);
    if m.approved {
        approve = approve.fill(c(0x14_36_1d)).child(
            rune::icon(&APPROVED, 14.)
                .color(c(GREEN))
                .key("approval-tick")
                .transition(rune::Transition::scale(0.7))
                .transition_motion(crate::ui::motion::POP, crate::ui::motion::INSTANT),
        );
    }
    let approve = approve.child(label(
        if m.approved { "Approved" } else { "Approve" },
        14.,
        WHITE,
    ));
    let merge = row()
        .center()
        .px(14.)
        .h(32.)
        .fill(c(0xed_e8_e4))
        .radius(6.)
        .child(heading("Merge", 14.).color(c(DARK)));
    row()
        .pt(18.)
        .px(24.)
        .gap(16.)
        .child(title)
        .child(approve)
        .child(merge)
}
fn tabs(m: &Model) -> El {
    let mut tabs = row()
        .pt(16.)
        .px(20.)
        .pb(12.)
        .gap(2.)
        .child(parts::selection(
            "tab-selection",
            m.tab,
            [20., 16.],
            [118., 0.],
            [116., 30.],
        ));
    for (i, (title, count)) in [
        ("Overview", "2"),
        ("Changes", "12"),
        ("Pipeline", ""),
        ("Commits", "14"),
    ]
    .into_iter()
    .enumerate()
    {
        let active = m.tab == i;
        let tab = row()
            .key(title)
            .size(116., 30.)
            .radius(6.)
            .center()
            .gap(6.)
            .on_press(move |s: &mut State| s.review.tab = i)
            .child(label(title, 13., if active { WHITE } else { SUB }))
            .child(label(count, 13., MUTED));
        tabs = tabs.child(tab);
    }
    tabs
}
fn overview(m: &Model) -> El {
    let stats = strip(24.)
        .child(
            strip(6.)
                .child(dot(GREEN))
                .child(label("Pipeline passed", 13., MUTED)),
        )
        .child(label(
            if m.approved {
                "2 of 2 approvals"
            } else {
                "1 of 2 approvals"
            },
            13.,
            MUTED,
        ))
        .child(label("2 open threads", 13., MUTED));
    let mut body = col()
        .w(768.)
        .px(24.)
        .py(20.)
        .gap(18.)
        .child(crate::features::review::description(concat!(
        "Moves session, chat and agent state into `krad-runtime`. The window becomes a client of the runtime: it ",
        "starts from a snapshot and follows events. Prepares the web client and cloud runners."
    )).h(45.))
        .child(stats);
    let threads = [
        (
            "I",
            0x33_30_4a,
            "Iris",
            "client.rs:33",
            concat!(
                "A client that falls behind by more than one page ",
                "should drop to a snapshot instead of replaying."
            ),
            "jordi: agreed, adding the threshold in this MR.",
        ),
        (
            "M",
            0x2b_3a_33,
            "Moss",
            "CHANGELOG.md",
            "The changelog entry still says GPUI window state.",
            "Resolved by 3f2c1a9",
        ),
    ];
    for (i, (initial, tint, who, file, content, reply)) in threads.into_iter().enumerate() {
        let shut = m.resolved[i];
        let toggle = row()
            .key(format!("resolve-{who}"))
            .h(26.)
            .px(8.)
            .center()
            .hover(hair())
            .radius(6.)
            .on_press(move |s: &mut State| s.review.resolved[i] = !s.review.resolved[i])
            .child(label(if shut { "Show" } else { "Resolve" }, 13., SUB));
        let header = strip(8.)
            .mt(14.)
            .child(
                row()
                    .center()
                    .size(20., 20.)
                    .fill(c(tint))
                    .radius(10.)
                    .child(heading(initial, 11.).font(font(11., 600.))),
            )
            .child(heading(who, 13.))
            .child(mono(file, 12., MUTED))
            .child(space())
            .child(toggle);
        let message = col()
            .key("message")
            .animated_height(if shut { 8. } else { 58. }, crate::ui::motion::FOLD)
            .opacity(if shut { 0. } else { 1. })
            .opacity_motion(rune::Curve::tween(0.14, rune::Easing::LINEAR))
            .clip_rounded(0.)
            .pl(28.)
            .pt(8.)
            .gap(10.)
            .child(label(content, 14., BODY))
            .child(label(reply, 13., MUTED));
        body = body.child(
            col()
                .key(who)
                .child(el().h(1.).fill(hair()))
                .child(header)
                .child(message),
        );
    }
    body
}
pub(crate) fn view(s: &State, cx: &mut Cx<State>) -> El {
    let m = &s.review;
    let face = match m.tab {
        1 => details::changes(),
        2 => details::pipeline(),
        3 => details::commits(),
        _ => overview(m),
    };
    let main = panel()
        .grow(1.)
        .min_w(0.)
        .child(header(m))
        .child(tabs(m))
        .child(el().h(1.).fill(hair()))
        .child(face);
    shell(
        cx.chrome_insets(),
        Page::Review,
        row().grow(1.).gap(8.).child(requests(m)).child(main),
    )
}
#[cfg(test)]
mod tests {
    use crate::{
        test_support::{press, scene},
        Page,
    };
    #[test]
    fn review_tabs_preserve_approvals_and_thread_visibility() {
        let mut rt = scene(Page::Review);
        press(&mut rt, "approve");
        press(&mut rt, "resolve-Iris");
        for title in ["Changes", "Pipeline", "Commits", "Overview"] {
            press(&mut rt, title);
        }
        assert_eq!(rt.state.review.resolved, [true, false]);
        assert!(rt.state.review.approved);
        press(&mut rt, "resolve-Iris");
        assert_eq!(rt.state.review.resolved, [false, false]);
    }
}

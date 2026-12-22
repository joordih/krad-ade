use crate::{
    scenes::chrome::shell,
    ui::widgets::{
        c, clipped_panel as panel, dot, hair, heading, label, mono, sized_button as button, space,
        strip, ACTIVE, CARD, DARK, FAINT, GOLD, GREEN, MARK, MUTED, RED, SUB, WHITE,
    },
    Page, State,
};
use rune::{col, row, Cx, El, ScrollSpec};

#[derive(Default)]
pub(crate) struct Model {
    pub(crate) closed: bool,
    filter: usize,
    dismissed: [bool; INBOX.len()],
}

struct Notice {
    category: usize,
    location: &'static str,
    age: &'static str,
    title: &'static str,
    detail: &'static str,
    actions: &'static [&'static str],
}
const CATEGORIES: [(&str, &str, u32); 5] = [
    ("All", "", WHITE),
    ("Allow", "Permission", GOLD),
    ("Asks", "Question", 0xa2_bc_ff),
    ("Errors", "Error", RED),
    ("Finished", "Finished", GREEN),
];
const INBOX: [Notice; 5] = [
    Notice {
        category: 1,
        location: "krad-ade / runtime-split",
        age: "40s",
        title: "bus worker wants to run a command",
        detail: "cargo test -p krad-runtime -- bus::",
        actions: &["Allow once", "Always", "Deny"],
    },
    Notice {
        category: 1,
        location: "atria / main",
        age: "2m",
        title: "Lead wants to edit 3 files outside the group",
        detail: "crates/atria-gpui/** crates/atria-rune/**",
        actions: &["Allow", "Open"],
    },
    Notice {
        category: 2,
        location: "krad-ade / ACP v2 transport",
        age: "3m",
        title: "Keep the v1 framing as a fallback?",
        detail: "Both pass the conformance suite. Dropping v1 removes 410 lines.",
        actions: &["Keep fallback", "Drop v1", "Open"],
    },
    Notice {
        category: 3,
        location: "build-01 · SSH",
        age: "12m",
        title: "Fix SSH reconnect stopped",
        detail: "Host unreachable after 3 retries. The worktree is intact.",
        actions: &["Retry", "Open"],
    },
    Notice {
        category: 4,
        location: "nervo / impact-graph",
        age: "20m",
        title: "Model picker redesign finished",
        detail: "7 files changed, tests pass. Ready for review.",
        actions: &["Review", "Mark seen"],
    },
];
fn card(id: usize, n: &Notice) -> El {
    let (_, kind, ink) = CATEGORIES[n.category];
    let header = strip(8.)
        .child(dot(ink))
        .child(label(kind, 13., SUB))
        .child(label("·", 13., FAINT))
        .child(label(n.location, 13., MUTED))
        .child(space())
        .child(mono(n.age, 12., MUTED));
    let detail = if n.category == 1 {
        col()
            .fill(c(DARK))
            .border(1., hair())
            .radius(6.)
            .px(11.)
            .py(9.)
            .child(mono(n.detail, 12.5, WHITE))
    } else {
        label(n.detail, 14., SUB).wrap()
    };
    let mut actions = row().gap(6.);
    for (i, &action) in n.actions.iter().enumerate() {
        actions = actions.child(
            button(action, 28., 10., i == 0)
                .key(action)
                .focusable(true)
                .on_press(move |s: &mut State| s.attention.dismissed[id] = true),
        );
    }
    col()
        .key(n.location)
        .frame_motion(crate::ui::motion::REFLOW)
        .px(12.)
        .pt(12.)
        .pb(14.)
        .mb(2.)
        .radius(8.)
        .gap(8.)
        .fill(c(if id == 0 { 0x1f_1f_1f } else { CARD }))
        .child(header)
        .child(heading(n.title, 14.))
        .child(detail)
        .child(actions)
}
fn inbox(m: &Model) -> El {
    let mut feed = col()
        .key("inbox")
        .grow(1.)
        .min_h(0.)
        .px(8.)
        .scroll(ScrollSpec::default());
    let mut count = 0;
    for (i, item) in INBOX.iter().enumerate() {
        if !m.dismissed[i] && (m.filter == 0 || m.filter == item.category) {
            feed = feed.child(card(i, item));
            count += 1;
        }
    }
    if count == 0 {
        feed = feed.child(row().center().py(40.).child(label(
            "Nothing is waiting for you.",
            14.,
            MUTED,
        )));
    }
    feed = feed.child(label("Earlier today", 13., MUTED).ml(12.).mt(16.).mb(6.));
    for (title, time) in [
        ("Pipeline passed on !412 Split runtime from UI", "11:02"),
        (
            "Bolt finished Nightly deps audit, nothing to update",
            "03:04",
        ),
        ("Variant B won Model picker redesign", "yesterday"),
        ("Worktree wt/rs-docs removed", "yesterday"),
    ] {
        feed = feed.child(
            strip(10.)
                .h(30.)
                .px(12.)
                .child(dot(MARK))
                .child(label(title, 13., SUB).shrink().min_w(0.))
                .child(space())
                .child(mono(time, 12., MUTED)),
        );
    }
    let header = strip(10.)
        .h(52.)
        .pl(16.)
        .pr(12.)
        .child(heading("Attention", 14.))
        .child(mono(&count.to_string(), 13., MUTED))
        .child(space())
        .child(label("Quiet hours", 13., SUB).px(8.))
        .child(
            row()
                .key("close")
                .size(32., 32.)
                .center()
                .hover(hair())
                .radius(6.)
                .label("Close inbox")
                .on_press(|s: &mut State| s.attention.closed = true)
                .child(crate::ui::tokens::close_icon(16., SUB)),
        );
    let mut tabs = row()
        .px(12.)
        .pb(10.)
        .gap(2.)
        .child(crate::ui::widgets::selection(
            "filter-selection",
            m.filter,
            [12., 0.],
            [82., 0.],
            [80., 28.],
        ));
    for (i, (name, _, _)) in CATEGORIES.iter().enumerate() {
        let active = i == m.filter;
        tabs = tabs.child(
            row()
                .key(*name)
                .center()
                .size(80., 28.)
                .radius(6.)
                .on_press(move |s: &mut State| s.attention.filter = i)
                .child(label(name, 13., if active { WHITE } else { SUB })),
        );
    }
    panel()
        .key("attention")
        .w(if m.closed { 0. } else { 440. })
        .frame_motion(crate::ui::motion::GLIDE)
        .child(col().w(440.).h_full().child(header).child(tabs).child(feed))
}
pub(crate) fn view(s: &State, cx: &mut Cx<State>) -> El {
    let header = strip(8.)
        .h(52.)
        .px(16.)
        .child(
            row()
                .center()
                .size(18., 18.)
                .radius(4.)
                .fill(c(MARK))
                .child(heading("K", 11.)),
        )
        .child(label("krad-ade", 14., MUTED))
        .child(label("/", 14., FAINT))
        .child(heading("ACP v2 transport", 14.));
    let prompt = "Implement the ACP v2 framing behind a feature flag, keep v1 working.";
    let answer = concat!(
        "The v2 transport is in and both framings pass the conformance suite. ",
        "One decision is yours before I remove the old path."
    );
    let conversation = col()
        .w(620.)
        .grow(1.)
        .gap(16.)
        .py(12.)
        .px(24.)
        .child(
            row().child(space()).child(
                col()
                    .w(468.)
                    .fill(c(ACTIVE))
                    .radius(10.)
                    .px(14.)
                    .py(10.)
                    .child(label(prompt, 14., WHITE).wrap()),
            ),
        )
        .child(label(answer, 14., WHITE).wrap())
        .child(label("Waiting for your answer in the inbox", 13., MUTED));
    let composer = col()
        .w(644.)
        .h(96.)
        .mb(12.)
        .radius(10.)
        .fill(c(ACTIVE))
        .border(1., hair())
        .px(17.)
        .py(15.)
        .child(label(
            "Ask anything, / for commands, @ for context...",
            14.,
            MUTED,
        ));
    let chat = panel().grow(1.).min_w(0.).child(header).child(
        col()
            .grow(1.)
            .items_center()
            .child(conversation)
            .child(composer),
    );
    shell(
        cx.chrome_insets(),
        Page::Attention,
        row()
            .grow(1.)
            .gap(8.)
            .child(chat)
            .child(inbox(&s.attention)),
    )
}
#[cfg(test)]
mod tests {
    use crate::{
        test_support::{press, scene},
        Page,
    };

    #[test]
    fn filtering_and_resolving_preserves_the_other_requests() {
        let mut rt = scene(Page::Attention);
        press(&mut rt, "Asks");
        assert!(rt.find("Allow once").is_none());
        for _ in 0..45 {
            rt.frame(1. / 60.);
        }
        press(&mut rt, "Keep fallback");
        assert!(rt.find("Keep fallback").is_none());
        press(&mut rt, "All");
        assert!(rt.find("Allow once").is_some());
        assert!(rt.find("Keep fallback").is_none());
        press(&mut rt, "close");
        assert!(rt.state.attention.closed);
    }
}

use crate::ui::widgets;
use crate::{Page, State};
use rune::Easing;
use rune::{col, el, row, Cx, El};
use widgets::{
    box_el, button, c, dot, font, index, label, line, medium, mono, panel, small, space, switch,
    BODY, FG, GOOD, INSET, MUTED, SELECTED, SETTLE, SUB, WARNING,
};
pub(crate) struct Profile {
    pub(crate) name: &'static str,
    pub(crate) bg: u32,
    pub(crate) ink: u32,
    status: &'static str,
    indicator: u32,
    mood: &'static str,
}
pub(crate) const PROFILES: [Profile; 4] = [
    Profile {
        name: "Bolt",
        bg: 0x14_36_1d,
        ink: GOOD,
        status: "Idle · next run 03:00",
        indicator: 0x3a_3a_3a,
        mood: "Content. Nothing to update since Tuesday.",
    },
    Profile {
        name: "Iris",
        bg: 0x02_19_45,
        ink: 0xa2_bc_ff,
        status: "Reviewing !412",
        indicator: 0x3b_5c_f6,
        mood: "Focused on a long review.",
    },
    Profile {
        name: "Moss",
        bg: 0x4b_40_25,
        ink: WARNING,
        status: "Waiting for permission",
        indicator: WARNING,
        mood: "Wants to push a changelog.",
    },
    Profile {
        name: "Wren",
        bg: 0x4a_1d_35,
        ink: 0xf7_99_c6,
        status: "Rounds in 40 min",
        indicator: 0x3a_3a_3a,
        mood: "Resting after a quiet spell.",
    },
];
#[derive(Default)]
pub(crate) struct Model {
    profile: usize,
    tab: usize,
    metric: usize,
    forgotten: [bool; 4],
    paused: [bool; 3],
}
fn sidebar(m: &Model) -> El {
    let mut list = col().gap(2.).child(
        el().key("profile-highlight")
            .w_full()
            .h(52.)
            .radius(8.)
            .fill(c(SELECTED))
            .absolute(0., 54. * f32::from(index(m.profile)))
            .frame_motion(crate::ui::motion::SNAP),
    );
    for (i, p) in PROFILES.iter().enumerate() {
        list = list.child(
            row()
                .h(52.)
                .center_y()
                .gap(10.)
                .px(10.)
                .key(p.name)
                .focusable(true)
                .on_press(move |s: &mut State| s.kraddie.profile = i)
                .child(box_el(32., 8., p.bg).center().child(box_el(12., 3., p.ink)))
                .child(
                    col()
                        .grow(1.)
                        .child(label(p.name, 14., if i == m.profile { FG } else { SUB }))
                        .child(label(p.status, 12., MUTED)),
                )
                .child(dot(p.indicator)),
        );
    }
    panel()
        .w(260.)
        .padding(8.)
        .child(
            row()
                .h(36.)
                .px(8.)
                .center_y()
                .child(medium("Kraddies"))
                .child(space())
                .child(row().size(28., 28.).center().child(label("+", 18., SUB))),
        )
        .child(list)
}
fn hero(p: &Profile) -> El {
    const PIXELS: [&str; 12] = [
        "....XXXX....",
        "..XXXXXXXX..",
        ".XXXXXXXXXX.",
        ".XX.XXXX.XX.",
        ".XX.XXXX.XX.",
        ".XXXXXXXXXX.",
        ".XXXX..XXXX.",
        "..XXXXXXXX..",
        "...XXXXXX...",
        "..XX.XX.XX..",
        "..X..XX..X..",
        "............",
    ];
    let sprite = widgets::pixel_art(12, 144., |x, y| {
        (PIXELS[usize::from(y)].as_bytes()[usize::from(x)] == b'X').then_some(p.ink)
    });
    row()
        .h(220.)
        .gradient(c(0x1a_1a_1a), c(0x0016_1616))
        .px(40.)
        .center_y()
        .gap(32.)
        .child(sprite.sequence(crate::ui::motion::bob()))
        .child(
            col()
                .gap(8.)
                .child(label(p.name, 20., FG).font(font(20., 600.)))
                .child(label(p.mood, 14., SUB))
                .child(
                    row()
                        .gap(16.)
                        .mt(4.)
                        .child(small("Claude Code · Opus 5.5 · high"))
                        .child(small("Reads memory of Iris")),
                )
                .child(
                    row()
                        .gap(6.)
                        .mt(8.)
                        .child(
                            button("New chat", true)
                                .on_press(|s: &mut State| s.open(Page::NewChat)),
                        )
                        .child(button("Studio", false))
                        .child(button("Run Rounds now", false)),
                ),
        )
}
fn trail_color(i: u16, metric: u16) -> u32 {
    let value = (f64::from(i) * 12.9898 + f64::from(metric) * 78.233).sin() * 43758.5453;
    let seed = value - value.floor();
    if i > 175 || seed < 0.35 {
        0x1f_1f_1f
    } else if seed < 0.6 {
        0x22_39_2a
    } else if seed < 0.8 {
        0x2c_6b_3f
    } else if seed < 0.93 {
        0x49_c9_70
    } else {
        0x96_e3_a6
    }
}
fn trail(m: &Model) -> El {
    let mut filter = row().gap(2.).padding(2.).radius(6.).fill(c(INSET)).child(
        el().key("metric-highlight")
            .size(64., 24.)
            .radius(4.)
            .fill(c(0x2e_2e_2e))
            .absolute(2. + 66. * f32::from(index(m.metric)), 2.)
            .frame_motion(crate::ui::motion::SNAP),
    );
    for (i, name) in ["Runs", "Lines", "Tokens", "Cost"].into_iter().enumerate() {
        filter = filter.child(
            row()
                .key(name)
                .size(64., 24.)
                .center()
                .focusable(true)
                .on_press(move |s: &mut State| s.kraddie.metric = i)
                .child(label(name, 12., if m.metric == i { FG } else { MUTED })),
        );
    }
    let mut graph = row().gap(3.).mt(12.);
    for week in 0..26 {
        let mut days = col().gap(3.);
        for day in 0..7 {
            days = days.child(
                box_el(12., 3., trail_color(week * 7 + day, index(m.metric))).motion(SETTLE),
            );
        }
        graph = graph.child(days);
    }
    let mut facts = row().mt(24.).gap(24.);
    for (topic, value, detail) in [
        ("Day so far", mono("4 runs", 20., FG), "1,204 lines · $3.12"),
        (
            "On the horizon",
            label("Nightly deps audit at 03:00", 14., BODY),
            "Rounds after 2 h quiet",
        ),
        (
            "Fresh from today",
            label("Bumped tokio to 1.48", 14., BODY),
            "MR !414 opened",
        ),
    ] {
        facts = facts.child(
            col()
                .w(1028. / 3.)
                .child(small(topic).mb(6.))
                .child(value)
                .child(label(detail, 13., SUB)),
        );
    }
    col()
        .child(
            row()
                .h(28.)
                .center_y()
                .gap(12.)
                .child(medium("Trail"))
                .child(small("last six months"))
                .child(space())
                .child(filter),
        )
        .child(graph)
        .child(facts)
}
fn compass() -> El {
    const PREFIX: &str = "Before opening a merge request run ";
    const COMMAND: &str = "cargo deny check";
    let instruction =
        format!("{PREFIX}{COMMAND} and the headless snapshots. Write the changelog line yourself.");
    col().w(640.).gap(10.)
        .child(label("Compass",16.,FG).font(font(16.,600.).lh(22.)))
        .child(label("You keep krad-ade's dependencies healthy. Prefer the smallest bump that fixes the advisory. Never touch the GPUI pin without asking.",14.,BODY).font(font(14.,400.).lh(22.)).wrap().w_full())
        .child(rune::text(instruction).color(c(SUB)).font(font(14.,400.).lh(22.5))
            .spans([rune::Span::new(PREFIX.len(),PREFIX.len()+COMMAND.len()).mono().size(13.).color(c(0xc3_d4_fd))])
            .wrap().w_full())
        .child(small("compass.md · edited 3 days ago").font(font(13.,400.).lh(22.)))
}
static FORGET: rune::Icon = rune::Icon::svg(
    "kraddie-forget",
    r#"<svg width="14" height="14" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.2"><path d="m4 4 8 8m0-8-8 8"/></svg>"#,
);
fn keepsakes(m: &Model) -> El {
    let mut keeps = col().w(640.);
    for (i, t) in [
        "GPUI is pinned to a fork, never bump it.",
        "cargo-deny allows the MPL licence for webrender.",
        "Jordi wants one MR per advisory.",
        "Release builds need the macOS 13 SDK.",
    ]
    .into_iter()
    .enumerate()
    {
        let visible = !m.forgotten[i];
        let entry = col()
            .key(t)
            .animated_height(if visible { 49. } else { 0. }, crate::ui::motion::GLIDE)
            .clip_rounded(0.)
            .opacity(if visible { 1. } else { 0. })
            .opacity_motion(rune::Curve::tween(0.09, Easing::LINEAR))
            .child(
                row()
                    .h(48.)
                    .center_y()
                    .gap(12.)
                    .child(label(t, 14., BODY))
                    .child(space())
                    .child(label(
                        if i == 2 {
                            "you"
                        } else {
                            "krad kraddie remember"
                        },
                        12.,
                        MUTED,
                    ))
                    .child(
                        row()
                            .size(28., 28.)
                            .center()
                            .key(format!("forget-{i}"))
                            .label("Forget")
                            .radius(6.)
                            .hover_fill(rune::Color::srgba(0xffff_ff0f))
                            .focusable(visible)
                            .on_press(move |s: &mut State| s.kraddie.forgotten[i] = true)
                            .child(rune::icon(&FORGET, 14.).color(c(SUB))),
                    ),
            )
            .child(el().h(1.).fill(rune::Color::srgba(0xffff_ff0f)));
        keeps = keeps.child(entry);
    }
    keeps
}
fn routines(m: &Model) -> El {
    let mut list = col().w(720.);
    for (i, (name, when, last)) in [
        (
            "Nightly deps audit",
            "Every day at 03:00",
            "Ran 03:04, no changes",
        ),
        (
            "Advisory watch",
            "On GitHub security advisory",
            "Last fired 4 days ago",
        ),
        (
            "Release notes draft",
            "Manual · krad automation run",
            "Never run",
        ),
    ]
    .into_iter()
    .enumerate()
    {
        list = list
            .child(
                row()
                    .h(64.)
                    .center_y()
                    .gap(14.)
                    .child(
                        col()
                            .grow(1.)
                            .child(label(name, 14., FG))
                            .child(small(when)),
                    )
                    .child(label(last, 13., SUB))
                    .child(
                        switch(!m.paused[i], false)
                            .key(name)
                            .role("switch")
                            .checked(!m.paused[i])
                            .label("Active")
                            .focusable(true)
                            .on_press(move |s: &mut State| s.kraddie.paused[i] ^= true),
                    ),
            )
            .child(line());
    }
    list
}
fn chats() -> El {
    let mut list = col().w(720.);
    for (t, when) in [
        ("Why did cargo-deny flag ring?", "today"),
        ("Plan the tokio 1.48 bump", "yesterday"),
        ("Draft MR !414 description", "2 days ago"),
        ("Check licences for the web client", "last week"),
    ] {
        list = list
            .child(
                row()
                    .h(40.)
                    .center_y()
                    .child(label(t, 14., FG))
                    .child(space())
                    .child(small(when)),
            )
            .child(line());
    }
    list
}
pub(crate) fn view(s: &State, cx: &mut Cx<State>) -> El {
    let m = &s.kraddie;
    let mut tabs = row().px(40.).gap(2.).mb(12.).child(
        el().key("profile-tab")
            .size(112., 30.)
            .radius(6.)
            .fill(c(SELECTED))
            .absolute(40. + 114. * f32::from(index(m.tab)), 0.)
            .frame_motion(crate::ui::motion::SNAP),
    );
    for (i, name) in [
        "At a glance",
        "Compass",
        "Keepsakes",
        "Automations",
        "Chats",
    ]
    .into_iter()
    .enumerate()
    {
        tabs = tabs.child(
            row()
                .key(name)
                .size(112., 30.)
                .center()
                .focusable(true)
                .on_press(move |s: &mut State| s.kraddie.tab = i)
                .child(label(name, 13., if i == m.tab { FG } else { SUB })),
        );
    }
    let content = match m.tab {
        0 => trail(m),
        1 => compass(),
        2 => keepsakes(m),
        3 => routines(m),
        _ => chats(),
    };
    crate::scenes::chrome::shell(
        cx.chrome_insets(),
        Page::Kraddie,
        row().h_full().w_full().gap(8.).child(sidebar(m)).child(
            panel()
                .grow(1.)
                .child(hero(&PROFILES[m.profile]))
                .child(tabs)
                .child(line())
                .child(crate::ui::motion::profile_tab(
                    col()
                        .key(format!("profile-content-{}", m.tab))
                        .px(40.)
                        .py(20.)
                        .child(content),
                )),
        ),
    )
}

#[test]
fn profile_tabs_preserve_metric() {
    use crate::test_support::{press, scene};
    let mut rt = scene(Page::Kraddie);
    press(&mut rt, "Iris");
    press(&mut rt, "Cost");
    press(&mut rt, "Keepsakes");
    assert_eq!(rt.state.kraddie.tab, 2);
    press(&mut rt, "At a glance");
    assert_eq!(rt.state.kraddie.metric, 3);
    assert_eq!(rt.state.kraddie.profile, 1);
}

#[test]
fn forgetting_a_keepsake_collapses_only_its_row() {
    use crate::test_support::{press, scene};
    let mut rt = scene(Page::Kraddie);
    press(&mut rt, "Keepsakes");
    let next = |rt: &rune::Runtime<State>| {
        crate::test_support::relative_top(rt, "forget-1", "profile-content-2")
    };
    let before = next(&rt);
    press(&mut rt, "forget-0");
    for _ in 0..40 {
        rt.frame(1. / 60.);
    }
    assert_eq!(rt.state.kraddie.forgotten, [true, false, false, false]);
    assert!((before - next(&rt) - 49.).abs() < 1.);
}

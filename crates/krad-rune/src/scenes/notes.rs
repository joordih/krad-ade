use crate::{
    ui::widgets::{
        c, dot, font, index, label, line, mono, panel, small, space, BODY, FG, INSET, MUTED,
        SELECTED, SUB,
    },
    Page, State,
};
use rune::{col, el, row, tok::Family, Color, Cx, El};
const TREE: [&str; 11] = [
    "architecture",
    "Agents bus",
    "Event bus",
    "Runtime and clients",
    "Snapshots and seq",
    "guides",
    "Adding a harness",
    "Language manifests",
    "decisions",
    "0007 Rune over GPUI",
    "attachments",
];
const INTRO:&str="The runtime owns the live state of the app without a window: environments, sessions, chats, terminals, agents and attention. A client starts from a snapshot and follows events, each numbered by its seq.";
const FALLBACK:&str="A client that misses more than one page of events drops to a fresh snapshot instead of replaying them. See [[Event bus]] for the backpressure that keeps this rare.";
const CODE: &str = "client.follow(from: Seq)\n-> events_after(from)\n-> apply in batches of 32";
const QUOTE:&str="The web client and cloud runners speak the same protocol, so nothing here depends on a window.";
const PILL: u32 = 0x2e_2e_2e;
#[derive(Default)]
pub(crate) struct Model {
    selected: Option<usize>,
    edit: bool,
    inspector: usize,
}
fn vault(selected: usize) -> El {
    let mut list = col().mt(1.).child(
        el().key("note-highlight")
            .absolute(0., 28. * f32::from(index(selected)))
            .w_full()
            .h(28.)
            .radius(6.)
            .fill(c(SELECTED))
            .frame_motion(crate::ui::motion::INSTANT),
    );
    for (i, title) in TREE.into_iter().enumerate() {
        let folder = matches!(i, 0 | 5 | 8 | 10);
        let mut item = row().key(title).h(28.).center_y().gap(8.).pr(8.);
        item = if folder {
            item.pl(8.).child(small("▸")).child(label(title, 13., BODY))
        } else {
            item.pl(32.)
                .focusable(true)
                .on_press(move |s: &mut State| s.notes.selected = Some(i))
                .child(label(title, 13., if i == selected { FG } else { SUB }))
                .child(space())
        };
        if matches!(i, 1..=3 | 7) {
            item = item.child(dot(MUTED));
        }
        list = list.child(item);
    }
    panel()
        .w(250.)
        .padding(8.)
        .child(
            row()
                .h(32.)
                .px(8.)
                .center_y()
                .child(label("Vault", 13., SUB))
                .child(space())
                .child(mono("docs/notes", 12., MUTED)),
        )
        .child(list)
}
fn header(selected: usize, edit: bool) -> El {
    let mut toggle = row().padding(2.).radius(7.).fill(c(INSET)).child(
        el().key("note-mode")
            .absolute(if edit { 74. } else { 2. }, 2.)
            .size(72., 26.)
            .radius(5.)
            .fill(c(PILL))
            .frame_motion(crate::ui::motion::SNAP),
    );
    for (t, mode) in [("Read", false), ("Edit", true)] {
        toggle = toggle.child(
            row()
                .key(t)
                .center()
                .size(72., 26.)
                .focusable(true)
                .on_press(move |s: &mut State| s.notes.edit = mode)
                .child(label(t, 13., if edit == mode { FG } else { MUTED })),
        );
    }
    row()
        .pl(20.)
        .pr(12.)
        .h(48.)
        .gap(8.)
        .center_y()
        .child(small("architecture /"))
        .child(label(TREE[selected], 13., FG))
        .child(space())
        .child(toggle)
}
fn paragraph(t: &'static str, ink: u32) -> El {
    label(t, 14., ink)
        .spans(
            ["snapshot", "events", "[[Event bus]]"]
                .into_iter()
                .filter(|term| *term == "[[Event bus]]" || t == INTRO)
                .filter_map(|term| {
                    t.find(term)
                        .map(|pos| rune::Span::new(pos, pos + term.len()).color(c(0xc3_d4_fd)))
                })
                .collect::<Vec<_>>(),
        )
        .font(font(14., 400.).lh(24.))
        .wrap()
        .w_full()
}
fn read() -> El {
    col()
        .w(640.)
        .mt(12.)
        .gap(14.)
        .child(label(TREE[3], 24., FG).font(font(24., 600.).lh(32.)))
        .child(
            row()
                .gap(10.)
                .child(small("Written by Claude Code · Opus 5.5"))
                .child(small("·"))
                .child(small("from 6 sources"))
                .child(small("·"))
                .child(small("checked against main 2h ago")),
        )
        .child(paragraph(INTRO, BODY))
        .child(
            label("Falling behind", 16., FG)
                .font(font(16., 600.).lh(24.))
                .mt(6.),
        )
        .child(paragraph(FALLBACK, BODY))
        .child(
            col()
                .px(15.)
                .py(13.)
                .fill(c(INSET))
                .border(1., Color::WHITE.alpha(0.08))
                .radius(8.)
                .child(
                    mono(CODE, 13., SUB)
                        .offset(0., crate::ui::text_scale::code_block_offset())
                        .font(
                            font(13., 400.)
                                .family(Family::Named("IBM Plex Mono"))
                                .lh(21.),
                        )
                        .wrap()
                        .w_full(),
                ),
        )
        .child(
            row()
                .gap(12.)
                .child(el().w(1.).fill(Color::WHITE.alpha(0.2)))
                .child(paragraph(QUOTE, SUB).w(627.)),
        )
}
fn edit() -> El {
    const MARKDOWN:&str="The runtime owns the live state of the app without a window: environments, sessions, chats, terminals, agents and attention. A client starts from a **snapshot** and follows **events**, each numbered by its seq.";
    let mut doc = col().mt(12.).w(680.).gap(22.);
    for (t, ink) in [
        ("# Runtime and clients", 0xfe_d6_bd),
        (MARKDOWN, SUB),
        ("## Falling behind", 0xfe_d6_bd),
        (FALLBACK, SUB),
    ] {
        let spans = [
            ("**snapshot**", FG),
            ("**events**", FG),
            ("[[Event bus]]", 0xcf_df_fd),
        ]
        .into_iter()
        .filter_map(|(term, ink)| {
            t.find(term)
                .map(|pos| rune::Span::new(pos, pos + term.len()).color(c(ink)))
        })
        .collect::<Vec<_>>();
        doc = doc.child(
            mono(t, 13., ink)
                .spans(spans)
                .font(
                    font(13., 400.)
                        .family(Family::Named("IBM Plex Mono"))
                        .lh(22.),
                )
                .wrap()
                .w_full(),
        );
    }
    doc
}
fn backlinks() -> El {
    let mut result = col().px(14.);
    for (title, context) in [
        (
            "Event bus",
            "Clients read it through events_after, see Runtime and clients.",
        ),
        (
            "Web client",
            "Pairs once, then behaves like any client of the runtime.",
        ),
        (
            "0007 Rune over GPUI",
            "The window stops owning state before the port.",
        ),
    ] {
        result = result
            .child(
                col()
                    .py(10.)
                    .px(6.)
                    .gap(2.)
                    .child(label(title, 13., FG).font(font(13., 500.)))
                    .child(
                        label(context, 12.5, MUTED)
                            .font(font(12.5, 400.).lh(18.))
                            .wrap()
                            .w_full(),
                    ),
            )
            .child(line());
    }
    result
}
fn outline() -> El {
    let mut result = col().px(14.);
    for (i, title) in [TREE[3], "Falling behind", "Pairing", "Seq and snapshots"]
        .into_iter()
        .enumerate()
    {
        result = result.child(
            row()
                .h(28.)
                .center_y()
                .pl(if i == 0 { 6. } else { 20. })
                .child(label(title, 13., SUB)),
        );
    }
    result = result.child(label("Sources", 12.5, MUTED).mt(14.));
    for t in [
        "crates/krad-runtime/src/client.rs",
        "crates/krad-runtime/src/events.rs",
        "API.md",
        "CONTEXT.md",
    ] {
        result = result.child(row().h(24.).center_y().child(mono(t, 12., SUB)));
    }
    result
}
use crate::ui::graph;
fn graph(reduced: bool) -> El {
    let names = [
        TREE[3],
        TREE[2],
        TREE[1],
        "Snapshots",
        "Web client",
        "Cloud runner",
        "Backpressure",
        "krad CLI",
    ];
    let mut chart = graph::panel()
        .role("img")
        .label("Graph of notes linked to Runtime and clients");
    for (src, dst) in [(0, 1), (0, 2), (0, 3), (0, 4), (0, 5), (1, 6), (2, 7)] {
        chart = chart.child(graph::edge(src, dst));
    }
    for (slot, name) in names.into_iter().enumerate() {
        chart = chart.child(
            graph::node(slot, reduced)
                .key(name)
                .child(label(name, 11., SUB)),
        );
    }
    chart
}
fn inspector(active: usize, reduced: bool) -> El {
    let mut tabs = graph::tabs(active);
    for (i, name) in ["Backlinks", "Outline", "Graph"].into_iter().enumerate() {
        tabs = tabs.child(
            row()
                .key(name)
                .size(98., 28.)
                .center()
                .focusable(true)
                .on_press(move |s: &mut State| s.notes.inspector = i)
                .child(label(name, 13., if active == i { FG } else { SUB })),
        );
    }
    panel().w(320.).child(tabs).child(match active {
        0 => backlinks(),
        1 => outline(),
        _ => graph(reduced),
    })
}
pub(crate) fn view(s: &State, cx: &mut Cx<State>) -> El {
    let m = &s.notes;
    let selected = m.selected.unwrap_or(3);
    let document = panel().grow(1.).child(header(selected, m.edit)).child(
        col()
            .items_center()
            .child(if m.edit { edit() } else { read() }),
    );
    crate::scenes::chrome::shell(
        cx.chrome_insets(),
        Page::Notes,
        row()
            .gap(8.)
            .w_full()
            .h_full()
            .child(vault(selected))
            .child(document)
            .child(inspector(m.inspector, cx.is_reduced_motion())),
    )
}

#[test]
fn note_mode_and_inspector_change_independently() {
    use crate::test_support::{press, scene};
    let mut rt = scene(Page::Notes);
    press(&mut rt, "Event bus");
    press(&mut rt, "Edit");
    press(&mut rt, "Graph");
    assert_eq!(rt.state.notes.selected, Some(2));
    assert!(rt.state.notes.edit);
    assert_eq!(rt.state.notes.inspector, 2);
    press(&mut rt, "Read");
    assert!(!rt.state.notes.edit);
}

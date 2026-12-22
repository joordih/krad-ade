use crate::{
    scenes::chrome::shell,
    ui::widgets::{
        c, clipped_panel as panel, dot, font, hair, heading, label, mono, sized_button as button,
        space, strip, ACTIVE, BODY, FAINT, GOLD, GREEN, MUTED, RED, SUB, WHITE,
    },
    Page, State,
};
use rune::{col, el, icon, row, Color, Cx, El, Icon};

#[derive(Default)]
pub(crate) struct Model {
    folded: [bool; NODES.len()],
    tab: usize,
    collapsed: bool,
    diagnostic: bool,
}
static BRANCH: Icon = Icon::svg(
    "editor-branch",
    r#"<svg viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.2"><circle cx="5" cy="4" r="1.5"/><circle cx="5" cy="12" r="1.5"/><circle cx="11" cy="6" r="1.5"/><path d="M5 5.5v5M11 7.5c0 2-2 2.5-6 3"/></svg>"#,
);
static CHEVRON: Icon = Icon::svg(
    "editor-chevron",
    r#"<svg viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.2"><path d="m6 4 4 4-4 4"/></svg>"#,
);
const TABS: [&str; 3] = ["bus.rs", "session.rs", "client.rs"];
const NODES: [(&str, u8, bool, &str); 13] = [
    ("crates", 0, true, ""),
    ("krad-runtime", 1, true, ""),
    ("src", 2, true, ""),
    ("bus.rs", 3, false, "A"),
    ("session.rs", 3, false, "M"),
    ("client.rs", 3, false, "M"),
    ("lib.rs", 3, false, ""),
    ("krad-ui", 1, true, ""),
    ("src", 2, true, ""),
    ("sidebar.rs", 3, false, "M"),
    ("theme.rs", 3, false, ""),
    ("Cargo.toml", 0, false, ""),
    ("CONTEXT.md", 0, false, ""),
];
fn tree(m: &Model) -> El {
    let header = strip(8.)
        .h(32.)
        .px(8.)
        .child(icon(&BRANCH, 14.).color(c(SUB)))
        .child(mono("runtime-split", 12.5, SUB))
        .child(space())
        .child(
            strip(7.)
                .child(mono("+412", 12., GREEN))
                .child(mono("−188", 12., RED)),
        );
    let mut list = panel().w(250.).padding(8.).child(header);
    let mut hidden_below = None;
    for (i, (name, depth, dir, mark)) in NODES.into_iter().enumerate() {
        if hidden_below.is_some_and(|parent| depth > parent) {
            continue;
        }
        hidden_below = (dir && m.folded[i]).then_some(depth);
        let active = name == TABS[m.tab];
        let mut item = strip(6.)
            .key(format!("tree-{i}"))
            .h(28.)
            .frame_motion(crate::ui::motion::FOLD)
            .radius(6.)
            .pl(8. + 14. * f32::from(depth))
            .pr(8.)
            .fill(c(if active { ACTIVE } else { crate::ui::SURFACE }));
        if dir {
            let angle = if m.folded[i] {
                0.
            } else {
                std::f32::consts::FRAC_PI_2
            };
            item = item
                .child(icon(&CHEVRON, 12.).rotate(angle).color(c(MUTED)))
                .on_press(move |s: &mut State| s.editor.folded[i] = !s.editor.folded[i]);
        } else {
            item = item.child(el().w(12.));
            if let Some(tab) = TABS.iter().position(|t| *t == name) {
                item = item.on_press(move |s: &mut State| s.editor.tab = tab);
            }
        }
        let ink = if active {
            WHITE
        } else if dir {
            BODY
        } else {
            SUB
        };
        list = list.child(
            item.child(label(name, 13., ink))
                .child(space())
                .child(label(
                    mark,
                    12.,
                    if mark == "A" { GREEN } else { 0xfd_e2_80 },
                )),
        );
    }
    list
}
fn tabs(m: &Model) -> El {
    let mut tabs = strip(2.).h(44.).px(8.).child(crate::ui::widgets::selection(
        "file-selection",
        m.tab,
        [8., 7.],
        [152., 0.],
        [150., 30.],
    ));
    for (i, name) in TABS.into_iter().enumerate() {
        let active = i == m.tab;
        let mut title = label(name, 13., if active { WHITE } else { SUB });
        if i == 2 {
            title = title.font(font(13., 400.).italic());
        }
        let mut tab = strip(8.)
            .key(name)
            .size(150., 30.)
            .px(10.)
            .radius(6.)
            .on_press(move |s: &mut State| s.editor.tab = i)
            .child(crate::ui::widgets::tab_extension("rs", 0xff_c1_a4, i == 2))
            .child(title)
            .child(space());
        if i == 0 {
            tab = tab.child(dot(SUB));
        }
        tabs = tabs.child(tab);
    }
    tabs
}
mod source;
fn code() -> El {
    let mut lines = col().grow(1.).pt(6.);
    for (i, (prefix, keyword, identifier, suffix, color)) in source::LINES.into_iter().enumerate() {
        let warning = i == 17;
        let mut line = strip(0.)
            .h(22.)
            .child(strip(0.).w(74.).pr(18.).child(space()).child(mono(
                &(i + 1).to_string(),
                13.,
                if warning { GOLD } else { MUTED },
            )));
        for (value, tone) in [
            (prefix, BODY),
            (keyword, 0xf7_99_c6),
            (identifier, color),
            (suffix, SUB),
        ] {
            if !value.is_empty() {
                line = line.child(mono(value, 13., tone));
            }
        }
        if warning {
            line = line.fill(Color::srgba(0x4b_40_25_1f)).child(
                label("unused Result that must be used", 12.5, GOLD)
                    .ml(24.)
                    .key("diagnostic")
                    .on_press(|s: &mut State| s.editor.diagnostic = true),
            );
        }
        lines = lines.child(line);
    }
    lines
}
fn diagnostic() -> El {
    let dismiss = |s: &mut State| s.editor.diagnostic = false;
    col()
        .key("warning")
        .absolute(300., 432.)
        .w(366.)
        .padding(12.)
        .radius(8.)
        .border(1., hair())
        .shadow(16., 48., c(0).alpha(0.6))
        .fill(c(0x1c_1c_1c))
        .transition(rune::Transition::scale(0.96))
        .transition_motion(crate::ui::motion::PICKER, rune::Curve::linear(0.))
        .child(
            strip(8.)
                .child(dot(GOLD))
                .child(label("warning · rust-analyzer", 13., GOLD)),
        )
        .child(
            strip(4.)
                .mt(6.)
                .mb(10.)
                .child(label("unused result of", 13., BODY))
                .child(mono("try_send", 13., 0xc3_d4_fd))
                .child(label("that must be used", 13., BODY)),
        )
        .child(
            strip(6.)
                .child(
                    button("Quick fix", 28., 10., true)
                        .key("quick-fix")
                        .on_press(dismiss),
                )
                .child(
                    button("Ask the agent", 28., 10., false)
                        .key("ask")
                        .on_press(dismiss),
                ),
        )
}
fn editor(m: &Model) -> El {
    let mut path = strip(6.).h(28.).px(18.);
    for part in [
        "crates",
        "/",
        "krad-runtime",
        "/",
        "src",
        "/",
        TABS[m.tab],
        "/",
        "EventBus::publish",
    ] {
        path = path.child(label(
            part,
            12.5,
            if part == TABS[m.tab] || part == "EventBus::publish" {
                SUB
            } else {
                MUTED
            },
        ));
    }
    let mut mini = col().w(84.).px(10.).py(8.).gap(3.).opacity(0.6);
    for (i, width) in [30., 60., 45., 80., 20., 55., 70., 35.]
        .into_iter()
        .cycle()
        .take(40)
        .enumerate()
    {
        mini = mini.child(el().h(2.).w(0.64 * width).radius(1.).fill(c(if i == 17 {
            GOLD
        } else {
            FAINT
        })));
    }
    mini = mini.child(
        el().absolute(10., 8.)
            .size(64., 120.)
            .fill(Color::srgba(0xff_ff_ff_0f))
            .radius(3.),
    );
    let mut area = row().grow(1.).child(code()).child(mini);
    if m.diagnostic {
        area = area.child(diagnostic());
    }
    panel()
        .grow(1.)
        .min_h(0.)
        .child(tabs(m))
        .child(path)
        .child(area)
}
fn terminal(m: &Model) -> El {
    let angle = if m.collapsed { -1. } else { 1. } * std::f32::consts::FRAC_PI_2;
    let toggle = row()
        .key("utilities")
        .size(28., 28.)
        .center()
        .hover(hair())
        .label("Toggle utilities panel")
        .on_press(|s: &mut State| s.editor.collapsed = !s.editor.collapsed)
        .child(icon(&CHEVRON, 16.).color(c(SUB)).rotate(angle));
    let header = strip(2.)
        .h(40.)
        .px(8.)
        .child(
            row()
                .h(28.)
                .px(10.)
                .center()
                .radius(6.)
                .fill(c(ACTIVE))
                .child(label("Terminal", 13., WHITE)),
        )
        .child(
            strip(4.)
                .px(10.)
                .child(label("Problems", 13., SUB))
                .child(label("1", 13., GOLD)),
        )
        .child(label("Activity", 13., SUB).px(10.))
        .child(space())
        .child(toggle);
    let output = col()
        .px(16.)
        .py(2.)
        .child(
            row()
                .h(21.)
                .child(mono("~/krad-ade ", 12.5, 0x65_d9_eb))
                .child(mono("> ", 12.5, GREEN))
                .child(mono("cargo check -p krad-runtime", 12.5, WHITE)),
        )
        .child(row().h(21.).child(mono("warning", 12.5, GOLD)).child(mono(
            ": unused `Result` that must be used --> src/bus.rs:22:9",
            12.5,
            WHITE,
        )))
        .child(
            row()
                .h(21.)
                .child(mono("Finished", 12.5, GREEN))
                .child(mono(" `dev` profile in 2.41s", 12.5, WHITE)),
        );
    panel()
        .key("terminal")
        .h(if m.collapsed { 40. } else { 180. })
        .frame_motion(if m.collapsed {
            crate::ui::motion::GLIDE
        } else {
            crate::ui::motion::REFLOW
        })
        .child(header)
        .child(output)
}
fn chat() -> El {
    let header = strip(8.)
        .h(44.)
        .pl(16.)
        .child(heading("Chat", 13.))
        .child(label("Claude Code · Opus 5.5", 13., MUTED));
    let question = row().child(space()).child(
        row()
            .px(12.)
            .py(8.)
            .radius(10.)
            .fill(c(ACTIVE))
            .child(label("Why is try_send flagged here?", 13.5, WHITE)),
    );
    let prefix = concat!(
        "It drops events when the channel is full, which is the bug we fixed ",
        "with backpressure. Line 22 still uses the old call. Replace it with "
    );
    let inline = "send(e).await?";
    let suffix = " and the warning goes away.";
    let reply = label(&format!("{prefix}{inline}{suffix}"), 13.5, BODY)
        .spans([rune::Span::new(prefix.len(), prefix.len() + inline.len())
            .mono()
            .size(12.5)
            .color(c(0xc3_d4_fd))])
        .wrap();
    let edit = strip(8.)
        .child(label("Edit", 13., MUTED))
        .child(mono("bus.rs", 12., SUB))
        .child(mono("+1", 12., GREEN))
        .child(mono("−1", 12., RED));
    let composer = col()
        .h(84.)
        .px(15.)
        .py(13.)
        .radius(10.)
        .border(1., hair())
        .fill(c(ACTIVE))
        .child(label("Ask about bus.rs, @ for context...", 13., MUTED));
    panel()
        .w(380.)
        .child(header)
        .child(
            col()
                .grow(1.)
                .px(16.)
                .py(4.)
                .gap(14.)
                .child(question)
                .child(reply)
                .child(edit),
        )
        .child(col().padding(10.).child(composer))
}
pub(crate) fn view(s: &State, cx: &mut Cx<State>) -> El {
    let m = &s.editor;
    let main = col()
        .grow(1.)
        .min_w(0.)
        .gap(8.)
        .child(editor(m))
        .child(terminal(m));
    shell(
        cx.chrome_insets(),
        Page::Editor,
        row()
            .grow(1.)
            .gap(8.)
            .child(tree(m))
            .child(main)
            .child(chat()),
    )
}

#[cfg(test)]
mod tests;

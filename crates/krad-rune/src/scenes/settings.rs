use crate::{
    ui::widgets::{
        box_el, button, c, dot, font, label, line, mono, panel, small, switch, BAD, FG, GOOD,
        MUTED, PRIMARY, SELECTED, SUB, WARNING,
    },
    Page, State,
};
use rune::{col, el, icon, row, Color, Cx, El, Icon, Tx};
use std::time::{Duration, SystemTime};
const THEME_INSET: f32 = 3.;
const UPDATE_DURATION: Duration = Duration::from_secs(2);
const NAV: [&str; 14] = [
    "General",
    "Appearance",
    "Harnesses",
    "Models",
    "Gateway",
    "MCP servers",
    "Languages",
    "Toolchains",
    "Extensions",
    "Code hosts",
    "Cloud runners",
    "Webhooks",
    "Notifications",
    "Beta",
];
#[derive(Default, Clone, Copy, PartialEq)]
enum Section {
    Harnesses,
    Appearance,
    #[default]
    Notifications,
}
#[derive(Default)]
pub(crate) struct Model {
    section: Section,
    disabled: [bool; 4],
    update: Option<SystemTime>,
    theme: usize,
}
static CHEVRON: Icon = Icon::svg(
    "preference-chevron",
    r#"<svg viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.2"><path d="m4 6 4 4 4-4"/></svg>"#,
);
fn sidebar(m: &Model) -> El {
    let mut nav = col()
        .w(240.)
        .child(
            row()
                .h(32.)
                .px(8.)
                .gap(8.)
                .center_y()
                .mb(20.)
                .key("back-to-app")
                .focusable(true)
                .on_press(|s: &mut State| s.open(s.settings_origin))
                .child(icon(&BACK, 16.).color(c(SUB)))
                .child(label("Back to app", 14., SUB)),
        )
        .child(
            row()
                .h(36.)
                .radius(6.)
                .border(1., Color::WHITE.alpha(0.1))
                .px(11.)
                .center_y()
                .gap(8.)
                .mb(12.)
                .child(icon(&SEARCH, 14.).color(c(MUTED)))
                .child(label("Search settings", 14., MUTED)),
        );
    let mut entries = col();
    let mut top = 0.;
    for (i, t) in NAV.into_iter().enumerate() {
        let section = match i {
            1 => Some(Section::Appearance),
            2 => Some(Section::Harnesses),
            12 => Some(Section::Notifications),
            _ => None,
        };
        let active = section == Some(m.section);
        let gap = if matches!(i, 2 | 6 | 9 | 12) { 12. } else { 0. };
        top += gap;
        if active {
            nav = nav.child(
                el().size(240., 32.)
                    .absolute(0., 100. + top)
                    .radius(6.)
                    .fill(c(SELECTED))
                    .key("settings-highlight")
                    .frame_motion(crate::ui::motion::INSTANT),
            );
        }
        let mut item = row().key(t).mt(gap).px(10.).h(32.).center_y().child(label(
            t,
            13.5,
            if active { FG } else { SUB },
        ));
        if let Some(section) = section {
            item = item
                .focusable(true)
                .on_press(move |s: &mut State| s.settings.section = section);
        }
        entries = entries.child(item);
        top += 32.;
    }
    nav.child(entries)
}
fn group() -> El {
    col()
        .px(21.)
        .py(1.)
        .border(1., Color::WHITE.alpha(0.08))
        .radius(10.)
}
fn preferences(rows: &[(&'static str, &'static str, &'static str)]) -> El {
    let mut group = group();
    for (i, &(name, description, value)) in rows.iter().enumerate() {
        if i > 0 {
            group = group.child(line());
        }
        let value = match name {
            "Quiet hours" => mono(value, 14., SUB),
            "UI font" | "Code font" => row()
                .size(262., 36.)
                .radius(6.)
                .border(1., Color::WHITE.alpha(0.1))
                .center_y()
                .px(11.)
                .child(if name == "Code font" {
                    mono(value, 13., FG)
                } else {
                    label(value, 14., FG)
                }),
            _ => row()
                .h(32.)
                .center_y()
                .gap(8.)
                .px(10.)
                .child(label(value, 14., FG))
                .child(icon(&CHEVRON, 12.).color(c(MUTED))),
        };
        group = group.child(
            row()
                .h(74.)
                .center_y()
                .gap(24.)
                .child(
                    col()
                        .grow(1.)
                        .gap(2.)
                        .child(label(name, 14., FG))
                        .child(label(description, 13., SUB)),
                )
                .child(value),
        );
    }
    group
}
fn harnesses(m: &Model, cx: &mut Cx<State>) -> El {
    let pending = m.update.filter(|t| *t > cx.wall_time());
    if let Some(t) = pending {
        cx.wake_at_wall_time(t);
    }
    let needs_update = m.update.is_none() || pending.is_some();
    let mut agents = group();
    for (i, (mark, title, detail)) in [
        (
            "C",
            "Claude Code",
            "v2.4.1 · signed in · ACP twin available",
        ),
        ("X", "Codex", "v0.62 · signed in"),
        ("O", "opencode", "v2.4.5 · service on 127.0.0.1:4096"),
        ("G", "Gateway", "CLIProxyAPI at 10.0.0.4:8317 · 14 models"),
    ]
    .into_iter()
    .enumerate()
    {
        if i > 0 {
            agents = agents.child(line());
        }
        let (ink, status) = match i {
            1 if needs_update => (WARNING, "Update available"),
            3 => (BAD, "Unreachable"),
            _ => (GOOD, "Ready"),
        };
        let mut agent = row()
            .h(68.)
            .center_y()
            .gap(14.)
            .child(
                box_el(28., 6., 0x2e_2e_2e)
                    .center()
                    .child(label(mark, 12., FG).font(font(12., 600.))),
            )
            .child(
                col()
                    .grow(1.)
                    .child(label(title, 14., FG))
                    .child(small(detail)),
            )
            .child(
                row()
                    .center_y()
                    .gap(6.)
                    .child(dot(ink))
                    .child(label(status, 13., SUB)),
            );
        if i == 1 && needs_update {
            agent = agent.child(
                button(
                    if pending.is_some() {
                        "Updating"
                    } else {
                        "Update"
                    },
                    true,
                )
                .h(30.)
                .key("codex-update")
                .focusable(true)
                .on_press(|s: &mut State, tx: &mut Tx| {
                    s.settings.update = Some(tx.wall_time() + UPDATE_DURATION);
                }),
            );
        }
        agents = agents.child(
            agent.child(
                switch(!m.disabled[i], false)
                    .role("switch")
                    .checked(!m.disabled[i])
                    .label(title)
                    .key(title)
                    .focusable(true)
                    .on_press(move |s: &mut State| s.settings.disabled[i] ^= true),
            ),
        );
    }
    col().gap(16.).child(agents).child(preferences(&[
        (
            "Default harness for new chats",
            "Used when a session opens without a template",
            "Claude Code",
        ),
        (
            "Agent integration",
            "Teaches Claude Code, Codex and opencode the agents bus through the krad skill",
            "Installed for this account",
        ),
    ]))
}
fn appearance(m: &Model) -> El {
    let mut themes = row().gap(12.);
    for (i, (title, bg, fg, accent, sub)) in [
        ("OpenCode", 0x0016_1616, FG, 0xa2_bc_ff, MUTED),
        ("Krad warm", 0x1f_1d_1b, PRIMARY, WARNING, 0x8e_8b_84),
        ("Ink", 0x10_13_13, 0xec_f1_f1, 0x65_d9_eb, 0x6b_71_71),
        ("Light", 0xf8_f8_f8, 0x0016_1616, 0x3b_5c_f6, SUB),
    ]
    .into_iter()
    .enumerate()
    {
        let active = m.theme == i;
        let mut sample = col().padding(10.).gap(6.).fill(c(bg)).radius(6.);
        for (width, color) in [(0.6, fg), (0.4, accent), (0.75, sub)] {
            sample = sample.child(el().size(width * 173., 8.).radius(2.).fill(c(color)));
        }
        let frame = col().box_shadow(rune::Shadow {
            inset: true,
            spread: if active { 1.5 } else { 1. },
            color: if active {
                c(0xa2_bc_ff)
            } else {
                Color::srgba(0xffff_ff1a)
            },
            ..rune::Shadow::default()
        });
        themes = themes.child(
            col()
                .w(199.)
                .gap(8.)
                .key(title)
                .focusable(true)
                .on_press(move |s: &mut State| s.settings.theme = i)
                .child(
                    frame
                        .h(96.)
                        .padding(THEME_INSET)
                        .radius(9.)
                        .child(sample.h_full()),
                )
                .child(label(title, 13., if active { FG } else { SUB })),
        );
    }
    col().gap(16.).child(themes).child(preferences(&[
        (
            "Window material",
            "Liquid Glass on macOS, Mica on Windows",
            "Translucent",
        ),
        ("UI font", "Used throughout the interface", "Inter"),
        (
            "Code font",
            "File tabs, diffs and code blocks",
            "IBM Plex Mono",
        ),
    ]))
}
pub(crate) fn view(s: &State, cx: &mut Cx<State>) -> El {
    let m = &s.settings;
    let (heading, subtitle, body) = match m.section {
        Section::Notifications => (
            "Notifications",
            "What reaches you while Krad is in the background",
            preferences(&[
                (
                    "Permissions and questions",
                    "Always notify, they block an agent",
                    "Notification and sound",
                ),
                (
                    "Finished turns",
                    "Only for chats you have not seen",
                    "Notification",
                ),
                (
                    "Quiet hours",
                    "No notification or sound, the inbox still fills",
                    "22:00 to 08:00",
                ),
                (
                    "Attention sound",
                    "Played once per permission",
                    "Soft knock",
                ),
            ]),
        ),
        Section::Appearance => (
            "Appearance",
            "Theme, window material and fonts",
            appearance(m),
        ),
        Section::Harnesses => (
            "Harnesses",
            "Agent CLIs Krad finds on PATH and starts in chats and terminals",
            harnesses(m, cx),
        ),
    };
    crate::scenes::chrome::shell(
        cx.chrome_insets(),
        Page::Settings,
        panel().w_full().items_center().child(
            row().w(1120.).py(40.).gap(48.).child(sidebar(m)).child(
                col()
                    .w(832.)
                    .child(label(heading, 16., FG).font(font(16., 600.)))
                    .child(label(subtitle, 14., SUB).mt(4.).mb(20.))
                    .child(body.key(format!("settings-body-{heading}"))),
            ),
        ),
    )
}
static BACK: Icon = Icon::svg(
    "settings-back",
    r#"<svg aria-hidden="true" width="16" height="16" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.2"><path d="M13 8H3m4-4L3 8l4 4"></path></svg>"#,
);
static SEARCH: Icon = Icon::svg(
    "settings-search",
    r#"<svg aria-hidden="true" width="14" height="14" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.2" style="flex:none"><circle cx="7" cy="7" r="4.5"></circle><path d="M10.5 10.5 14 14"></path></svg>"#,
);

#[test]
fn preferences_keep_switch_and_theme_selections_across_sections() {
    use crate::test_support::{press, scene};
    let mut rt = scene(Page::Settings);
    press(&mut rt, "Harnesses");
    press(&mut rt, "Codex");
    press(&mut rt, "Appearance");
    press(&mut rt, "Ink");
    press(&mut rt, "Harnesses");
    assert!(rt.state.settings.disabled[1]);
    assert_eq!(rt.state.settings.theme, 2);
    press(&mut rt, "back-to-app");
    assert_eq!(rt.state.page, Page::Session);
}

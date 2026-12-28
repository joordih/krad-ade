use crate::ui::glyphs::{Glyph, Mark};
use crate::{
    features::session::{kind, title},
    shell::{OpenTab, TabItem},
    ui::tokens::{icon, ink, label, DIM, FG, RAISED, SOFT},
    State,
};
use krad_domain::NodeKind;
use rune::{el, row, Cursor, Drag, El, Phase, Tx};

const ICON_MIN_WIDTH: f32 = 112.;
const HEIGHT: f32 = 28.;
const RADIUS: f32 = 6.;
const GAP: f32 = 6.;
const GRIP: f32 = 5.;
const CHAT: Mark = Mark::new(Glyph::Chat, "M2 11 11 2l3 3-9 9H2zM9 14h5");
const SHELL: Mark = Mark::new(Glyph::Terminal, "M2 3l5 5-5 5M8 13h6");
const FILE: Mark = Mark::new(Glyph::File, "M3 1h7l3 3v11H3z");
const MENU_KEY: rune::Key = rune::Key::Function(10);
const HOVER: f32 = 0.06;

fn resize(key: &str, width: f32) -> El {
    el().key(format!("resize-{key}"))
        .label("Resize chat tabs")
        .size(GRIP, HEIGHT)
        .absolute(width - GRIP, 0.)
        .cursor(Cursor::ResizeColumn)
        .on_drag(move |s: &mut State, drag: &mut Drag, _: &mut Tx| {
            if drag.phase == Phase::Down {
                drag.data = width;
            }
            let cancel = drag.phase == Phase::Up && drag.cancelled();
            s.home.resize_chat_tabs(if cancel {
                drag.data
            } else {
                drag.data + drag.dx
            });
        })
}

fn surface(tab: OpenTab, selected: bool, width: f32) -> El {
    let surface = row()
        .key(tab.key())
        .role("tab")
        .checked(selected)
        .focusable(true)
        .size(width, HEIGHT)
        .radius(RADIUS)
        .center_y()
        .gap(GAP)
        .pl(8.)
        .pr(GRIP)
        .hover_fill(crate::ui::theme::wash().alpha(HOVER))
        .on_press(move |s: &mut State, tx: &mut Tx| {
            s.home.open_tab(tab, tx);
            if tx.focus_within(&tab.key()) {
                s.home.focus_open_tab(tx);
            }
        });
    if selected {
        surface.fill(ink(RAISED))
    } else {
        surface
    }
}

fn caption(name: &str, color: u32) -> El {
    label(name, 13., color)
        .grow(1.)
        .min_w(0.)
        .shrink()
        .truncate_fade()
}

fn pane_tab(
    home: &crate::shell::Model,
    tab: OpenTab,
    index: usize,
    selected: bool,
    width: f32,
) -> Option<El> {
    let session = home.tab_owner(&tab)?;
    let pane = session.panes.get(index)?;
    let name = title(pane);
    let key = tab.key();
    let color = if selected { FG } else { SOFT };
    let path = match pane.kind {
        NodeKind::Chat => CHAT,
        NodeKind::Terminal => SHELL,
        _ => FILE,
    };
    let help = if session.title == name {
        name.to_owned()
    } else {
        format!("{name} · {}", session.title)
    };
    let close = (!home.inline_draft()).then(|| {
        el().key(format!("close-{key}"))
            .role("button")
            .label(format!("Close tab {name}"))
            .help("Close tab")
            .size(20., 20.)
            .center()
            .radius(4.)
            .hover_fill(crate::ui::theme::wash().alpha(0.1))
            .child(crate::ui::tokens::close_icon(14., DIM))
            .on_press(move |s: &mut State, tx: &mut Tx| s.home.close_open_tab(&tab, tx))
    });
    Some(
        surface(tab, selected, width)
            .label(format!("{} · {name}", kind(pane.kind)))
            .help(help)
            .on_secondary_press(move |s: &mut State, press, tx: &mut Tx| {
                s.home.open_tab_menu(tab, press.x, tx);
            })
            .on_middle_press(move |s: &mut State, tx: &mut Tx| {
                if !s.home.inline_draft() {
                    s.home.close_open_tab(&tab, tx);
                }
            })
            .on_key(move |_: &mut State, event: &rune::KeyEvent, tx: &mut Tx| {
                let shift = rune::Mods {
                    shift: true,
                    ..Default::default()
                };
                if event.key != MENU_KEY || event.mods != shift {
                    return false;
                }
                tx.read_layout(tab.key(), move |s: &mut State, bounds, tx| {
                    if let Some([x, ..]) = bounds {
                        s.home.open_tab_menu(tab, x, tx);
                    }
                });
                true
            })
            .children((width >= ICON_MIN_WIDTH).then(|| {
                pane.file.as_ref().map_or_else(
                    || icon(path, 14., color),
                    |file| {
                        crate::features::editor::file_icon(home, &file.path)
                            .key(format!("{key}-file-icon"))
                    },
                )
            }))
            .child(caption(name, color))
            .children(home.tab_status(&tab))
            .children(close)
            .child(resize(&key, width)),
    )
}

pub(crate) fn strip(home: &crate::shell::Model, tabs: &[OpenTab], width: f32) -> El {
    let mut strip = row()
        .key("session-panes")
        .label("Open tabs")
        .role("tablist")
        .focus_group()
        .no_focus_follows()
        .gap(4.)
        .center_y();
    if let Some(active) = tabs.iter().find(|tab| home.tab_is_active(tab)) {
        strip = strip.focus_group_active(active.key());
    }
    for tab in tabs {
        let selected = home.tab_is_active(tab);
        strip = strip.children(match tab.item {
            TabItem::Pane { index, .. } => pane_tab(home, *tab, index, selected, width),
            TabItem::Draft { .. } => Some(draft_tab(home, *tab, selected, width)),
        });
    }
    strip
}

fn draft_tab(home: &crate::shell::Model, tab: OpenTab, selected: bool, width: f32) -> El {
    let color = if selected { FG } else { SOFT };
    let close = if tab.current {
        "Close draft tab".to_owned()
    } else {
        format!("close-{}", tab.key())
    };
    surface(tab, selected, width)
        .press_on_return()
        .label("New chat · Draft")
        .on_middle_press(move |s: &mut State, tx: &mut Tx| {
            if !s.home.creating_tab() {
                s.home.close_open_tab(&tab, tx);
            }
        })
        .children((width >= ICON_MIN_WIDTH).then(|| icon(CHAT, 14., color)))
        .child(caption("New chat", color))
        .child(
            crate::ui::tokens::button("Close draft tab")
                .key(close)
                .size(20., 20.)
                .disabled(home.creating_tab())
                .child(crate::ui::tokens::close_icon(14., DIM))
                .on_press(move |s: &mut State, tx: &mut Tx| s.home.close_open_tab(&tab, tx)),
        )
        .child(resize(&tab.key(), width))
}

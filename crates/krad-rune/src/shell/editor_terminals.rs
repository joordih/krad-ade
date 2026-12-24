use super::{
    content::{caption, item, menu_surface},
    Menu, Model,
};
use crate::ui::glyphs::{Glyph, Mark};
use crate::{
    features::{editor, session::terminal},
    runtime::profile::Session,
    ui::{
        tokens::{button, icon},
        widgets::{strip, SUB},
        INK, MUTED,
    },
    State,
};
use krad_domain::{NodeKind, TerminalId};
use rune::{Align, El, ScrollSpec, Side, Tx};

pub(super) const TRIGGER: &str = "editor-terminal-menu";
const NEW: &str = "editor-terminal-new";

pub(super) fn empty(m: &Model) -> Option<El> {
    if !m.editor.shows_utility(editor::UtilityTab::Terminal) {
        return None;
    }
    if let Some(error) = m.editor_terminal_error() {
        return Some(terminal::Offer::Failed(error).editor_view());
    }
    (m.can_create()
        && !m.bridge.read_only()
        && m.group().is_some_and(|group| {
            group.sessions.is_empty()
                || group.sessions.iter().any(|session| {
                    session.placement.is_none()
                        && session.id.is_some()
                        && !session.panes.iter().any(|p| p.cloud)
                })
        }))
    .then(|| terminal::Offer::Pending.editor_view())
}

pub(super) fn actions(m: &Model, session: &Session) -> Option<El> {
    if m.editor.panel_hidden {
        return None;
    }
    let mut row = strip(1.);
    let current = m.detail.shell(session);
    if let Some(at) = current.filter(|_| m.editor.shows_utility(editor::UtilityTab::Terminal)) {
        let title = &session.panes[at].title;
        row = row.child(
            caption(title, MUTED)
                .min_w(0.)
                .max_w(112.)
                .shrink()
                .truncate(),
        );
    }
    if m.can_open_editor_terminal() {
        row = row.child(editor::open_terminal_button());
    } else if current.is_none() {
        return None;
    }
    Some(
        row.min_w(0.).shrink().child(
            button("Terminal options")
                .key(TRIGGER)
                .press_on_return()
                .size(22., 26.)
                .help("Terminal options")
                .expanded(m.menu == Menu::EditorTerminals)
                .child(icon(
                    Mark::new(Glyph::ChevronDown, "M4 6L8 10L12 6"),
                    15.,
                    SUB,
                ))
                .on_press(|s: &mut State, tx: &mut Tx| {
                    s.home.toggle(Menu::EditorTerminals);
                    if s.home.can_open_editor_terminal() {
                        tx.focus(NEW, false);
                    }
                }),
        ),
    )
}

fn choose(m: &mut Model, id: TerminalId, tx: &mut Tx) {
    m.menu = Menu::Closed;
    if m.shell_session().is_some_and(|session| {
        session
            .panes
            .iter()
            .any(|p| p.id == id && p.kind == NodeKind::Terminal && !p.cloud)
    }) {
        m.editor.set_utility_tab(editor::UtilityTab::Terminal);
        m.detail.end_editor_split();
        m.detail.editor_shell = Some(id);
        m.open_editor_terminal(tx);
    }
}

fn action(key: impl Into<String>, title: &str) -> El {
    item(false)
        .key(key.into())
        .label(title.to_owned())
        .role("menuitem")
        .press_on_return()
        .child(caption(title, INK).min_w(0.).grow(1.).truncate())
}

pub(super) fn popup(m: &Model, height: f32) -> El {
    let mut menu = menu_surface()
        .key("terminal-options")
        .anchored_fit(TRIGGER, Side::Top, Align::End, 4.)
        .role("menu")
        .label("Terminal options")
        .focus_group()
        .focus_group_wrap(true)
        .no_focus_follows()
        .w(240.)
        .max_h((height * 0.55).min(380.))
        .padding(6.)
        .scroll(ScrollSpec::default());
    if m.can_open_editor_terminal() {
        menu = menu.child(
            action(NEW, "New Terminal")
                .child(icon(Mark::new(Glyph::Add, "M8 2V14M2 8H14"), 15., SUB))
                .on_press(|s: &mut State, tx: &mut Tx| {
                    s.home.menu = Menu::Closed;
                    s.home.editor.set_utility_tab(editor::UtilityTab::Terminal);
                    s.home.new_editor_terminal(tx);
                }),
        );
        if let Some(id) = m.visible_shell(false) {
            let split = m.detail.split.editor.is_some();
            menu = menu
                .child(
                    action(
                        "editor-split-terminal",
                        if split {
                            "Single Terminal View"
                        } else {
                            "Split Terminal"
                        },
                    )
                    .child(icon(
                        Mark::new(Glyph::Split, "M2 2H14V14H2ZM8 2V14"),
                        15.,
                        SUB,
                    ))
                    .on_press(move |s: &mut State, tx: &mut Tx| {
                        s.home.menu = Menu::Closed;
                        if split {
                            s.home.detail.end_editor_split();
                        } else {
                            s.home.split_editor_terminal(tx);
                        }
                    }),
                )
                .child(action("editor-terminal-find", "Find in Terminal").on_press(
                    move |s: &mut State, tx: &mut Tx| {
                        s.home.menu = Menu::Closed;
                        s.home.find_terminal(id, tx);
                    },
                ));
        }
        if m.local_project()
            .is_some_and(|(_, group)| krad_domain::parse_wsl_path(&group.root).is_none())
            && !terminal::profiles().is_empty()
        {
            menu = menu.child(caption("Profiles", MUTED).px(10.).py(5.));
            for &profile in terminal::profiles() {
                menu = menu.child(
                    action(
                        format!("terminal-profile-{}", profile.name()),
                        profile.name(),
                    )
                    .on_press(move |s: &mut State, tx: &mut Tx| {
                        s.home.menu = Menu::Closed;
                        s.home.editor.set_utility_tab(editor::UtilityTab::Terminal);
                        s.home.editor_profile(profile, tx);
                    }),
                );
            }
        }
    }
    if let Some(session) = m.shell_session() {
        if let Some(active) = m.detail.shell(session) {
            menu = menu.child(caption("Open terminals", MUTED).px(10.).py(5.));
            for (i, pane) in session
                .panes
                .iter()
                .enumerate()
                .filter(|(_, p)| p.kind == NodeKind::Terminal && !p.cloud)
            {
                let id = pane.id;
                let mut row =
                    action(format!("editor-terminal-{}", id.0), &pane.title).checked(i == active);
                if i == active {
                    row = row.child(caption("✓", INK));
                }
                menu = menu.child(
                    row.on_press(move |s: &mut State, tx: &mut Tx| choose(&mut s.home, id, tx)),
                );
            }
        }
    }
    menu
}

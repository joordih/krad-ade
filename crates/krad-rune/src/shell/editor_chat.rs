use super::{
    content::{caption, item, menu_surface},
    editor, Menu, Model,
};
use crate::ui::glyphs::{Glyph, Mark};
use crate::{
    runtime::profile::Session,
    ui::{self, INK, MUTED},
    Page, State,
};
use krad_domain::{NodeKind, TerminalId};
use rune::{col, el, El, ScrollSpec, Tx};

const ROW: f32 = 36.;
const WIDTH: f32 = 340.;
const INSET: f32 = 8.;
const TOP: f32 = 44.;
const MAX_HEIGHT: f32 = 360.;
pub(super) const HEADER: &str = "editor-chat-header";

pub(super) fn subtitle(m: &Model, session: &Session) -> String {
    if let Some(pane) = editor::chat_pane(&m.detail, session)
        .and_then(|i| session.panes.get(i))
        .filter(|pane| {
            !pane.title.is_empty()
                && session.panes.iter().any(|other| {
                    other.id != pane.id && other.kind == NodeKind::Chat && !other.cloud
                })
        })
    {
        return format!("{} · {}", session.title, pane.title);
    }
    session.title.clone()
}

fn choices(m: &Model) -> impl Iterator<Item = (usize, usize, TerminalId)> + '_ {
    m.group()
        .filter(|_| {
            m.environment()
                .is_some_and(|env| env.local || m.ssh_ready(env))
        })
        .into_iter()
        .flat_map(|group| &group.sessions)
        .enumerate()
        .filter(|(_, s)| s.placement.is_none() && !m.moving_session(s.id))
        .flat_map(|(i, s)| {
            s.panes
                .iter()
                .enumerate()
                .filter(|(_, p)| p.kind == NodeKind::Chat && !p.cloud)
                .map(move |(j, p)| (i, j, p.id))
        })
}

pub(super) fn empty_panel(m: &Model) -> Option<El> {
    if m.editor_chat_target().is_some() {
        return Some(
            col()
                .grow(1.)
                .center()
                .child(caption("Start a new chat with +", MUTED)),
        );
    }
    choices(m).next()?;
    Some(
        col()
            .grow(1.)
            .center()
            .child(caption("Select a chat above", MUTED)),
    )
}

impl Model {
    pub(crate) fn choose_editor_chat(&mut self, tx: &mut Tx) {
        self.chat.close_popovers();
        self.toggle(Menu::EditorChat);
        if self.menu == Menu::EditorChat {
            self.editor_chat_filter = rune::TextEdit::default();
            tx.focus("editor-chat-search", false);
        }
    }

    pub(crate) fn choose_editor_agent(&mut self, tx: &mut Tx) {
        self.chat.close_popovers();
        self.toggle(Menu::EditorAgents);
        if self.menu == Menu::EditorAgents {
            tx.focus("editor-agent-0", false);
        }
    }

    fn select_editor_chat(&mut self, id: TerminalId, tx: &mut Tx) {
        if self.page != Page::Editor || self.menu != Menu::EditorChat {
            return;
        }
        let target = choices(self).find(|(_, _, key)| *key == id);
        let Some((session, pane, _)) = target else {
            return;
        };
        self.cancel_switch();
        if self.session != Some(session) {
            self.editor.keep_file_on_session_change();
        }
        self.open_session(session);
        self.detail.hidden.remove(&id);
        self.detail.select_pane(pane);
        tx.focus(HEADER, false);
    }
}

fn entry(m: &Model, (i, j, id): (usize, usize, TerminalId)) -> El {
    let Some(session) = m.group().and_then(|g| g.sessions.get(i)) else {
        return el();
    };
    let Some(pane) = session.panes.get(j).filter(|p| p.id == id) else {
        return el();
    };
    let active = m.selected() == Some(i) && editor::chat_pane(&m.detail, session) == Some(j);
    let mut button = item(active)
        .h(ROW)
        .role("option")
        .checked(active)
        .press_on_return()
        .label(format!("{} · {}", session.title, pane.title))
        .child(ui::tokens::icon(
            Mark::new(Glyph::Chat, "M2 3H14V12H7L4 14V12H2Z"),
            14.,
            MUTED,
        ))
        .child(
            caption(&pane.title, INK)
                .min_w(0.)
                .grow(1.)
                .shrink()
                .truncate_fade(),
        )
        .on_press(move |s: &mut State, tx: &mut Tx| s.home.select_editor_chat(id, tx));
    if active {
        button = button.child(ui::label("✓", INK));
    }
    button
}

pub(super) fn agents(m: &Model, width: f32, height: f32) -> El {
    let mut defaults = crate::features::chat::start::Model::default();
    if let Some(env) = m.environment() {
        m.bridge.sync_workspace_defaults(&env.id, &mut defaults);
    }
    let w = 256_f32.min((width - 2. * INSET).max(0.));
    let mut menu = menu_surface()
        .key("editor-agent-list")
        .role("menu")
        .label("New chat with agent")
        .absolute((width - w - INSET).max(0.), TOP)
        .w(w)
        .max_h(MAX_HEIGHT.min((height - TOP).max(0.)))
        .padding(INSET)
        .scroll(ScrollSpec::default())
        .focus_group()
        .no_focus_follows()
        .child(caption("New chat with", MUTED).px(10.).py(4.));
    for (index, agent) in defaults.providers().enumerate() {
        let name = defaults.provider_name(agent);
        menu = menu.child(
            item(false)
                .key(format!("editor-agent-{index}"))
                .role("menuitem")
                .label(format!("New chat with {name}"))
                .press_on_return()
                .child(ui::provider::mark(name))
                .child(caption(name, INK).truncate_fade().min_w(0.).shrink())
                .on_press(move |s: &mut State, tx: &mut Tx| {
                    s.home.add_editor_chat(Some(agent), tx);
                }),
        );
    }
    menu
}

#[derive(Clone, Copy)]
enum Row {
    Session(usize),
    Chat(usize, usize, TerminalId, usize),
}

fn results(m: &Model) -> Vec<Row> {
    let query = m.editor_chat_filter.text.trim().to_lowercase();
    let mut rows = Vec::new();
    let Some(group) = m.group() else { return rows };
    let mut last = None;
    let mut ordinal = 0;
    for (i, j, id) in choices(m) {
        let session = &group.sessions[i];
        if !query.is_empty()
            && !session.title.to_lowercase().contains(&query)
            && !session.panes[j].title.to_lowercase().contains(&query)
        {
            continue;
        }
        if last != Some(i) {
            rows.push(Row::Session(i));
            last = Some(i);
        }
        rows.push(Row::Chat(i, j, id, ordinal));
        ordinal += 1;
    }
    rows
}

fn search(m: &Model, first: Option<TerminalId>) -> El {
    rune::row()
        .items_center()
        .gap(8.)
        .px(10.)
        .h(34.)
        .radius(6.)
        .fill(ui::theme::wash().alpha(0.06))
        .child(
            rune::icon(crate::ui::glyphs::Glyph::Search.or(&ui::SEARCH), 14.)
                .color(ui::theme::color(MUTED)),
        )
        .child(
            rune::text_input(
                &m.editor_chat_filter,
                rune::TextStyle::new(13., 400.).lh(20.),
            )
            .key("editor-chat-search")
            .label("Search chats and sessions")
            .single_line()
            .grow(1.)
            .min_w(0.)
            .color(ui::theme::color(INK))
            .placeholder("Search chats and sessions", ui::theme::color(MUTED))
            .on_edit(|s: &mut State| &mut s.home.editor_chat_filter)
            .on_input_key(move |s: &mut State, event: &rune::KeyEvent, tx: &mut Tx| {
                let Some(id) = first else {
                    return event.key == rune::Key::Enter;
                };
                match event.key {
                    rune::Key::Down => tx.focus("editor-chat-row-0", false),
                    rune::Key::Enter => s.home.select_editor_chat(id, tx),
                    _ => return false,
                }
                true
            }),
        )
}

pub(super) fn popup(m: &Model, width: f32, height: f32) -> El {
    let rows = results(m);
    let first = rows.iter().find_map(|r| {
        if let Row::Chat(_, _, id, _) = r {
            Some(*id)
        } else {
            None
        }
    });
    let w = WIDTH.min((width - 2. * INSET).max(0.));
    let h = MAX_HEIGHT.min((height - TOP).max(0.));
    let menu = menu_surface()
        .key("editor-chat-selector")
        .absolute((width - w - INSET).max(0.), TOP)
        .w(w)
        .max_h(h)
        .padding(INSET)
        .gap(4.)
        .child(search(m, first));
    if rows.is_empty() {
        return menu.child(caption("No matching chats", MUTED).px(10.).py(8.));
    }
    let rows = std::rc::Rc::new(rows);
    let keys = std::rc::Rc::clone(&rows);
    menu.child(
        col()
            .w_full()
            .min_h(0.)
            .max_h((h - 54.).max(0.))
            .scroll(ScrollSpec::default())
            .child(
                col()
                    .w_full()
                    .role("listbox")
                    .label("Project chats")
                    .focus_group()
                    .no_focus_follows()
                    .growth(rune::GrowthSpec::default())
                    .virtual_rows(
                        rows.len(),
                        ROW,
                        move |_: &State, i| match keys[i] {
                            Row::Session(j) => format!("editor-chat-group-{j}").into(),
                            Row::Chat(_, _, _, n) => format!("editor-chat-row-{n}").into(),
                        },
                        move |s: &State, i| match rows[i] {
                            Row::Session(index) => s
                                .home
                                .group()
                                .and_then(|g| g.sessions.get(index))
                                .map_or_else(el, |session| {
                                    rune::row().items_center().h(ROW).px(10.).child(
                                        caption(&session.title, MUTED)
                                            .min_w(0.)
                                            .shrink()
                                            .truncate_fade(),
                                    )
                                }),
                            Row::Chat(session, pane, id, _) => entry(&s.home, (session, pane, id)),
                        },
                    ),
            ),
    )
}

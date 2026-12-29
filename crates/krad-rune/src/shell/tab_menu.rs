use super::{
    content::{caption, item},
    Menu, Model, OpenTab, Page, TabItem,
};
use crate::{
    runtime::{extensions::MenuPlace, profile::Session},
    ui, State,
};
use krad_domain::{TabClosing, TerminalId};
use rune::{El, ScrollSpec, Tx};

const WIDTH: f32 = 224.;
const INSET: f32 = 6.;
const CLOSE: &str = "Close tab";
const OPTIONS: [(TabClosing, &str); 5] = [
    (TabClosing::This, CLOSE),
    (TabClosing::Others, "Close other tabs"),
    (TabClosing::ToTheRight, "Close tabs to the right"),
    (TabClosing::ToTheLeft, "Close tabs to the left"),
    (TabClosing::All, "Close all tabs"),
];

impl Model {
    pub(crate) fn open_tab_menu(&mut self, tab: OpenTab, x: f32, tx: &mut Tx) {
        if self.page != Page::Session || !self.open_tabs().contains(&tab) {
            return;
        }
        if !tab.current {
            self.open_tab(tab, tx);
        }
        self.detail.close_menu();
        self.chat.close_popovers();
        self.menu = Menu::Tab {
            tab: OpenTab {
                current: true,
                ..tab
            },
            x,
        };
        tx.focus(CLOSE, false);
    }

    fn tab_target(&self) -> Option<(&Session, usize, TerminalId)> {
        let Menu::Tab { tab, .. } = self.menu else {
            return None;
        };
        let TabItem::Pane { index, id } = tab.item else {
            return None;
        };
        let session = self.tab_session()?;
        self.open_tabs()
            .contains(&tab)
            .then_some((session, index, id))
    }

    fn close_from_menu(&mut self, action: TabClosing, tx: &mut Tx) {
        let target = self.tab_target().map(|(_, _, id)| id);
        let Menu::Tab { tab, .. } = std::mem::replace(&mut self.menu, Menu::Closed) else {
            return;
        };
        let Some(id) = target else {
            return;
        };
        let tabs = self.open_tabs();
        let ids: Vec<_> = tabs.iter().filter_map(OpenTab::id).collect();
        let closed = action.closed(&ids, id);
        let closing: Vec<_> = tabs
            .into_iter()
            .filter(|open| open.id().is_some_and(|id| closed.contains(&id)))
            .collect();
        let next = (!closing.contains(&tab)).then_some(tab);
        self.close_open_tabs(&closing, next, tx);
        if self.page == Page::Session {
            self.focus_open_tab(tx);
        }
    }
}

fn choice(label: &'static str) -> El {
    item(false)
        .key(label)
        .label(label)
        .role("menuitem")
        .press_on_return()
        .child(caption(label, ui::INK))
}

pub(super) fn view(m: &Model, x: f32, width: f32, height: f32) -> El {
    let w = WIDTH.min((width - 2. * INSET).max(0.));
    let margin = INSET.min(width / 2.);
    let mut menu = super::content::menu_surface()
        .key("tab-menu")
        .label("Tab actions")
        .role("menu")
        .focus_group()
        .no_focus_follows()
        .absolute(x.clamp(margin, (width - w - margin).max(margin)), 0.)
        .w(w)
        .max_h(height)
        .scroll(ScrollSpec::default())
        .padding(INSET)
        .gap(2.);
    let Some((session, index, id)) = m.tab_target() else {
        return menu;
    };
    if m.can_rename() {
        menu = menu.child(choice("Rename tab").on_press(|s: &mut State, tx: &mut Tx| {
            if let Some((_, _, id)) = s.home.tab_target() {
                s.home.begin_tab_rename(id, tx);
            }
        }));
    }
    for (name, action) in m.pane_actions(session.panes[index].id, width, height) {
        menu = menu.child(choice(name).on_press(move |s: &mut State| {
            if let Some((_, _, id)) = s.home.tab_target() {
                s.home.arrange_chats(id, action);
            }
        }));
    }
    if m.can_reopen()
        && session.panes[index].kind == krad_domain::NodeKind::Chat
        && session.placement.is_none()
        && !session.panes.iter().any(|pane| pane.cloud)
    {
        menu = menu.child(
            choice("Delete chat…").on_press(|s: &mut State, tx: &mut Tx| {
                if let Some((_, _, id)) = s.home.tab_target() {
                    s.home
                        .ask_close_item(Some(id), krad_runtime::CloseMode::Delete, tx);
                }
            }),
        );
    }
    let ids: Vec<_> = m.open_tabs().iter().filter_map(OpenTab::id).collect();
    let left = ids.first().is_some_and(|first| *first != id);
    let right = ids.last().is_some_and(|last| *last != id);
    for (action, label) in OPTIONS {
        let enabled = match action {
            TabClosing::This => true,
            TabClosing::ToTheRight => right,
            TabClosing::ToTheLeft => left,
            TabClosing::Others | TabClosing::All => left || right,
        };
        if enabled {
            menu = menu.child(choice(label).on_press(move |s: &mut State, tx: &mut Tx| {
                s.home.close_from_menu(action, tx);
            }));
        }
    }
    let place = MenuPlace::Tab {
        title: session.panes[index].title.clone(),
        terminal: id,
    };
    menu.children(super::extensions::menus::entries(m, &place))
}

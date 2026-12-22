use super::{sessions, Menu, Model};
use crate::{
    features::session::{header::panes, in_side_panel},
    runtime::profile::Session,
    shell::{editor, navigation::Place},
    ui,
    ui::tokens::icon,
    Page, State,
};
use krad_domain::{NodeKind, SessionId, TerminalId};
use rune::{row, El, Tx};
use std::{collections::HashSet, ops::Range};

const HISTORY: &str = "M8 1.5a6.5 6.5 0 1 1 0 13 6.5 6.5 0 1 1 0-13M8 4v4l3 2";
const ADD: &str = "M2 8h12M8 2v12";
const BUTTON: f32 = 28.;
const GAP: f32 = 4.;
const COMPACT_TAB: f32 = 72.;
const CHOICE_HEIGHT: f32 = 32.;
const CHAT_MENU_HEIGHT: f32 = 356.;
const DRAFT: &str = "New chat · Draft";
pub(super) const MIN_STRIP: f32 = sessions::MIN_TAB + 2. * (BUTTON + GAP);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum TabItem {
    Pane { index: usize, id: TerminalId },
    Draft { index: usize },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct OpenTab {
    pub(crate) group: usize,
    pub(crate) index: usize,
    pub(crate) session: Option<SessionId>,
    pub(crate) current: bool,
    pub(crate) item: TabItem,
}

impl OpenTab {
    pub(crate) fn key(&self) -> String {
        match (self.item, self.session) {
            (TabItem::Pane { id, .. }, Some(session)) => {
                format!("tab-{}-{}", session.as_u64(), id.as_u64())
            }
            (TabItem::Pane { index, .. }, None) => format!("pane-{index}"),
            (TabItem::Draft { .. }, Some(session)) => format!("draft-{}", session.as_u64()),
            (TabItem::Draft { .. }, None) => "draft-pane".into(),
        }
    }

    pub(in crate::shell) fn id(&self) -> Option<TerminalId> {
        match self.item {
            TabItem::Pane { id, .. } => Some(id),
            TabItem::Draft { .. } => None,
        }
    }

    fn same_session(&self, other: &Self) -> bool {
        (self.group, self.index) == (other.group, other.index)
    }
}

impl Model {
    pub(crate) fn resize_chat_tabs(&mut self, width: f32) {
        self.tab_width.set(width);
    }

    pub(in crate::shell) fn can_add_chat_tab(&self) -> bool {
        self.can_create_chat()
            && !self.bridge.read_only()
            && self.tab_session().is_some_and(|session| {
                session.id.is_some()
                    && session.placement.is_none()
                    && !session.panes.iter().any(|pane| pane.cloud)
            })
    }

    pub(in crate::shell) fn tab_session(&self) -> Option<&Session> {
        if self.page != Page::Session {
            return None;
        }
        self.group()?.sessions.get(self.selected()?)
    }

    pub(crate) fn tab_owner(&self, tab: &OpenTab) -> Option<&Session> {
        self.environment()?
            .groups
            .get(tab.group)?
            .sessions
            .get(tab.index)
    }

    fn tab_place(&self, tab: &OpenTab) -> Option<Place> {
        Some((self.environment()?.id.clone(), tab.session?))
    }

    fn shown_sessions(&self) -> Vec<(usize, usize)> {
        let Some(env) = self.environment() else {
            return Vec::new();
        };
        let mut shown: Vec<(usize, usize)> = self
            .open_sessions()
            .iter()
            .filter(|(name, _)| *name == env.id)
            .filter_map(|(_, id)| {
                env.groups.iter().enumerate().find_map(|(group, project)| {
                    project
                        .sessions
                        .iter()
                        .position(|session| session.id == Some(*id))
                        .map(|index| (group, index))
                })
            })
            .collect();
        if self.page == Page::Session || self.inline_draft() {
            if let Some(index) = self.selected() {
                let place = (self.group, index);
                if !shown.contains(&place) {
                    shown.push(place);
                }
            }
        }
        shown
    }

    fn all_tabs(&self, with_hidden: bool) -> Vec<OpenTab> {
        let Some(env) = self.environment() else {
            return Vec::new();
        };
        let none = HashSet::new();
        let selected = self.selected();
        let mut tabs = Vec::new();
        for (group, index) in self.shown_sessions() {
            let session = &env.groups[group].sessions[index];
            let place = session.id.map(|id| (env.id.clone(), id));
            let current = group == self.group && selected == Some(index);
            let hidden = if current {
                &self.detail.hidden
            } else {
                place
                    .as_ref()
                    .and_then(|place| self.hidden_tabs(place))
                    .unwrap_or(&none)
            };
            let kept = (current && self.page != Page::Editor)
                .then(|| self.detail.active(session))
                .flatten();
            let tab = |item| OpenTab {
                group,
                index,
                session: session.id,
                current,
                item,
            };
            tabs.extend(
                session
                    .panes
                    .iter()
                    .enumerate()
                    .filter(|(at, pane)| {
                        !in_side_panel(session, *at)
                            && (with_hidden || kept == Some(*at) || !hidden.contains(&pane.id))
                    })
                    .map(|(at, pane)| {
                        tab(TabItem::Pane {
                            index: at,
                            id: pane.id,
                        })
                    }),
            );
            let draft = (current && self.inline_draft())
                || place.is_some_and(|place| self.drafts_tab(&place));
            if draft {
                tabs.push(tab(TabItem::Draft {
                    index: session.panes.len(),
                }));
            }
        }
        tabs
    }

    pub(crate) fn open_tabs(&self) -> Vec<OpenTab> {
        self.all_tabs(false)
    }

    pub(crate) fn tab_is_active(&self, tab: &OpenTab) -> bool {
        if !tab.current {
            return false;
        }
        match (tab.item, self.page) {
            (TabItem::Draft { .. }, _) => self.inline_draft(),
            (TabItem::Pane { index, .. }, Page::Session) => self
                .tab_owner(tab)
                .is_some_and(|session| self.detail.active(session) == Some(index)),
            (TabItem::Pane { index, .. }, Page::Editor) => self
                .tab_owner(tab)
                .is_some_and(|session| editor::chat_pane(&self.detail, session) == Some(index)),
            _ => false,
        }
    }

    fn stays_in_editor(&self, tab: &OpenTab) -> bool {
        let TabItem::Pane { index, .. } = tab.item else {
            return false;
        };
        self.page == Page::Editor
            && self.tab_owner(tab).is_some_and(|session| {
                session.placement.is_none()
                    && session
                        .panes
                        .get(index)
                        .is_some_and(|pane| pane.kind == NodeKind::Chat && !pane.cloud)
            })
    }

    pub(crate) fn open_tab(&mut self, tab: OpenTab, tx: &mut Tx) {
        if self.inline_draft() && self.tab_is_active(&tab) {
            self.menu = Menu::Closed;
            tx.focus("new-chat-draft", false);
            return;
        }
        let target = self.all_tabs(true).into_iter().find(|open| {
            open.session == tab.session
                && open.id() == tab.id()
                && (tab.session.is_some() || open.same_session(&tab))
        });
        let Some(target) = target else {
            return;
        };
        if !self.park_draft_tab() {
            return;
        }
        self.menu = Menu::Closed;
        let other = self.selected() != Some(target.index) || self.group != target.group;
        if other {
            self.cancel_switch();
        }
        if self.stays_in_editor(&target) {
            if self.group != target.group {
                self.select_group(target.group);
            } else if other {
                self.editor.keep_file_on_session_change();
            }
            self.open_session(target.index);
        } else {
            self.open_in_group(target.group, target.index);
        }
        match target.item {
            TabItem::Pane { index, id } => {
                self.detail.hidden.remove(&id);
                self.keep_session_open(target.index);
                self.detail.select_pane(index);
            }
            TabItem::Draft { .. } => self.new_chat_tab(tx),
        }
    }

    pub(crate) fn focus_open_tab(&self, tx: &mut Tx) {
        if let Some(tab) = self
            .open_tabs()
            .into_iter()
            .find(|tab| self.tab_is_active(tab))
        {
            tx.focus(tab.key(), false);
        }
    }

    pub(crate) fn close_open_tab(&mut self, tab: &OpenTab, tx: &mut Tx) {
        match tab.item {
            TabItem::Draft { .. } => {
                if let Some(place) = self.tab_place(tab) {
                    self.close_draft_tab(&place);
                }
            }
            TabItem::Pane { .. } => self.close_open_tabs(std::slice::from_ref(tab), None, tx),
        }
    }

    pub(in crate::shell) fn close_open_tabs(
        &mut self,
        closing: &[OpenTab],
        next: Option<OpenTab>,
        tx: &mut Tx,
    ) {
        let panes: Vec<OpenTab> = self
            .open_tabs()
            .into_iter()
            .filter(|tab| tab.id().is_some())
            .collect();
        let active = panes
            .iter()
            .position(|tab| self.tab_is_active(tab))
            .filter(|&at| closing.contains(&panes[at]));
        let next = active.and_then(|at| {
            next.or_else(|| {
                panes[at + 1..]
                    .iter()
                    .chain(panes[..at].iter().rev())
                    .find(|tab| !closing.contains(tab))
                    .copied()
            })
        });
        for tab in closing {
            let Some(id) = tab.id() else { continue };
            let place = self.tab_place(tab);
            let left = panes
                .iter()
                .find(|open| open.same_session(tab) && !closing.contains(open))
                .and_then(OpenTab::id);
            if tab.current {
                self.detail.hidden.insert(id);
            } else if let Some(place) = &place {
                self.hide_saved_tab(place, id, left);
            }
            if let Some(place) = place.filter(|_| left.is_none()) {
                self.drop_open_session(&place);
            }
        }
        if active.is_none() {
            return;
        }
        if let Some(next) = next {
            self.open_tab(next, tx);
        } else if self.page == Page::Session {
            self.new_chat(tx);
        }
    }

    #[cfg(test)]
    pub(crate) fn close_chat_tab(&mut self, index: usize, tx: &mut Tx) {
        let tab = self.open_tabs().into_iter().find(|tab| {
            tab.current && matches!(tab.item, TabItem::Pane { index: at, .. } if at == index)
        });
        if let Some(tab) = tab {
            self.close_open_tab(&tab, tx);
        }
    }

    pub(in crate::shell) fn tab_choices(&self, menu: El, height: f32) -> El {
        let choices = std::rc::Rc::new(self.all_tabs(true));
        let keys = std::rc::Rc::clone(&choices);
        let count = choices.len();
        menu.max_h(CHAT_MENU_HEIGHT.min(height)).child(
            rune::col()
                .key("chat-tab-choices")
                .label("Chat tabs")
                .role("listbox")
                .focus_group()
                .no_focus_follows()
                .w_full()
                .gap(2.)
                .growth(rune::GrowthSpec::default())
                .virtual_rows_version(count)
                .virtual_rows(
                    count,
                    CHOICE_HEIGHT,
                    move |_: &State, at| choice_key(&keys[at]).into(),
                    move |s: &State, at| s.home.tab_choice(choices[at]),
                ),
        )
    }

    fn tab_choice(&self, tab: OpenTab) -> El {
        let Some(session) = self.tab_owner(&tab) else {
            return rune::el();
        };
        let title = match tab.item {
            TabItem::Draft { .. } => DRAFT.to_owned(),
            TabItem::Pane { index, id } => {
                let Some(pane) = session.panes.get(index) else {
                    return rune::el();
                };
                let hidden = if tab.current {
                    self.detail.hidden.contains(&id)
                } else {
                    self.tab_place(&tab)
                        .and_then(|place| self.hidden_tabs(&place))
                        .is_some_and(|hidden| hidden.contains(&id))
                };
                if hidden {
                    format!("Reopen · {}", pane.title)
                } else {
                    pane.title.clone()
                }
            }
        };
        let name = if tab.current || session.title == title {
            title
        } else {
            format!("{title} · {}", session.title)
        };
        let active = self.tab_is_active(&tab);
        crate::shell::content::item(active)
            .h(CHOICE_HEIGHT)
            .role("option")
            .checked(active)
            .press_on_return()
            .child(crate::shell::content::caption(&name, ui::INK).truncate_fade())
            .label(name)
            .on_press(move |s: &mut State, tx: &mut Tx| s.home.open_tab(tab, tx))
    }
}

fn choice_key(tab: &OpenTab) -> String {
    match tab.item {
        TabItem::Pane { index, .. } | TabItem::Draft { index } if tab.current => {
            format!("choose-pane-{index}")
        }
        _ => format!("choose-{}", tab.key()),
    }
}

fn window(count: usize, active: Option<usize>, capacity: usize) -> Range<usize> {
    if capacity == 0 {
        return 0..0;
    }
    let page = active.unwrap_or_default() / capacity * capacity;
    let start = page.min(count.saturating_sub(capacity));
    start..(start + capacity).min(count)
}

fn button(key: &'static str, path: &'static str) -> El {
    rune::el()
        .key(key)
        .label(key)
        .help(key)
        .role("button")
        .focusable(true)
        .size(BUTTON, BUTTON)
        .center()
        .radius(6.)
        .hover_fill(crate::ui::theme::wash().alpha(0.06))
        .child(icon(path, 16., ui::SECONDARY))
}

fn add_button(m: &Model) -> Option<El> {
    if m.can_add_chat_tab() {
        return Some(
            button("New chat tab", ADD)
                .help("New chat tab · Right-click to compose in Home")
                .on_press(|s: &mut State, tx: &mut Tx| s.home.new_chat_tab(tx))
                .on_secondary_press(|s: &mut State, _, tx: &mut Tx| s.home.compose_tab(tx)),
        );
    }
    m.editor_chat_target().map(|_| {
        button("New chat tab", ADD)
            .on_press(|s: &mut State, tx: &mut Tx| s.home.add_editor_chat(None, tx))
    })
}

pub(super) fn view(m: &Model, room: f32) -> Option<El> {
    let tabs = m.open_tabs();
    if tabs.is_empty() || room < BUTTON {
        return None;
    }
    let add = add_button(m).filter(|_| room >= 2. * BUTTON + GAP);
    let tab_room = room - BUTTON - GAP - if add.is_some() { BUTTON + GAP } else { 0. };
    let capacity = if tab_room < sessions::MIN_TAB {
        usize::from(tab_room >= COMPACT_TAB)
    } else {
        sessions::fit(tabs.len(), tab_room, m.tab_width).shown
    };
    let active = tabs.iter().position(|tab| m.tab_is_active(tab));
    let visible = &tabs[window(tabs.len(), active, capacity)];
    let width = sessions::fit(visible.len(), tab_room, m.tab_width)
        .width
        .min(tab_room);
    let mut strip = row().gap(GAP).items_center().child(
        button("Chat tabs", HISTORY)
            .expanded(m.menu == Menu::Chats)
            .on_press(|s: &mut State| s.home.toggle(Menu::Chats)),
    );
    if !visible.is_empty() {
        strip = strip.child(panes::strip(m, visible, width));
    }
    Some(strip.children(add))
}

impl Model {
    pub(crate) fn tab_status(&self, tab: &OpenTab) -> Option<El> {
        let id = tab.id()?;
        let env = &self.environment()?.id;
        self.bridge
            .inbox
            .items
            .iter()
            .filter(|notice| {
                notice.target.terminal == id && notice.target.environment.as_str() == env
            })
            .min_by_key(|notice| notice.kind.rank())
            .map(|notice| sessions::status(&tab.key(), notice.kind))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        runtime::profile::{Environment, Group, Profile},
        test_support::press,
        ui::Load,
        WINDOW,
    };
    use krad_domain::TerminalId;

    #[test]
    fn the_window_of_tabs_only_moves_when_the_active_one_leaves_it() {
        assert_eq!(window(5, Some(1), 0), 0..0);
        for active in 0..2 {
            assert_eq!(window(5, Some(active), 2), 0..2);
        }
        assert_eq!(window(5, Some(2), 2), 2..4);
        assert_eq!(window(5, Some(4), 2), 3..5);
        assert_eq!(window(5, None, 2), 0..2);
        assert_eq!(window(2, Some(1), 8), 0..2);
    }

    #[test]
    fn thousands_of_chats_mount_only_visible_tabs_and_menu_rows() {
        let mut session = crate::features::session::header::tests::session();
        let template = session.panes[1].clone();
        session.panes = (0..7_077)
            .map(|id| crate::runtime::profile::Pane {
                text_scale: krad_domain::TextScale::default(),
                id: TerminalId(id),
                title: format!("Chat {id}"),
                ..template.clone()
            })
            .collect();
        let mut state = State::default();
        state.home.profile = Load::Ready(Profile {
            environments: vec![Environment {
                groups: vec![Group {
                    sessions: vec![session],
                    ..Group::default()
                }],
                ..Environment::default()
            }],
            ..Profile::default()
        });
        state.home.open_in_group(0, 0);
        state.home.detail.select_pane(7_076);
        let mut rt = rune::Runtime::new(
            state,
            crate::view,
            WINDOW,
            rune::Env {
                system_dark: true,
                scale: 1.,
            },
        );
        rt.set_strict_keys(true);
        rt.frame(0.);
        assert!(rt.find("pane-7076").is_some());
        assert!(rt.find("pane-0").is_none());
        press(&mut rt, "Chat tabs");
        assert!(rt.find("choose-pane-0").is_some());
        assert!(rt.find("choose-pane-7076").is_none());
        press(&mut rt, "choose-pane-0");
        assert!(rt.find("pane-0").is_some());
        assert!(rt.find("chat-tab-choices").is_none());
    }
}

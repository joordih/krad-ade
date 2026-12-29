use super::{chats::TabItem, Model, OpenTab};
use crate::{
    features::attention::ago,
    shell::{
        archive::Row,
        content::{caption, item},
    },
    ui, State,
};
use rune::{row, El, Tx};
use std::{rc::Rc, time::SystemTime};

const MENU_HEIGHT: f32 = 356.;
const ROW: f32 = 32.;
const INSET: f32 = 10.;
const DRAFT: &str = "New chat · Draft";
const OPEN: &str = "Open";
const CLOSED: &str = "Closed";

#[derive(Clone, Copy)]
enum Entry {
    Heading(&'static str),
    Tab(OpenTab),
    Closed(Row),
}

impl Model {
    fn history(&self) -> Vec<Entry> {
        let tabs = self.all_tabs(true).into_iter().map(Entry::Tab);
        let closed = self.closed_items();
        if closed.is_empty() {
            return tabs.collect();
        }
        let mut entries: Vec<_> = tabs.collect();
        if !entries.is_empty() {
            entries.insert(0, Entry::Heading(OPEN));
        }
        entries.push(Entry::Heading(CLOSED));
        entries.extend(closed.into_iter().map(Entry::Closed));
        entries
    }

    pub(in crate::shell) fn tab_choices(&self, menu: El, height: f32) -> El {
        let entries = Rc::new(self.history());
        let keys = Rc::clone(&entries);
        let count = entries.len();
        let now = SystemTime::now();
        menu.max_h(MENU_HEIGHT.min(height)).child(
            rune::col()
                .key("chat-tab-choices")
                .label("Chat history")
                .role("listbox")
                .focus_group()
                .no_focus_follows()
                .w_full()
                .gap(2.)
                .growth(rune::GrowthSpec::default())
                .virtual_rows_version(count)
                .virtual_rows(
                    count,
                    ROW,
                    move |s: &State, at| s.home.entry_key(&keys[at]).into(),
                    move |s: &State, at| match entries[at] {
                        Entry::Heading(name) => heading(name),
                        Entry::Tab(tab) => s.home.tab_choice(tab),
                        Entry::Closed(closed) => s.home.closed_choice(closed, now),
                    },
                ),
        )
    }

    fn entry_key(&self, entry: &Entry) -> String {
        match entry {
            Entry::Heading(name) => format!("heading-{name}"),
            Entry::Tab(tab) => match tab.item {
                TabItem::Pane { index, .. } | TabItem::Draft { index } if tab.current => {
                    format!("choose-pane-{index}")
                }
                _ => format!("choose-{}", tab.key()),
            },
            Entry::Closed(closed) => self
                .environment()
                .and_then(|env| closed.key(&env.archive))
                .unwrap_or_default(),
        }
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
                if self.hides(&tab, id) {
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
        item(active)
            .h(ROW)
            .role("option")
            .checked(active)
            .press_on_return()
            .child(caption(&name, ui::INK).truncate_fade())
            .label(name)
            .on_press(move |s: &mut State, tx: &mut Tx| s.home.open_tab(tab, tx))
    }

    fn closed_choice(&self, closed: Row, now: SystemTime) -> El {
        let Some(source) = self
            .environment()
            .map(|env| &env.archive)
            .filter(|source| closed.key(source).is_some())
        else {
            return rune::el();
        };
        let (title, _, target) = closed.detail(source);
        let age = ago(now, closed.closed(source));
        let content = |base: El| {
            base.h(ROW)
                .label(format!("Reopen {title}"))
                .child(
                    caption(title, ui::SECONDARY)
                        .grow(1.)
                        .min_w(0.)
                        .truncate_fade(),
                )
                .child(caption(&age, ui::MUTED))
        };
        let Some(target) = target.filter(|_| self.can_reopen()) else {
            return content(row().items_center().gap(8.).px(INSET));
        };
        content(item(false))
            .role("option")
            .press_on_return()
            .on_press(move |s: &mut State| s.home.reopen_closed(target))
    }
}

fn heading(name: &str) -> El {
    row()
        .h(ROW)
        .items_center()
        .px(INSET)
        .child(caption(name, ui::MUTED))
}

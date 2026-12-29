use super::draw::{badge, glyph};
use super::menu::{icon_button, more, with_menu};
use super::rows::Row;
use super::style::fixed;
use super::tree::{Shown, TreeRow};
use super::{key_of, OpenId, View, ViewInput};
use crate::ui::theme;
use crate::ui::tokens::{BODY, FAINT, MUTED};
use crate::ui::widgets::{c, label, SELECTED};
use crate::State;
use krad_extensions::api::view::{
    Column, Element, ItemAction, Node, Selection, Sort, SortOrder, Sortable, ViewEvent,
};
use krad_extensions::api::{Icon, NodeKey};
use krad_palette::tokens::{
    ICON, NAV_ROW_H, RADIUS_XS, SPACE_1, SPACE_1_5, SPACE_2, TEXT_SM, TEXT_XS,
};
use rune::{col, el, row, El, GrowthSpec, ScrollSpec, Tx};
use std::ops::Range;

const INDENT: f32 = 14.;
const MIN_HEIGHT: f32 = 120.;
const MAX_ROWS: u32 = 100_000;
const ROW_WASH: f32 = 0.05;
const PENDING: &str = "…";

fn size(count: u32) -> usize {
    usize::try_from(count.min(MAX_ROWS)).unwrap_or_default()
}

fn position(index: usize) -> u32 {
    u32::try_from(index).unwrap_or(u32::MAX)
}

fn send(view: OpenId, input: ViewInput) -> impl Fn(&mut State, &mut Tx) + 'static {
    move |s, tx| s.home.extension_input(view, input.clone(), tx)
}

fn line() -> El {
    row()
        .w_full()
        .min_h(NAV_ROW_H)
        .items_center()
        .gap(SPACE_1_5)
        .px(SPACE_2)
        .radius(RADIUS_XS)
}

fn pending() -> El {
    line().child(label(PENDING, TEXT_SM, FAINT))
}

fn scrolled(rows: El) -> El {
    col()
        .w_full()
        .flex_basis(0.)
        .grow(1.)
        .min_h(MIN_HEIGHT)
        .scroll(ScrollSpec::default())
        .child(rows)
}

fn inline_action(view: OpenId, tree: &NodeKey, item: &NodeKey, offered: &ItemAction) -> El {
    let event = ViewEvent::ItemAction {
        action: offered.action.clone(),
        item: item.clone(),
    };
    let key = format!("{}-{item}-{}", key_of(view, tree), offered.action);
    icon_button(key, offered.icon.unwrap_or(Icon::Play), &offered.label)
        .on_press(send(view, ViewInput::Send(event)))
}

fn tree_line(view: OpenId, tree: &NodeKey, item: &TreeRow) -> El {
    let turn = match item.shown {
        Shown::Leaf => el().size(ICON, ICON),
        Shown::Open => glyph(Icon::ChevronDown).color(c(MUTED)),
        Shown::Closed => glyph(Icon::ChevronRight).color(c(MUTED)),
    };
    let mut shown = line()
        .role("treeitem")
        .label(item.label.clone())
        .pl(SPACE_2 + INDENT * f32::from(item.depth))
        .hover_fill(theme::wash().alpha(ROW_WASH))
        .child(turn)
        .children(item.icon.map(|named| glyph(named).color(c(MUTED))))
        .child(
            label(&item.label, TEXT_SM, BODY)
                .shrink()
                .min_w(0.)
                .nowrap()
                .truncate(),
        )
        .child(
            label(
                item.description.as_deref().unwrap_or_default(),
                TEXT_XS,
                MUTED,
            )
            .w(0.)
            .grow(1.)
            .min_w(0.)
            .nowrap()
            .truncate(),
        )
        .children(
            item.badge
                .as_ref()
                .map(|shown| badge(&shown.text, shown.tone)),
        )
        .children(
            item.actions
                .iter()
                .map(|offered| inline_action(view, tree, &item.key, offered)),
        );
    if !item.menu.is_empty() {
        shown = with_menu(
            shown.child(more(view, tree, &item.key)),
            view,
            tree,
            &item.key,
        );
    }
    if item.shown == Shown::Leaf {
        return shown;
    }
    let input = ViewInput::Turn {
        tree: tree.clone(),
        item: item.key.clone(),
    };
    shown
        .expanded(item.shown == Shown::Open)
        .focusable(true)
        .press_on_return()
        .on_press(send(view, input))
}

fn column(title: El, spec: &Column) -> El {
    match fixed(spec.width) {
        Some(points) => title.w(points),
        None => title.w(0.).grow(1.),
    }
    .min_w(0.)
}

fn heading(view: OpenId, table: &NodeKey, spec: &Column, sort: Option<&Sort>) -> El {
    let order = sort
        .filter(|sort| sort.column == spec.key)
        .map(|sort| match sort.order {
            SortOrder::Ascending => Icon::ChevronUp,
            SortOrder::Descending => Icon::ChevronDown,
        });
    let title = row()
        .key(format!("{}-column-{}", key_of(view, table), spec.key))
        .items_center()
        .gap(SPACE_1)
        .child(label(&spec.title, TEXT_XS, MUTED).nowrap().truncate())
        .children(order.map(|named| glyph(named).color(c(MUTED))));
    let title = column(title, spec);
    if spec.sortable == Sortable::No {
        return title;
    }
    let input = ViewInput::Sort {
        table: table.clone(),
        column: spec.key.clone(),
    };
    title
        .role("button")
        .label(format!("Sort by {}", spec.title))
        .focusable(true)
        .press_on_return()
        .on_press(send(view, input))
}

impl View {
    fn tree_row(&self, tree: &NodeKey, index: usize) -> Option<El> {
        let item = self.trees.get(tree)?.rows.get(index)?;
        Some(tree_line(self.id, tree, item))
    }

    pub(super) fn tree(&self, node: &Node) -> El {
        let (id, tree, named) = (self.id, node.key.clone(), node.key.clone());
        let count = self.trees.get(&node.key).map_or(0, |tree| tree.rows.len());
        let rows = col()
            .key(format!("{}-rows", key_of(id, &node.key)))
            .w_full()
            .role("tree")
            .growth(GrowthSpec::default())
            .virtual_rows_version(self.revision)
            .virtual_rows(
                count,
                NAV_ROW_H,
                move |s: &State, index| {
                    let view = s.home.extension_view(id);
                    let row = view.and_then(|view| view.trees.get(&named)?.rows.get(index));
                    row.map_or_else(|| index.to_string(), |row| row.key.to_string())
                        .into()
                },
                move |s: &State, index| {
                    let view = s.home.extension_view(id);
                    view.and_then(|view| view.tree_row(&tree, index))
                        .unwrap_or_else(pending)
                },
            );
        scrolled(rows)
    }

    fn loaded(&self, owner: &NodeKey, index: usize) -> Option<&Row> {
        self.rows.get(owner)?.get(position(index))
    }

    fn list_row(&self, list: &NodeKey, index: usize) -> Option<El> {
        let kept = self.loaded(list, index)?;
        let Row::List(given) = kept else { return None };
        let mut shown = line().role("listitem").child(
            el().w(0.)
                .grow(1.)
                .min_w(0.)
                .child(self.element(&given.node)),
        );
        if !given.menu.is_empty() {
            shown = with_menu(
                shown.child(more(self.id, list, kept.key())),
                self.id,
                list,
                kept.key(),
            );
        }
        let is_picked = matches!(
            &self.node(list)?.element,
            Element::List { selection, .. } if *selection != Selection::None
        );
        if !is_picked {
            return Some(shown);
        }
        let is_chosen = self.is_chosen(list, kept.key());
        let input = ViewInput::Choose {
            list: list.clone(),
            item: kept.key().clone(),
        };
        let shown = shown
            .a11y_selected(is_chosen)
            .focusable(true)
            .press_on_return()
            .on_press(send(self.id, input));
        Some(if is_chosen {
            shown.fill(c(SELECTED))
        } else {
            shown.hover_fill(theme::wash().alpha(ROW_WASH))
        })
    }

    fn table_row(&self, table: &NodeKey, index: usize) -> Option<El> {
        let kept = self.loaded(table, index)?;
        let Row::Table(given) = kept else { return None };
        let Element::Table { columns, .. } = &self.node(table)?.element else {
            return None;
        };
        let cells = columns.iter().zip(&given.cells);
        let shown = line()
            .role("row")
            .hover_fill(theme::wash().alpha(ROW_WASH))
            .children(cells.map(|(spec, cell)| {
                let key = format!("cell-{}", spec.key);
                column(row().key(key).child(self.element(cell)), spec)
            }));
        Some(if given.menu.is_empty() {
            shown
        } else {
            with_menu(shown, self.id, table, &given.key)
        })
    }

    fn asked_rows(
        &self,
        node: &NodeKey,
        count: u32,
        draw: fn(&Self, &NodeKey, usize) -> Option<El>,
    ) -> El {
        let (id, owner, seen) = (self.id, node.clone(), node.clone());
        col()
            .key(format!("{}-rows", key_of(id, node)))
            .w_full()
            .growth(GrowthSpec::default())
            .virtual_rows_version((self.revision, count))
            .virtual_rows(
                size(count),
                NAV_ROW_H,
                |_: &State, index| index.to_string().into(),
                move |s: &State, index| {
                    let view = s.home.extension_view(id);
                    view.and_then(|view| draw(view, &owner, index))
                        .unwrap_or_else(pending)
                },
            )
            .on_visible_rows(move |s: &mut State, rows: Range<usize>| {
                let on_screen = position(rows.start)..position(rows.end);
                s.home.look_at_extension_rows(id, &seen, on_screen);
                false
            })
    }

    pub(super) fn list(&self, node: &Node, count: u32) -> El {
        let rows = self.asked_rows(&node.key, count, Self::list_row);
        scrolled(rows.role("list"))
    }

    pub(super) fn table(
        &self,
        node: &Node,
        columns: &[Column],
        count: u32,
        given: Option<&Sort>,
    ) -> El {
        let sort = self.sorts.get(&node.key).or(given);
        let headings = columns
            .iter()
            .map(|spec| heading(self.id, &node.key, spec, sort));
        col()
            .w_full()
            .flex_basis(0.)
            .grow(1.)
            .min_h(MIN_HEIGHT)
            .role("table")
            .child(line().key("headings").children(headings))
            .child(
                scrolled(self.asked_rows(&node.key, count, Self::table_row))
                    .key("body")
                    .min_h(0.),
            )
    }
}

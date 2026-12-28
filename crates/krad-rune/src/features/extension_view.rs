mod collections;
mod draw;
mod fields;
mod form;
mod icons;
mod labels;
mod menu;
mod motion;
mod pictures;
mod rows;
mod slider;
mod style;
#[cfg(test)]
mod tests;
mod text;
mod tree;

pub(crate) use draw::{glyph, message, view};
pub(crate) use fields::{Picked, Slot};
pub(crate) use icons::shape;
pub(crate) use menu::ShownMenu;
pub(crate) use motion::KeyMove;
pub(crate) use style::tone;

use fields::Fields;
use krad_extensions::api::protocol::RowsResult;
use krad_extensions::api::view::{
    apply, Applied, Element, Node, Patch, Selection, Slider, Sort, SortOrder, ViewEvent,
};
use krad_extensions::api::NodeKey;
use menu::OpenMenu;
use pictures::Pictures;
use rows::{Rows, RowsRound};
use rune::{SecretInput, TextEdit};
use slider::SliderState;
use std::collections::{HashMap, HashSet};
use std::ops::Range;
use std::path::PathBuf;
use std::time::{Duration, Instant};
use tree::Tree;

const KEY_PREFIX: &str = "extension-view";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub(crate) struct OpenId(u64);

impl OpenId {
    pub(crate) const fn next(self) -> Self {
        Self(self.0.wrapping_add(1))
    }
}

impl std::fmt::Display for OpenId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.0.fmt(f)
    }
}

fn key_of(view: OpenId, node: &NodeKey) -> String {
    format!("{KEY_PREFIX}-{view}-{node}")
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum SlideInput {
    Press(f64),
    Move(f64),
    Release(f64),
    Cancel,
    Key(KeyMove),
    Width(f32),
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum MenuSpot {
    At(f32, f32),
    Under(String),
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum ViewInput {
    Send(ViewEvent),
    Turn {
        tree: NodeKey,
        item: NodeKey,
    },
    Choose {
        list: NodeKey,
        item: NodeKey,
    },
    Sort {
        table: NodeKey,
        column: NodeKey,
    },
    Pick {
        slot: Slot,
        picked: Picked,
    },
    Enter(NodeKey),
    Submit(NodeKey),
    OpenMenu {
        owner: NodeKey,
        item: NodeKey,
        spot: MenuSpot,
    },
    CloseMenu,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct RowsWanted {
    pub(crate) node: NodeKey,
    pub(crate) rows: Range<u32>,
    round: RowsRound,
}

pub(crate) struct View {
    id: OpenId,
    root: Node,
    folder: PathBuf,
    sliders: HashMap<NodeKey, SliderState>,
    pictures: Pictures,
    trees: HashMap<NodeKey, Tree>,
    rows: HashMap<NodeKey, Rows>,
    chosen: HashMap<NodeKey, Vec<NodeKey>>,
    sorts: HashMap<NodeKey, Sort>,
    fields: Fields,
    menu: Option<OpenMenu>,
    revision: u64,
}

fn sliders<'a>(node: &'a Node, found: &mut Vec<(&'a NodeKey, &'a Slider)>) {
    if let Element::Slider(spec) = &node.element {
        found.push((&node.key, spec));
    }
    for child in node.children() {
        sliders(child, found);
    }
}

fn keys(node: &Node, found: &mut Vec<NodeKey>) {
    found.push(node.key.clone());
    for child in node.children() {
        keys(child, found);
    }
}

fn find<'a>(node: &'a Node, key: &NodeKey) -> Option<&'a Node> {
    if node.key == *key {
        return Some(node);
    }
    node.children().iter().find_map(|child| find(child, key))
}

fn counted(root: &Node, key: &NodeKey) -> Option<u32> {
    match &find(root, key)?.element {
        Element::List { count, .. } | Element::Table { count, .. } => Some(*count),
        _ => None,
    }
}

fn collections(node: &Node, found: &mut Vec<NodeKey>) {
    if matches!(node.element, Element::List { .. } | Element::Table { .. }) {
        found.push(node.key.clone());
    }
    for child in node.children() {
        collections(child, found);
    }
}

fn next_sort(current: Option<&Sort>, column: &NodeKey) -> Sort {
    let is_ascending =
        current.is_some_and(|sort| sort.column == *column && sort.order == SortOrder::Ascending);
    Sort {
        column: column.clone(),
        order: if is_ascending {
            SortOrder::Descending
        } else {
            SortOrder::Ascending
        },
    }
}

impl View {
    pub(crate) fn new(id: OpenId, root: Node, folder: PathBuf, now: Instant) -> Self {
        let mut view = Self {
            id,
            root,
            folder,
            sliders: HashMap::new(),
            pictures: Pictures::default(),
            trees: HashMap::new(),
            rows: HashMap::new(),
            chosen: HashMap::new(),
            sorts: HashMap::new(),
            fields: Fields::default(),
            menu: None,
            revision: 0,
        };
        view.settle(&HashSet::new(), now);
        view
    }

    fn nodes(&self) -> impl Iterator<Item = &Node> {
        std::iter::once(&self.root).chain(self.rows.values().flat_map(Rows::nodes))
    }

    fn node(&self, key: &NodeKey) -> Option<&Node> {
        self.nodes().find_map(|node| find(node, key))
    }

    fn settle(&mut self, received: &HashSet<NodeKey>, now: Instant) {
        self.revision = self.revision.wrapping_add(1);
        self.rows.retain(|node, rows| {
            let count = counted(&self.root, node);
            rows.trim(count.unwrap_or_default());
            count.is_some()
        });
        let mut found = Vec::new();
        collections(&self.root, &mut found);
        for node in found {
            self.rows.entry(node).or_insert_with(Rows::starting);
        }
        self.keep_sliders(received, now);
        let nodes = std::iter::once(&self.root).chain(self.rows.values().flat_map(Rows::nodes));
        self.fields.keep(nodes);
        let nodes = std::iter::once(&self.root).chain(self.rows.values().flat_map(Rows::nodes));
        self.pictures.keep(nodes, received);
        self.keep_trees();
    }

    pub(crate) fn apply(&mut self, patches: Vec<Patch>, now: Instant) {
        let mut received = HashSet::new();
        for patch in patches {
            let mut sent = Vec::new();
            if let Patch::Replace { node } | Patch::Insert { node, .. } = &patch {
                keys(node, &mut sent);
            }
            match apply(&mut self.root, patch) {
                Ok(Applied::Changed) => received.extend(sent),
                Ok(Applied::RowsInvalidated(node)) => {
                    if let Some(rows) = self.rows.get_mut(&node) {
                        rows.forget();
                    }
                }
                Err(error) => tracing::debug!(%error, "extension view patch refused"),
            }
        }
        for key in &received {
            if let Some(rows) = self.rows.get_mut(key) {
                rows.forget();
            }
            self.sorts.remove(key);
        }
        self.settle(&received, now);
    }

    fn keep_sliders(&mut self, received: &HashSet<NodeKey>, now: Instant) {
        let mut known = std::mem::take(&mut self.sliders);
        let mut kept = HashMap::new();
        let mut found = Vec::new();
        for node in self.nodes() {
            sliders(node, &mut found);
        }
        for (key, spec) in found {
            let state = match known.remove(key) {
                Some(mut state) => {
                    if received.contains(key) {
                        state.receive(spec.clone(), now);
                    }
                    state
                }
                None => SliderState::new(spec.clone(), now),
            };
            kept.insert(key.clone(), state);
        }
        self.sliders = kept;
    }

    fn keep_trees(&mut self) {
        let mut known = std::mem::take(&mut self.trees);
        let mut open = vec![&self.root];
        while let Some(node) = open.pop() {
            open.extend(node.children());
            if let Element::Tree { items } = &node.element {
                let mut tree = known.remove(&node.key).unwrap_or_default();
                tree.show(items);
                self.trees.insert(node.key.clone(), tree);
            }
        }
    }

    pub(crate) fn advance(&mut self, now: Instant) {
        for slider in self.sliders.values_mut() {
            slider.refresh(now);
        }
    }

    pub(crate) fn typed(&mut self) -> Vec<ViewEvent> {
        let roots: Vec<&Node> = std::iter::once(&self.root)
            .chain(self.rows.values().flat_map(Rows::nodes))
            .collect();
        self.fields.changes(|key| {
            let node = roots.iter().find_map(|root| find(root, key))?;
            match &node.element {
                Element::Input { action, .. } => Some(action.clone()),
                _ => None,
            }
        })
    }

    pub(crate) fn look_at(&mut self, node: &NodeKey, on_screen: Range<u32>) {
        self.rows
            .entry(node.clone())
            .or_default()
            .look_at(on_screen);
    }

    pub(crate) fn next_step(&self, now: Instant) -> Option<Duration> {
        self.sliders
            .values()
            .filter_map(|slider| slider.next_step(now))
            .min()
    }

    pub(crate) fn slide(
        &mut self,
        key: &NodeKey,
        input: SlideInput,
        now: Instant,
    ) -> Option<ViewEvent> {
        self.sliders.get_mut(key)?.apply(input, now)
    }

    pub(crate) fn take(&mut self, input: ViewInput) -> Option<ViewEvent> {
        self.revision = self.revision.wrapping_add(1);
        match input {
            ViewInput::Send(event) => {
                self.menu = None;
                Some(event)
            }
            ViewInput::Turn { tree, item } => {
                let event = self.trees.get_mut(&tree)?.turn(&item);
                self.keep_trees();
                event
            }
            ViewInput::Choose { list, item } => self.choose(&list, item),
            ViewInput::Sort { table, column } => {
                let given = match &self.node(&table)?.element {
                    Element::Table { sort, .. } => sort.clone(),
                    _ => return None,
                };
                let sort = next_sort(self.sorts.get(&table).or(given.as_ref()), &column);
                self.sorts.insert(table.clone(), sort.clone());
                Some(ViewEvent::Sort { node: table, sort })
            }
            ViewInput::Pick { slot, picked } => {
                self.fields.pick(slot, picked);
                None
            }
            ViewInput::Enter(node) => match &self.node(&node)?.element {
                Element::Input { action, .. } => Some(ViewEvent::Submit {
                    action: action.clone(),
                    text: self.fields.text_of(&node),
                }),
                _ => None,
            },
            ViewInput::Submit(form) => match &self.node(&form)?.element {
                Element::Form { submit, fields, .. } => Some(ViewEvent::Form {
                    action: submit.clone(),
                    values: self.fields.values(&form, fields),
                }),
                _ => None,
            },
            ViewInput::OpenMenu { owner, item, spot } => {
                self.menu = Some(OpenMenu { owner, item, spot });
                None
            }
            ViewInput::CloseMenu => {
                self.menu = None;
                None
            }
        }
    }

    fn choose(&mut self, list: &NodeKey, item: NodeKey) -> Option<ViewEvent> {
        let mode = match &self.node(list)?.element {
            Element::List { selection, .. } => *selection,
            _ => return None,
        };
        let chosen = self.chosen.entry(list.clone()).or_default();
        match mode {
            Selection::None => return None,
            Selection::Single => *chosen = vec![item],
            Selection::Many => match chosen.iter().position(|known| *known == item) {
                Some(at) => {
                    chosen.remove(at);
                }
                None => chosen.push(item),
            },
        }
        Some(ViewEvent::Choose {
            node: list.clone(),
            items: chosen.clone(),
        })
    }

    fn is_chosen(&self, list: &NodeKey, item: &NodeKey) -> bool {
        let chosen = self.chosen.get(list);
        chosen.is_some_and(|chosen| chosen.contains(item))
    }

    pub(crate) fn wanted_rows(&mut self) -> Vec<RowsWanted> {
        let mut wanted = Vec::new();
        for (node, rows) in &mut self.rows {
            let Some(count) = counted(&self.root, node) else {
                continue;
            };
            if let Some((missing, round)) = rows.missing(count) {
                wanted.push(RowsWanted {
                    node: node.clone(),
                    rows: missing,
                    round,
                });
            }
        }
        wanted
    }

    pub(crate) fn keep_rows(
        &mut self,
        wanted: &RowsWanted,
        answer: Option<RowsResult>,
        now: Instant,
    ) {
        if let Some(rows) = self.rows.get_mut(&wanted.node) {
            rows.keep(wanted.round, wanted.rows.start, answer);
            self.settle(&HashSet::new(), now);
        }
    }

    pub(crate) fn text_field(&mut self, slot: &Slot) -> Option<&mut TextEdit> {
        self.fields.plain_mut(slot)
    }

    pub(crate) fn secret_field(&mut self, slot: &Slot) -> Option<&mut SecretInput> {
        self.fields.secret_mut(slot)
    }

    #[cfg(test)]
    pub(crate) fn has_row(&self, node: &str, index: u32) -> bool {
        let mut rows = self.rows.iter();
        rows.any(|(key, rows)| key.to_string() == node && rows.get(index).is_some())
    }

    #[cfg(test)]
    pub(crate) fn root_text(&self) -> &str {
        match &self.root.element {
            Element::Text { text, .. } => text,
            _ => "",
        }
    }
}

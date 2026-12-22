use super::{caption, col, open, row, scroll, small, El, Model, VaultNote, MUTED, NOTE_ROW, SUB};
use crate::ui::graph::{self as chart, CAPACITY};
use krad_domain::VaultIndex;
use rune::FocusGroupAxis;
use std::{cmp::Reverse, collections::HashSet};

const OUTER_SLOTS: usize = 2;
const CENTER: usize = 0;
const NO_LINKS: &str = "No linked notes";
const TWO_LINKS_AWAY: &str = "Two links away";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::features::notes) enum Hop {
    Direct,
    Through(usize),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::features::notes) struct Node {
    pub(in crate::features::notes) note: usize,
    pub(in crate::features::notes) hop: Hop,
}

#[derive(Debug, Default, PartialEq, Eq)]
pub(in crate::features::notes) struct Graph {
    pub(in crate::features::notes) nodes: Vec<Node>,
    pub(in crate::features::notes) edges: Vec<(usize, usize)>,
    pub(in crate::features::notes) overflow: Vec<Node>,
}

#[derive(Debug)]
pub(in crate::features::notes) struct Connections(Vec<HashSet<usize>>);

impl Connections {
    fn new(vault: &VaultIndex) -> Self {
        let notes = vault.notes();
        let mut edges = vec![HashSet::new(); notes.len()];
        for (i, note) in notes.iter().enumerate() {
            for (link, _) in &note.links {
                let Some(j) = vault
                    .resolve(&note.path, link)
                    .and_then(|path| vault.position(path))
                else {
                    continue;
                };
                if i != j {
                    edges[i].insert(j);
                    edges[j].insert(i);
                }
            }
        }
        Self(edges)
    }

    fn ranked(&self, center: usize) -> Vec<usize> {
        let mut linked: Vec<_> = self.0[center].iter().copied().collect();
        linked.sort_unstable_by_key(|&i| (Reverse(self.0[i].len()), i));
        linked
    }

    fn distant(&self, center: usize, linked: &[usize]) -> Vec<Node> {
        let mut seen: HashSet<usize> = linked.iter().copied().chain([center]).collect();
        let mut found = Vec::new();
        for &parent in linked {
            found.extend(
                self.ranked(parent)
                    .into_iter()
                    .filter(|&i| seen.insert(i))
                    .map(|note| Node {
                        note,
                        hop: Hop::Through(parent),
                    }),
            );
        }
        found
    }
}

impl Model {
    pub(in crate::features::notes) fn graph(&self) -> &Graph {
        self.graph.get_or_init(|| {
            let Some(location) = self.selected else {
                return Graph::default();
            };
            let connections = self
                .connections
                .get_or_init(|| Connections::new(&self.vault));
            Graph::around(connections, location.note)
        })
    }
}

impl Graph {
    #[cfg(test)]
    pub(in crate::features::notes) fn direct_notes(&self) -> Vec<usize> {
        self.nodes
            .iter()
            .chain(&self.overflow)
            .filter(|n| n.hop == Hop::Direct)
            .map(|n| n.note)
            .collect()
    }

    fn around(connections: &Connections, center: usize) -> Self {
        let linked = connections.ranked(center);
        let distant = connections.distant(center, &linked);
        let direct = linked.len().min(CAPACITY - distant.len().min(OUTER_SLOTS));
        let (shown, hidden) = linked.split_at(direct);
        let as_direct = |&note: &usize| Node {
            note,
            hop: Hop::Direct,
        };
        let mut graph = Self {
            nodes: shown.iter().map(as_direct).collect(),
            edges: (1..=direct).map(|slot| (CENTER, slot)).collect(),
            overflow: hidden.iter().map(as_direct).collect(),
        };
        for node in distant {
            let reachable = matches!(node.hop, Hop::Through(parent) if shown.contains(&parent));
            if reachable && graph.nodes.len() < CAPACITY {
                graph.nodes.push(node);
            } else {
                graph.overflow.push(node);
            }
        }
        for (a, first) in graph.nodes.iter().enumerate() {
            for (b, second) in graph.nodes.iter().enumerate().skip(a + 1) {
                if connections.0[first.note].contains(&second.note) {
                    graph.edges.push((a + 1, b + 1));
                }
            }
        }
        graph
    }
}

fn describe(notes: &[VaultNote], node: Node, title: &str) -> String {
    match node.hop {
        Hop::Through(parent) => notes.get(parent).map_or_else(
            || title.to_owned(),
            |via| format!("{title}, through {}", via.title),
        ),
        Hop::Direct => title.to_owned(),
    }
}

fn overflow_row(model: &Model, index: usize) -> Option<El> {
    let overflow = &model.graph.get()?.overflow;
    let node = *overflow.get(index)?;
    let notes = model.vault.notes();
    let dest = notes.get(node.note)?;
    let item = open(
        row()
            .key(format!("graph-note-{}", node.note))
            .label(describe(notes, node, &dest.title))
            .h(NOTE_ROW)
            .px(14.)
            .center_y()
            .child(caption(&dest.title, 13., SUB).shrink().truncate()),
        node.note,
    );
    let first_distant = matches!(node.hop, Hop::Through(_))
        && (index == 0 || overflow[index - 1].hop == Hop::Direct);
    Some(if first_distant {
        col()
            .child(caption(TWO_LINKS_AWAY, 12.5, MUTED).mx(14.).mt(14.).mb(4.))
            .child(item)
    } else {
        item
    })
}

pub(super) fn view(model: &Model, note: &VaultNote, reduced: bool) -> El {
    let graph = model.graph();
    let notes = model.vault.notes();
    let mut panel = chart::panel().label(format!("Graph of notes linked to {}", note.title));
    for &(a, b) in &graph.edges {
        panel = panel.child(chart::edge(a, b));
    }
    panel = panel.child(
        chart::node(CENTER, reduced)
            .key("active-note")
            .child(caption(&note.title, 11., SUB).max_w(120.).truncate()),
    );
    for (i, &node) in graph.nodes.iter().enumerate() {
        let Some(dest) = notes.get(node.note) else {
            continue;
        };
        panel = panel.child(open(
            chart::node(i + 1, reduced)
                .key(format!("graph-note-{}", node.note))
                .label(describe(notes, node, &dest.title))
                .help(dest.title.clone())
                .child(caption(&dest.title, 11., SUB).max_w(100.).truncate()),
            node.note,
        ));
    }
    let mut list = scroll();
    if !graph.overflow.is_empty() {
        list = list.child(super::rows(
            "overflow-rows",
            graph.overflow.len(),
            NOTE_ROW,
            overflow_row,
        ));
    }
    if graph.nodes.is_empty() {
        list = list.child(small(NO_LINKS).ml(14.));
    }
    col()
        .grow(1.)
        .min_h(0.)
        .label(super::GRAPH)
        .role("list")
        .focus_group()
        .focus_group_axis(FocusGroupAxis::Both)
        .child(panel)
        .child(list)
}

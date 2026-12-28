use krad_extensions::api::view::{Badge, Expansion, ItemAction, TreeItem, ViewEvent};
use krad_extensions::api::{Icon, NodeKey};
use std::collections::HashMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Shown {
    Leaf,
    Closed,
    Open,
}

#[derive(Clone, Debug, PartialEq)]
pub(super) struct TreeRow {
    pub(super) key: NodeKey,
    pub(super) depth: u16,
    pub(super) label: String,
    pub(super) description: Option<String>,
    pub(super) icon: Option<Icon>,
    pub(super) badge: Option<Badge>,
    pub(super) shown: Shown,
    pub(super) actions: Vec<ItemAction>,
    pub(super) menu: Vec<ItemAction>,
}

type Turned = HashMap<NodeKey, bool>;

fn shown(item: &TreeItem, turned: &Turned) -> Shown {
    if item.expansion == Expansion::Leaf {
        return Shown::Leaf;
    }
    let is_open = turned
        .get(&item.key)
        .copied()
        .unwrap_or(item.expansion == Expansion::Expanded);
    if is_open {
        Shown::Open
    } else {
        Shown::Closed
    }
}

fn push_rows(items: &[TreeItem], depth: u16, turned: &Turned, rows: &mut Vec<TreeRow>) {
    for item in items {
        let shown = shown(item, turned);
        rows.push(TreeRow {
            key: item.key.clone(),
            depth,
            label: item.label.clone(),
            description: item.description.clone(),
            icon: item.icon,
            badge: item.badge.clone(),
            shown,
            actions: item.actions.clone(),
            menu: item.menu.clone(),
        });
        if shown == Shown::Open {
            push_rows(&item.children, depth.saturating_add(1), turned, rows);
        }
    }
}

#[derive(Default)]
pub(super) struct Tree {
    turned: Turned,
    pub(super) rows: Vec<TreeRow>,
}

impl Tree {
    pub(super) fn show(&mut self, items: &[TreeItem]) {
        self.rows.clear();
        push_rows(items, 0, &self.turned, &mut self.rows);
    }

    pub(super) fn turn(&mut self, item: &NodeKey) -> Option<ViewEvent> {
        let row = self.rows.iter().find(|row| row.key == *item)?;
        let item = item.clone();
        let (is_open, event) = match row.shown {
            Shown::Leaf => return None,
            Shown::Open => (false, ViewEvent::Collapse { item: item.clone() }),
            Shown::Closed => (true, ViewEvent::Expand { item: item.clone() }),
        };
        self.turned.insert(item, is_open);
        Some(event)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn labels(tree: &Tree) -> Vec<(u16, &str)> {
        let rows = tree.rows.iter();
        rows.map(|row| (row.depth, row.label.as_str())).collect()
    }

    #[test]
    fn a_turned_branch_keeps_its_state_when_the_program_sends_the_tree_again(
    ) -> Result<(), Box<dyn std::error::Error>> {
        let items: Vec<TreeItem> = serde_json::from_value(json!([
            {"key": "web", "label": "web", "expansion": "expanded", "children": [
                {"key": "nginx", "label": "nginx"}
            ]},
            {"key": "db", "label": "db", "expansion": "collapsed", "children": [
                {"key": "postgres", "label": "postgres"}
            ]}
        ]))?;
        let mut tree = Tree::default();
        tree.show(&items);
        assert_eq!(labels(&tree), [(0, "web"), (1, "nginx"), (0, "db")]);
        let (web, db, leaf) = ("web".parse()?, "db".parse()?, "nginx".parse()?);
        assert_eq!(tree.turn(&leaf), None);
        assert_eq!(tree.turn(&web), Some(ViewEvent::Collapse { item: web }));
        assert_eq!(tree.turn(&db), Some(ViewEvent::Expand { item: db }));
        tree.show(&items);
        assert_eq!(labels(&tree), [(0, "web"), (0, "db"), (1, "postgres")]);
        Ok(())
    }
}

use krad_extensions::api::protocol::{RowsResult, MAX_ROWS_PER_REQUEST};
use krad_extensions::api::view::{
    bounded, Element, ItemAction, ListRow, Node, TableRow, TextStyle,
};
use krad_extensions::api::NodeKey;
use std::collections::BTreeMap;
use std::ops::Range;

const FIRST_ROWS: u32 = 40;
const KEPT_AROUND: u32 = 2 * MAX_ROWS_PER_REQUEST;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct RowsRound(u64);

#[derive(Clone, Debug, PartialEq)]
pub(super) enum Row {
    List(ListRow),
    Table(TableRow),
}

impl Row {
    pub(super) fn nodes(&self) -> &[Node] {
        match self {
            Self::List(row) => std::slice::from_ref(&row.node),
            Self::Table(row) => &row.cells,
        }
    }

    pub(super) fn key(&self) -> &NodeKey {
        match self {
            Self::List(row) => &row.node.key,
            Self::Table(row) => &row.key,
        }
    }

    pub(super) fn menu(&self) -> &[ItemAction] {
        match self {
            Self::List(row) => &row.menu,
            Self::Table(row) => &row.menu,
        }
    }

    fn nodes_mut(&mut self) -> &mut [Node] {
        match self {
            Self::List(row) => std::slice::from_mut(&mut row.node),
            Self::Table(row) => &mut row.cells,
        }
    }

    fn drawable(mut self) -> Self {
        for node in self.nodes_mut() {
            if let Err(error) = bounded(node) {
                tracing::debug!(%error, "extension row refused");
                node.element = Element::Text {
                    text: String::new(),
                    style: TextStyle::default(),
                };
            }
        }
        self
    }
}

struct Kept {
    row: Row,
    round: RowsRound,
}

#[derive(Default)]
pub(super) struct Rows {
    kept: BTreeMap<u32, Kept>,
    asked: Vec<Range<u32>>,
    on_screen: Range<u32>,
    round: RowsRound,
}

impl Rows {
    pub(super) fn starting() -> Self {
        Self {
            on_screen: 0..FIRST_ROWS,
            ..Self::default()
        }
    }

    pub(super) fn get(&self, index: u32) -> Option<&Row> {
        self.kept.get(&index).map(|kept| &kept.row)
    }

    pub(super) fn nodes(&self) -> impl Iterator<Item = &Node> {
        self.kept.values().flat_map(|kept| kept.row.nodes())
    }

    pub(super) fn menu_of(&self, item: &NodeKey) -> Option<&[ItemAction]> {
        let mut rows = self.kept.values().map(|kept| &kept.row);
        Some(rows.find(|row| row.key() == item)?.menu())
    }

    fn is_known(&self, index: u32) -> bool {
        let is_fresh = |kept: &Kept| kept.round == self.round;
        self.kept.get(&index).is_some_and(is_fresh)
            || self.asked.iter().any(|asked| asked.contains(&index))
    }

    pub(super) fn look_at(&mut self, on_screen: Range<u32>) {
        self.on_screen = on_screen;
    }

    pub(super) fn missing(&mut self, count: u32) -> Option<(Range<u32>, RowsRound)> {
        let end = self.on_screen.end.min(count);
        let mut missing = (self.on_screen.start..end).filter(|index| !self.is_known(*index));
        let first = missing.next()?;
        let last = missing.next_back().unwrap_or(first);
        let wanted = first
            ..last
                .saturating_add(1)
                .min(first.saturating_add(MAX_ROWS_PER_REQUEST));
        self.asked.push(wanted.clone());
        Some((wanted, self.round))
    }

    pub(super) fn forget(&mut self) {
        self.round = RowsRound(self.round.0.wrapping_add(1));
        self.asked.clear();
    }

    pub(super) fn trim(&mut self, count: u32) {
        self.kept.retain(|index, _| *index < count);
    }

    fn near(&self) -> Range<u32> {
        let start = self.on_screen.start.saturating_sub(KEPT_AROUND);
        start..self.on_screen.end.saturating_add(KEPT_AROUND)
    }

    pub(super) fn keep(&mut self, round: RowsRound, start: u32, answer: Option<RowsResult>) {
        if round != self.round {
            return;
        }
        let rows: Vec<Row> = match answer {
            Some(RowsResult::List { rows }) => rows.into_iter().map(Row::List).collect(),
            Some(RowsResult::Table { rows }) => rows.into_iter().map(Row::Table).collect(),
            None => return,
        };
        self.asked.retain(|asked| asked.start != start);
        for (index, row) in (start..).zip(rows) {
            let row = row.drawable();
            self.kept.insert(index, Kept { row, round });
        }
        let near = self.near();
        self.kept.retain(|index, _| near.contains(index));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn answer(names: &[&str]) -> Result<RowsResult, serde_json::Error> {
        let rows: Vec<_> = names
            .iter()
            .map(|name| json!({"node": {"key": name, "type": "text", "text": name}}))
            .collect();
        serde_json::from_value(json!({"kind": "list", "rows": rows}))
    }

    #[test]
    fn only_rows_on_screen_that_nobody_asked_for_are_asked_for() -> Result<(), serde_json::Error> {
        let mut rows = Rows::default();
        rows.look_at(0..3);
        let (wanted, round) = rows.missing(10).unwrap_or_default();
        assert_eq!(wanted, 0..3);
        assert!(rows.missing(10).is_none());
        rows.keep(round, 0, Some(answer(&["a", "b", "c"])?));
        rows.look_at(2..6);
        assert_eq!(rows.missing(5).map(|(wanted, _)| wanted), Some(3..5));
        rows.look_at(0..u32::MAX);
        let (wanted, _) = rows.missing(u32::MAX).unwrap_or_default();
        assert_eq!(wanted, 5..5 + MAX_ROWS_PER_REQUEST);
        rows.trim(1);
        assert!(rows.get(0).is_some() && rows.get(1).is_none());
        Ok(())
    }

    #[test]
    fn an_answer_to_rows_that_changed_since_is_dropped() -> Result<(), serde_json::Error> {
        let mut rows = Rows::default();
        rows.look_at(0..1);
        let (_, old) = rows.missing(1).unwrap_or_default();
        rows.forget();
        let (wanted, new) = rows.missing(1).unwrap_or_default();
        assert_eq!(wanted, 0..1);
        rows.keep(old, 0, Some(answer(&["old"])?));
        assert!(rows.get(0).is_none());
        rows.keep(new, 0, Some(answer(&["new"])?));
        assert!(rows.get(0).is_some());
        rows.forget();
        assert!(rows.get(0).is_some());
        assert_eq!(rows.missing(1).map(|(wanted, _)| wanted), Some(0..1));
        Ok(())
    }
}

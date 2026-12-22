use super::{c, caption, row, El, Model, State, FG, MUTED, SELECTED};
use krad_domain::{note_links, outline};
use rune::Tx;

pub(super) const TITLE: &str = "note-heading-title";
const BUTTON_SIZE: f32 = 26.;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct Location {
    pub(super) note: usize,
    line: Option<usize>,
}

impl Location {
    pub(super) const fn top(note: usize) -> Self {
        Self { note, line: None }
    }

    pub(super) fn row(self, reader: &super::reader::Reader) -> Option<usize> {
        reader.source_row(self.line?)
    }
}

#[derive(Default, Debug)]
pub(super) struct History {
    back: Vec<Location>,
    forward: Vec<Location>,
}

fn slug(value: &str) -> String {
    value
        .replace("%20", " ")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join("-")
        .to_lowercase()
}

impl Model {
    pub(super) fn remap_headings(&mut self, position: usize, previous: &str) {
        let before = outline(previous);
        let after = outline(&self.vault.notes()[position].body);
        for location in self
            .history
            .back
            .iter_mut()
            .chain(&mut self.history.forward)
            .chain(&mut self.selected)
        {
            if location.note != position {
                continue;
            }
            location.line = location.line.and_then(|line| {
                let heading = before.iter().find(|old| old.line == line)?;
                after
                    .iter()
                    .find(|candidate| {
                        candidate.text == heading.text && candidate.level == heading.level
                    })
                    .map(|h| h.line)
            });
        }
    }

    pub(super) fn destination(&self, source: &str) -> Option<Location> {
        let path = &self.vault.notes().get(self.selected?.note)?.path;
        let reference = note_links(source).into_iter().next()?;
        let target = self.vault.resolve(path, &reference)?;
        let note = self.vault.position(target)?;
        let line = reference.heading.and_then(|heading| {
            let slugged = slug(&heading);
            let dest = &self.vault.notes()[note];
            outline(&dest.body)
                .into_iter()
                .find(|h| slug(&h.text) == slugged)
                .filter(|h| h.level != 1 || h.text != dest.title)
                .map(|h| h.line)
        });
        Some(Location { note, line })
    }

    pub(crate) fn open_match(&mut self, path: &str, line: Option<usize>, tx: &mut Tx) {
        let Some(index) = self.vault.position(path) else {
            return;
        };
        self.editing = false;
        self.visit(Location { note: index, line });
        self.reveal(tx);
    }
    pub(super) fn select(&mut self, position: usize) {
        self.visit(Location::top(position));
    }

    pub(super) fn visit(&mut self, destination: Location) {
        if self.selected == Some(destination) || destination.note >= self.vault.notes().len() {
            return;
        }
        if let Some(previous) = self.selected {
            self.history.back.push(previous);
        }
        self.history.forward.clear();
        self.show(destination);
    }

    pub(crate) fn can_navigate(&self, direction: Direction) -> bool {
        match direction {
            Direction::Back => !self.history.back.is_empty(),
            Direction::Forward => !self.history.forward.is_empty(),
        }
    }

    pub(crate) fn navigate_history(&mut self, direction: Direction, tx: &mut Tx) {
        self.step(direction);
        self.reveal(tx);
    }

    fn step(&mut self, direction: Direction) {
        let Some(current) = self.selected else { return };
        let History { back, forward } = &mut self.history;
        let (from, to) = match direction {
            Direction::Back => (back, forward),
            Direction::Forward => (forward, back),
        };
        if let Some(destination) = from.pop() {
            to.push(current);
            self.show(destination);
        }
    }

    pub(super) fn reveal(&self, tx: &mut Tx) {
        if let Some(location) = self.selected {
            tx.scroll_center_unless_visible_in_instant(
                super::tree::SCROLL,
                self.vault.notes()[location.note].path.clone(),
            );
            tx.scroll_center_in_instant(
                reader_key(&self.vault.notes()[location.note].path),
                location
                    .line
                    .map_or_else(|| TITLE.to_owned(), |line| self.reader.source_key(line)),
            );
        }
    }
}

use krad_domain::NavigationStep as Direction;

fn arrow(direction: Direction, enabled: bool) -> El {
    let (name, symbol) = match direction {
        Direction::Back => ("Previous note", "‹"),
        Direction::Forward => ("Next note", "›"),
    };
    let button = row()
        .size(BUTTON_SIZE, BUTTON_SIZE)
        .center()
        .radius(5.)
        .child(caption(symbol, 18., if enabled { FG } else { MUTED }));
    if !enabled {
        return button;
    }
    button
        .key(name)
        .label(name)
        .role("button")
        .focusable(true)
        .hover_fill(c(SELECTED))
        .on_press(move |s: &mut State, tx: &mut Tx| {
            super::sync_editing(s);
            if let Some(model) = s.home.notes_mut() {
                model.navigate_history(direction, tx);
            }
        })
}

pub(super) fn arrows(model: &Model) -> Option<El> {
    if model.history.back.is_empty() && model.history.forward.is_empty() {
        return None;
    }
    Some(
        row()
            .child(arrow(Direction::Back, !model.history.back.is_empty()))
            .child(arrow(Direction::Forward, !model.history.forward.is_empty())),
    )
}

pub(super) fn heading_key(line: usize) -> String {
    format!("note-heading-{line}")
}

pub(super) fn reader_key(path: &str) -> String {
    format!("note-reader-{path}")
}

pub(super) fn outline_item(el: El, note: usize, line: Option<usize>) -> El {
    el.focusable(true)
        .hover_fill(c(SELECTED))
        .on_press(move |state: &mut State, tx: &mut Tx| {
            if let Some(model) = state.home.notes_mut() {
                model.editing = false;
                model.visit(Location { note, line });
                model.reveal(tx);
            }
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    use krad_domain::{Note, VaultIndex};
    #[test]
    fn internal_routes_track_aliases_headings_and_history_branches() {
        let mut model = Model {
            vault: VaultIndex::new([
                ("a.md".into(), Note::parse("# First\n[[folder/b|Second]]")),
                (
                    "folder/b.md".into(),
                    Note::parse("# Second\n## API Details\n[First](../a.md)"),
                ),
                ("z.md".into(), Note::parse("# Last")),
            ])
            .into(),
            ..Model::default()
        };
        model.select(0);
        let target = Location {
            note: 1,
            line: Some(1),
        };
        assert_eq!(
            model.destination("[[folder/b#API Details|Read]]"),
            Some(target)
        );
        model.visit(target);
        assert_eq!(
            model.destination("[First](../a.md)"),
            Some(Location::top(0))
        );
        assert_eq!(model.destination("[Details](#api-details)"), Some(target));
        assert_eq!(model.destination("[external](https://example.com)"), None);
        assert_eq!(model.destination("[escape](../../a.md)"), None);
        assert_eq!(model.destination("[[Missing]]"), None);
        model.visit(target);
        model.step(Direction::Back);
        assert_eq!(model.selected, Some(Location::top(0)));
        model.reload_saved(
            std::path::Path::new("docs/notes/folder/b.md"),
            "# Second\n\n## API Details",
        );
        model.step(Direction::Forward);
        assert_eq!(
            model.selected,
            Some(Location {
                note: 1,
                line: Some(2)
            })
        );
        model.step(Direction::Back);
        model.select(2);
        model.step(Direction::Forward);
        assert_eq!(model.selected, Some(Location::top(2)));
    }
}

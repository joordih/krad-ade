use super::{VaultNote, PATH_SEPARATOR};
use std::collections::HashMap;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct Lookup {
    paths: HashMap<String, usize>,
    names: HashMap<String, Vec<usize>>,
    aliases: HashMap<String, Vec<usize>>,
    filenames: HashMap<String, Vec<usize>>,
}

fn filename(path: &str) -> String {
    path.rsplit(PATH_SEPARATOR)
        .next()
        .unwrap_or(path)
        .to_lowercase()
}

impl Lookup {
    pub(super) fn new(notes: &[VaultNote]) -> Self {
        let mut lookup = Self::default();
        for (index, note) in notes.iter().enumerate() {
            lookup.paths.entry(note.path.clone()).or_insert(index);
            lookup
                .filenames
                .entry(filename(&note.path))
                .or_default()
                .push(index);
            lookup
                .names
                .entry(note.stem().to_ascii_lowercase())
                .or_default()
                .push(index);
            for alias in &note.aliases {
                lookup
                    .aliases
                    .entry(alias.to_ascii_lowercase())
                    .or_default()
                    .push(index);
            }
        }
        lookup
    }

    pub(super) fn replace_aliases(&mut self, index: usize, old: &[String], new: &[String]) {
        if old == new {
            return;
        }
        for alias in old {
            let key = alias.to_ascii_lowercase();
            if let Some(matches) = self.aliases.get_mut(&key) {
                matches.retain(|&i| i != index);
                if matches.is_empty() {
                    self.aliases.remove(&key);
                }
            }
        }
        for alias in new {
            let matches = self.aliases.entry(alias.to_ascii_lowercase()).or_default();
            let at = matches.partition_point(|&i| i < index);
            matches.insert(at, index);
        }
    }

    pub(super) fn position(&self, path: &str) -> Option<usize> {
        self.paths.get(path).copied()
    }

    pub(super) fn suffix<'a>(&self, notes: &'a [VaultNote], wanted: &str) -> Option<&'a str> {
        let suffix = format!("{PATH_SEPARATOR}{}", wanted.to_lowercase());
        self.filenames
            .get(&filename(wanted))?
            .iter()
            .map(|&i| notes[i].path.as_str())
            .find(|path| {
                path.eq_ignore_ascii_case(wanted) || path.to_lowercase().ends_with(&suffix)
            })
    }

    pub(super) fn named<'a>(
        &self,
        notes: &'a [VaultNote],
        from_folder: &str,
        name: &str,
    ) -> Option<&'a str> {
        let key = name.to_ascii_lowercase();
        self.names
            .get(&key)
            .or_else(|| self.aliases.get(&key))?
            .iter()
            .map(|&i| &notes[i])
            .min_by_key(|note| {
                (
                    note.folder() != from_folder,
                    note.path.matches(PATH_SEPARATOR).count(),
                    note.path.as_str(),
                )
            })
            .map(|note| note.path.as_str())
    }
}

use super::{Action, Entry, Model};
use crate::{runtime::bridge::files::Project, ui::Load, Page, State};
use krad_domain::VaultIndex;
use rune::Tx;
use std::{
    sync::{Arc, Weak},
    time::{Duration, Instant},
};

const DELAY: Duration = Duration::from_millis(180);
const TITLES: usize = 8;
const LINES: usize = 20;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Hit {
    project: Project,
    path: String,
    line: Option<usize>,
}

#[derive(Default)]
pub(super) struct Search {
    after: Option<Instant>,
    active: Arc<()>,
    project: Option<Project>,
    index: Weak<VaultIndex>,
    results: Load<Vec<Entry>>,
}

impl Search {
    pub(super) fn reset(&mut self, query: &str) {
        *self = Self {
            after: query.trim().chars().nth(1).map(|_| Instant::now() + DELAY),
            ..Self::default()
        };
    }

    pub(super) fn entries(&self) -> &[Entry] {
        if let Load::Ready(entries) = &self.results {
            entries
        } else {
            &[]
        }
    }

    pub(super) fn busy(&self) -> bool {
        matches!(self.results, Load::Pending(_))
    }

    fn clear(&mut self) -> bool {
        if self.project.take().is_none() {
            return false;
        }
        self.results = Load::Idle;
        self.active = Arc::default();
        self.index = Weak::new();
        true
    }
}

impl Model {
    pub(crate) fn wants_notes(&self, tx: &mut Tx) -> bool {
        if !self.wants_files() {
            return false;
        }
        let Some(after) = self.notes.after else {
            return false;
        };
        let delay = after.saturating_duration_since(Instant::now());
        if !delay.is_zero() {
            tx.wake_after(delay);
            return false;
        }
        true
    }

    pub(crate) fn poll_notes(&mut self, home: &crate::shell::Model, tx: &mut Tx) -> bool {
        if !self.wants_notes(tx) {
            return self.notes.clear();
        }
        let (Some((project, _)), Some(notes)) = (home.project_files(), home.notes()) else {
            return self.notes.clear();
        };
        let index = notes.index();
        if self.notes.project.as_ref() != Some(&project)
            || !self.notes.index.ptr_eq(&Arc::downgrade(index))
        {
            self.notes.clear();
            self.notes.project = Some(project.clone());
            self.notes.index = Arc::downgrade(index);
            let vault = index.clone();
            let query = self.query.text.trim().to_lowercase();
            let active = Arc::downgrade(&self.notes.active);
            self.notes
                .results
                .start(move || Ok(search(&vault, &project, &query, &active)));
            tx.request_poll();
            return true;
        }
        let changed = self.notes.results.poll(tx);
        if changed {
            self.hover = None;
        }
        changed
    }
}

fn search(vault: &VaultIndex, project: &Project, query: &str, active: &Weak<()>) -> Vec<Entry> {
    let mut entries = Vec::new();
    let action = |path: &str, line| {
        Action::Note(Hit {
            project: project.clone(),
            path: path.into(),
            line,
        })
    };
    for note in vault.find(query, TITLES) {
        entries.push(Entry {
            group: "Notes",
            title: note.title.clone(),
            subtitle: note.path.clone(),
            marks: Vec::new(),
            badge: None,
            shortcut: "",
            action: action(&note.path, None),
        });
    }
    let limit = entries.len() + LINES;
    for note in vault.notes() {
        if active.strong_count() == 0 {
            return Vec::new();
        }
        for (line, text) in note.body.lines().enumerate() {
            let Some((title, marks)) = excerpt(text.trim(), query) else {
                continue;
            };
            entries.push(Entry {
                group: "In notes",
                title,
                subtitle: format!("{} · {}", note.path, line + 1),
                marks,
                badge: None,
                shortcut: "",
                action: action(&note.path, Some(line)),
            });
            if entries.len() == limit {
                return entries;
            }
        }
    }
    entries
}

fn excerpt(text: &str, query: &str) -> Option<(String, Vec<std::ops::Range<usize>>)> {
    let lower = text.to_lowercase();
    let pos = lower.find(query)?;
    let mut bytes = 0;
    let mut start = 0;
    let mut end = 0;
    for (offset, ch) in text.char_indices() {
        if bytes <= pos {
            start = offset;
        }
        bytes += ch.to_lowercase().map(char::len_utf8).sum::<usize>();
        if bytes >= pos + query.len() {
            end = offset + ch.len_utf8();
            break;
        }
    }
    let prefix = text[..start]
        .char_indices()
        .rev()
        .nth(35)
        .map_or(0, |(i, _)| i);
    let mut title = if prefix > 0 {
        String::from("…")
    } else {
        String::new()
    };
    title.push_str(&text[prefix..start]);
    let first = title.len();
    title.push_str(&text[start..end]);
    let marks = std::iter::once(first..title.len()).collect();
    title.extend(text[end..].chars().take(80));
    Some((title, marks))
}

pub(crate) fn show(s: &mut State, hit: &Hit, tx: &mut Tx) {
    s.palette.close();
    if !s
        .home
        .project_files()
        .is_some_and(|(project, _)| project == hit.project)
    {
        return;
    }
    s.home.navigate(Page::Notes);
    if let Some(model) = s.home.notes_mut() {
        model.open_match(&hit.path, hit.line, tx);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn bounded_hits_include_aliases_and_ignore_cancelled_searches() {
        let project = Project {
            environment: "local".into(),
            root: std::env::temp_dir(),
            host: krad_domain::Host::Local,
        };
        let index = VaultIndex::new((0..7077).map(|i| {
            (
                format!("docs/{i}.md"),
                krad_domain::Note::parse(
                    "---\naliases: [Borealis]\n---\n# Memo\n\nThe aurora borealis",
                ),
            )
        }));
        let active = Arc::new(());
        let weak = Arc::downgrade(&active);
        let entries = search(&index, &project, "borealis", &weak);
        assert_eq!(
            entries.iter().filter(|e| e.group == "Notes").count(),
            TITLES
        );
        assert_eq!(entries.len(), TITLES + LINES);
        drop(active);
        assert_eq!(search(&index, &project, "borealis", &weak), Vec::new());
    }
}

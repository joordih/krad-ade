use super::{group_badge, view_entries, Action, Entry, Environment, Model, Outcome};
use std::rc::Rc;

pub(super) enum Sessions {
    All(Vec<usize>),
    Matches(Rc<Vec<(usize, usize)>>),
}

impl Sessions {
    fn all(env: Option<&Environment>) -> Self {
        let groups = env.into_iter().flat_map(|env| &env.groups);
        let mut end = 0;
        Self::All(
            groups
                .map(|group| {
                    end += group.sessions.len();
                    end
                })
                .collect(),
        )
    }
    fn len(&self) -> usize {
        match self {
            Self::All(ends) => ends.last().copied().unwrap_or_default(),
            Self::Matches(hits) => hits.len(),
        }
    }

    fn position(&self, index: usize) -> Option<(usize, usize)> {
        match self {
            Self::All(ends) => {
                let group = ends.partition_point(|&end| end <= index);
                if group == ends.len() {
                    return None;
                }
                let first = group.checked_sub(1).map_or(0, |prev| ends[prev]);
                Some((group, index - first))
            }
            Self::Matches(hits) => hits.get(index).copied(),
        }
    }
}

pub(super) struct Results {
    sessions: Sessions,
    other: Vec<Entry>,
}

impl Results {
    pub(super) fn new(model: &Model, env: Option<&Environment>) -> Rc<Self> {
        let hits = model
            .chat
            .as_ref()
            .map_or_else(Vec::new, super::chat::Search::entries);
        if model.chat.as_ref().is_some_and(|chat| chat.all) {
            return Rc::new(Self {
                sessions: Sessions::Matches(Rc::default()),
                other: hits,
            });
        }
        let needle = model.query.text.trim().to_lowercase();
        let mut other = view_entries(env, &needle, model.platform);
        other.extend(
            model
                .workspace
                .iter()
                .filter(|item| {
                    super::view_matches(&item.title, &item.subtitle, item.shortcut, &needle)
                })
                .cloned(),
        );
        other.extend(model.files.entries());
        other.extend(model.notes.entries().iter().cloned());
        other.extend(hits);
        Rc::new(Self {
            sessions: match env {
                Some(env) if !needle.is_empty() => {
                    Sessions::Matches(model.matches.find(env, &needle))
                }
                _ => Sessions::all(env),
            },
            other,
        })
    }

    pub(super) fn len(&self) -> usize {
        self.sessions.len() + self.other.len()
    }

    pub(super) fn entry(&self, env: Option<&Environment>, index: usize) -> Option<Entry> {
        if let Some((group, session)) = self.sessions.position(index) {
            let project = env?.groups.get(group)?;
            let chat = project.sessions.get(session)?;
            return Some(Entry {
                marks: Vec::new(),
                group: "Sessions",
                badge: Some(group_badge(&project.name)),
                title: chat.title.clone(),
                subtitle: if project.name.is_empty() {
                    chat.detail.clone()
                } else {
                    project.name.clone()
                },
                shortcut: "",
                action: Action::Run(Outcome::OpenSession { group, session }),
            });
        }
        self.other
            .get(index.checked_sub(self.sessions.len())?)
            .cloned()
    }

    pub(super) fn groups(&self) -> Vec<(&'static str, usize)> {
        let mut groups = Vec::new();
        if self.sessions.len() > 0 {
            groups.push(("Sessions", 0));
        }
        for (i, entry) in self.other.iter().enumerate() {
            if groups.last().is_none_or(|(name, _)| *name != entry.group) {
                groups.push((entry.group, self.sessions.len() + i));
            }
        }
        groups
    }
}

use super::{empty, project, session_row, GAP};
use crate::{
    runtime::profile::{Environment, Group},
    shell::Model,
};
use krad_domain::WorkerNest;
use nesting::Nesting;
use rune::{el, El};
use std::rc::Rc;

mod nesting;

pub(super) type Place = (usize, usize);

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(super) enum Listed {
    Own { group: usize, count: usize },
    Nested(Rc<[Place]>),
}

impl Listed {
    pub(super) fn len(&self) -> usize {
        match self {
            Self::Own { count, .. } => *count,
            Self::Nested(places) => places.len(),
        }
    }

    pub(super) fn get(&self, row: usize) -> Option<Place> {
        match self {
            Self::Own { group, count } => (row < *count).then_some((*group, row)),
            Self::Nested(places) => places.get(row).copied(),
        }
    }

    pub(super) fn places(&self) -> impl Iterator<Item = Place> + '_ {
        (0..self.len()).filter_map(|row| self.get(row))
    }

    pub(super) fn holds(&self, place: Place) -> bool {
        match self {
            Self::Own { group, count } => place.0 == *group && place.1 < *count,
            Self::Nested(places) => places.contains(&place),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Slot {
    Project,
    Session(usize),
    Empty,
    Spacer,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Showing {
    Open,
    Folded,
    Hidden,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
struct GroupRows {
    start: usize,
    sessions: Listed,
    showing: Showing,
}

impl GroupRows {
    fn shown(&self) -> usize {
        match self.showing {
            Showing::Open => self.sessions.len().max(1),
            Showing::Folded | Showing::Hidden => 0,
        }
    }

    fn rows(&self) -> usize {
        match self.showing {
            Showing::Open | Showing::Folded => self.shown() + 2,
            Showing::Hidden => 0,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(super) struct Rail {
    groups: Rc<[GroupRows]>,
    pub(super) count: usize,
}

fn is_for_workers(nest: &WorkerNest, group: &Group) -> bool {
    group.id.is_some_and(|id| nest.groups.contains(&id))
}

impl Rail {
    pub(super) fn new(
        env: &Environment,
        nest: Option<&WorkerNest>,
        is_folded: impl Fn(&Group) -> bool,
    ) -> Self {
        let nesting = nest.map(|nest| Nesting::new(env, nest));
        let mut count = 0;
        let groups = env
            .groups
            .iter()
            .enumerate()
            .map(|(at, group)| {
                let own = group.sessions.len();
                let sessions = nesting
                    .as_ref()
                    .and_then(|nesting| nesting.placed(at, own))
                    .map_or(
                        Listed::Own {
                            group: at,
                            count: own,
                        },
                        Listed::Nested,
                    );
                let is_hidden =
                    sessions.len() == 0 && nest.is_some_and(|nest| is_for_workers(nest, group));
                let showing = match (is_hidden, is_folded(group)) {
                    (true, _) => Showing::Hidden,
                    (false, true) => Showing::Folded,
                    (false, false) => Showing::Open,
                };
                let rows = GroupRows {
                    start: count,
                    sessions,
                    showing,
                };
                count += rows.rows();
                rows
            })
            .collect();
        Self { groups, count }
    }

    pub(super) fn slot(&self, row: usize) -> Option<(usize, Slot)> {
        let group = self
            .groups
            .partition_point(|rows| rows.start <= row)
            .checked_sub(1)?;
        let rows = &self.groups[group];
        let local = row - rows.start;
        let slot = match local {
            0 => Slot::Project,
            _ if local > rows.shown() => Slot::Spacer,
            _ if rows.sessions.len() == 0 => Slot::Empty,
            _ => Slot::Session(local - 1),
        };
        Some((group, slot))
    }

    pub(super) fn key(&self, row: usize) -> String {
        match self.slot(row) {
            Some((group, Slot::Project)) => format!("project-{group}-header"),
            Some((group, Slot::Session(index))) => {
                let (home, at) = self.groups[group]
                    .sessions
                    .get(index)
                    .unwrap_or((group, index));
                format!("project-{home}-session-{at}")
            }
            Some((group, Slot::Empty)) => format!("project-{group}-empty"),
            Some((group, Slot::Spacer)) => format!("project-{group}-gap"),
            None => format!("rail-row-{row}"),
        }
    }

    pub(super) fn build(&self, m: &Model, row: usize) -> El {
        let (Some(env), Some((group, slot))) = (m.environment(), self.slot(row)) else {
            return el();
        };
        let sessions = &self.groups[group].sessions;
        match slot {
            Slot::Project => env
                .groups
                .get(group)
                .map_or_else(el, |item| project(m, env, (group, item), sessions)),
            Slot::Session(index) => session_row(m, env, sessions, index),
            Slot::Empty => empty(group),
            Slot::Spacer => el().h(GAP),
        }
    }
}

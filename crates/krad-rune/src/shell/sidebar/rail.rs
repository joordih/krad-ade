use super::{empty, project, session_row, GAP};
use crate::{
    runtime::profile::{Environment, Group},
    shell::Model,
};
use rune::{el, El};
use std::rc::Rc;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Slot {
    Project,
    Session(usize),
    Empty,
    Spacer,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
struct GroupRows {
    start: usize,
    sessions: usize,
    is_folded: bool,
}

impl GroupRows {
    fn shown(self) -> usize {
        if self.is_folded {
            0
        } else {
            self.sessions.max(1)
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(super) struct Rail {
    groups: Rc<[GroupRows]>,
    pub(super) count: usize,
}

impl Rail {
    pub(super) fn new(env: &Environment, is_folded: impl Fn(&Group) -> bool) -> Self {
        let mut count = 0;
        let groups = env
            .groups
            .iter()
            .map(|group| {
                let rows = GroupRows {
                    start: count,
                    sessions: group.sessions.len(),
                    is_folded: is_folded(group),
                };
                count += rows.shown() + 2;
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
        let rows = self.groups[group];
        let local = row - rows.start;
        let slot = match local {
            0 => Slot::Project,
            _ if local > rows.shown() => Slot::Spacer,
            _ if rows.sessions == 0 => Slot::Empty,
            _ => Slot::Session(local - 1),
        };
        Some((group, slot))
    }

    pub(super) fn key(&self, row: usize) -> String {
        match self.slot(row) {
            Some((group, Slot::Project)) => format!("project-{group}-header"),
            Some((group, Slot::Session(index))) => format!("project-{group}-session-{index}"),
            Some((group, Slot::Empty)) => format!("project-{group}-empty"),
            Some((group, Slot::Spacer)) => format!("project-{group}-gap"),
            None => format!("rail-row-{row}"),
        }
    }

    pub(super) fn build(&self, m: &Model, row: usize) -> El {
        let (Some(env), Some((group, slot))) = (m.environment(), self.slot(row)) else {
            return el();
        };
        match slot {
            Slot::Project => env
                .groups
                .get(group)
                .map_or_else(el, |item| project(m, env, group, item)),
            Slot::Session(index) => session_row(m, env, group, index),
            Slot::Empty => empty(group),
            Slot::Spacer => el().h(GAP),
        }
    }
}

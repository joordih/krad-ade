use super::{Model, Query, FIELD, INPUT_KEY};
use crate::{
    runtime::profile::{Environment, Group, Session},
    State,
};
use krad_domain::{NodeKind, TerminalId};
use rune::Tx;

pub(crate) const INPUT: &str = "split-command";
pub(crate) const SEARCH: &str = "split-query";

#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub(super) enum Slot {
    #[default]
    Main,
    Split,
}

impl Slot {
    pub(super) fn model(self, s: &mut State) -> &mut Model {
        match self {
            Self::Main => &mut s.home.detail.terminal,
            Self::Split => &mut s.home.detail.split.terminal,
        }
    }

    pub(super) fn views(self, s: &mut State) -> &mut usize {
        match self {
            Self::Main => &mut s.home.terminal_views,
            Self::Split => &mut s.home.split_views,
        }
    }

    pub(super) fn key(self, normal: &'static str, split: &'static str) -> &'static str {
        match self {
            Self::Main => normal,
            Self::Split => split,
        }
    }

    pub(super) fn input(self) -> &'static str {
        self.key(INPUT_KEY, INPUT)
    }
    pub(super) fn field(self) -> &'static str {
        self.key(FIELD, SEARCH)
    }
    pub(super) fn output(self) -> &'static str {
        self.key("terminal-output", "split-output")
    }
    pub(super) fn line(self, i: usize) -> String {
        let prefix = self.key("terminal-line", "split-line");
        format!("{prefix}-{i}")
    }
}

pub(crate) struct Split {
    pub(crate) pane: Option<TerminalId>,
    pub(crate) editor: Option<TerminalId>,
    pub(crate) terminal: Model,
    pub(crate) start: bool,
}

impl Default for Split {
    fn default() -> Self {
        Self {
            pane: None,
            editor: None,
            terminal: Model {
                slot: Slot::Split,
                ..Model::default()
            },
            start: false,
        }
    }
}

impl super::super::Model {
    pub(crate) fn end_editor_split(&mut self) {
        if self.split.editor.take().is_some() {
            self.split.start = false;
            self.split.terminal.disconnect();
        }
    }

    pub(crate) fn split_index(&self, session: &Session) -> Option<usize> {
        let id = self.split.editor.or(self.split.pane)?;
        let i = session
            .panes
            .iter()
            .position(|p| p.id == id && p.kind == NodeKind::Terminal && !p.cloud)?;
        let primary = if self.split.editor.is_some() {
            self.shell(session)
        } else {
            self.active(session)
        };
        (!self.hidden.contains(&id) && primary != Some(i)).then_some(i)
    }

    pub(crate) fn poll_split(
        &mut self,
        host: &krad_domain::Host,
        env: &Environment,
        group: &Group,
        session: &Session,
        open: impl FnOnce(Query) -> bool,
        tx: &mut Tx,
    ) -> bool {
        let Some(i) = self.split_index(session) else {
            self.split.terminal.disconnect();
            return false;
        };
        let pane = &session.panes[i];
        let target = Self::terminal_target(host, env, group, session, Some(i));
        let model = &mut self.split.terminal;
        let mut changed = false;
        if let Some(query) = model.sync_target(target) {
            changed = true;
            if !open(query) {
                model.unavailable();
            }
        }
        changed |= model.poll(tx);
        if self.split.start && model.status != super::Status::Connecting {
            self.split.start = false;
            if model.connected() {
                model.start_shell();
                tx.focus(INPUT, false);
                changed = true;
            }
        }
        changed | model.poll_search(&pane.lines, tx)
    }
}

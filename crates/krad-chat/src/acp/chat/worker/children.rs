use std::collections::HashMap;
use std::path::{Path, PathBuf};
use tracing::debug;

use crate::acp::chat::output::OutputLog;
use crate::acp::ids::{SessionId, ToolCallId};
use crate::acp::update::{Patch, StateUpdate, SubagentState, SubagentStopReason, SubagentUpdate};

const SUBAGENT_NAME: &str = "Subagent";
const SUMMARY_SEPARATOR: &str = " · ";
const RUNNING: &str = "Running";
const WAITING: &str = "Waiting for you";
const FINISHED: &str = "Finished";
const STOPPED: &str = "Stopped";
const FAILED: &str = "Failed";
const UNKNOWN: &str = "Unknown";

#[derive(Debug)]
pub(super) struct Child {
    pub(super) parent: SessionId,
    pub(super) title: Option<String>,
    pub(super) description: Option<String>,
    pub(super) cancel: bool,
    pub(super) state: Option<StateUpdate>,
    pub(super) cwd: Option<PathBuf>,
    pub(super) additional_directories: Option<Vec<String>>,
    pub(super) log: OutputLog,
    pub(super) pending_output: bool,
    pub(super) current_message: Option<String>,
    pub(super) tools: HashMap<ToolCallId, String>,
}

impl Child {
    fn new(parent: SessionId) -> Self {
        Self {
            parent,
            title: None,
            description: None,
            cancel: false,
            state: None,
            cwd: None,
            additional_directories: None,
            log: OutputLog::default(),
            pending_output: false,
            current_message: None,
            tools: HashMap::new(),
        }
    }

    pub(super) fn push_line(&mut self, piece: &str) {
        if !self.log.is_empty() {
            self.log.push("\n");
        }
        self.log.push(piece);
    }

    pub(super) fn push_text(&mut self, piece: &str) {
        self.log.push(piece);
        self.pending_output = true;
    }

    pub(super) fn label(&self, id: &SessionId) -> String {
        self.title
            .as_deref()
            .map(str::trim)
            .filter(|title| !title.is_empty())
            .map_or_else(|| id.0.clone(), str::to_owned)
    }

    fn name(&self) -> String {
        self.title
            .as_deref()
            .map(str::trim)
            .filter(|title| !title.is_empty())
            .map_or_else(|| SUBAGENT_NAME.to_owned(), str::to_owned)
    }

    fn summary(&self) -> String {
        let description = self
            .description
            .as_deref()
            .map(str::trim)
            .filter(|description| !description.is_empty());
        let state = state_word(self.state.as_ref());
        match (description, state) {
            (None, None) => String::new(),
            (Some(description), None) => description.to_owned(),
            (None, Some(state)) => state,
            (Some(description), Some(state)) => format!("{description}{SUMMARY_SEPARATOR}{state}"),
        }
    }

    fn cancellable_idle(&self) -> bool {
        matches!(
            &self.state,
            Some(StateUpdate {
                state: SubagentState::Idle,
                stop_reason: Some(SubagentStopReason::Cancelled),
                ..
            })
        )
    }

    fn active(&self) -> bool {
        matches!(
            self.state.as_ref().map(|state| &state.state),
            Some(SubagentState::Running | SubagentState::RequiresAction)
        )
    }
}

fn state_word(state: Option<&StateUpdate>) -> Option<String> {
    let state = state?;
    Some(match &state.state {
        SubagentState::Running => RUNNING.to_owned(),
        SubagentState::RequiresAction => WAITING.to_owned(),
        SubagentState::Unknown | SubagentState::Other(_) => UNKNOWN.to_owned(),
        SubagentState::Idle => match &state.stop_reason {
            None
            | Some(
                SubagentStopReason::EndTurn
                | SubagentStopReason::MaxTokens
                | SubagentStopReason::MaxTurnRequests
                | SubagentStopReason::Refusal,
            ) => FINISHED.to_owned(),
            Some(SubagentStopReason::Cancelled) => STOPPED.to_owned(),
            Some(SubagentStopReason::Error) => {
                let message = state
                    .error
                    .as_ref()
                    .map(|error| error.message.trim())
                    .filter(|message| !message.is_empty());
                message.map_or_else(
                    || FAILED.to_owned(),
                    |message| format!("{FAILED}: {message}"),
                )
            }
            Some(SubagentStopReason::Other(_)) => UNKNOWN.to_owned(),
        },
    })
}

#[derive(Debug)]
pub(super) struct Announced {
    pub(super) child: SessionId,
    pub(super) title: Option<String>,
    pub(super) name: String,
    pub(super) summary: String,
    pub(super) state_changed: bool,
    pub(super) cancelled: bool,
}

#[derive(Debug, Default)]
pub(super) struct Children {
    entries: HashMap<SessionId, Child>,
}

fn apply_patch<T>(slot: &mut Option<T>, patch: Patch<T>) {
    match patch {
        Patch::Unchanged => {}
        Patch::Cleared => *slot = None,
        Patch::Set(value) => *slot = Some(value),
    }
}

impl Children {
    pub(super) fn clear(&mut self) {
        self.entries.clear();
    }

    pub(super) fn knows(&self, id: &SessionId) -> bool {
        self.entries.contains_key(id)
    }

    pub(super) fn child(&self, id: &SessionId) -> Option<&Child> {
        self.entries.get(id)
    }

    pub(super) fn child_mut(&mut self, id: &SessionId) -> Option<&mut Child> {
        self.entries.get_mut(id)
    }

    pub(super) fn label(&self, id: &SessionId) -> Option<String> {
        self.entries.get(id).map(|child| child.label(id))
    }

    fn ancestor_contains(&self, parent: &SessionId, root: &SessionId, wanted: &SessionId) -> bool {
        let mut current = parent.clone();
        loop {
            if current == *wanted {
                return true;
            }
            if current == *root {
                return false;
            }
            let Some(child) = self.entries.get(&current) else {
                return false;
            };
            current = child.parent.clone();
        }
    }

    pub(super) fn announce(
        &mut self,
        root: &SessionId,
        parent: &SessionId,
        update: SubagentUpdate,
        historical: bool,
    ) -> Option<Announced> {
        let child_id = update.session_id.clone();
        if child_id == *parent {
            debug!("rejected a subagent announcement naming its own parent");
            return None;
        }
        if child_id == *root {
            debug!("rejected a subagent announcement for the root session");
            return None;
        }
        let is_new = if let Some(existing) = self.entries.get(&child_id) {
            if existing.parent != *parent {
                debug!("rejected a subagent announcement moving a child to another parent");
                return None;
            }
            false
        } else {
            if parent != root && !self.entries.contains_key(parent) {
                debug!("rejected a subagent announcement from an unknown parent");
                return None;
            }
            if self.ancestor_contains(parent, root, &child_id) {
                debug!("rejected a subagent announcement that would make a cycle");
                return None;
            }
            self.entries
                .insert(child_id.clone(), Child::new(parent.clone()));
            true
        };
        let child = self.entries.get_mut(&child_id)?;
        let old_state = child.state.clone();
        apply_patch(&mut child.title, update.title);
        apply_patch(&mut child.description, update.description);
        apply_patch(&mut child.cwd, update.cwd);
        apply_patch(
            &mut child.additional_directories,
            update.additional_directories,
        );
        if !historical {
            match update.capabilities {
                Patch::Unchanged => {}
                Patch::Cleared => child.cancel = false,
                Patch::Set(capabilities) => child.cancel = capabilities.cancel,
            }
            apply_patch(&mut child.state, update.state);
        }
        debug!(
            child = %child_id.0,
            new = is_new,
            cancel = child.cancel,
            additional = child.additional_directories.as_ref().map_or(0, Vec::len),
            "ACP subagent announced"
        );
        let state_changed = old_state != child.state;
        let cancelled = !historical && child.cancellable_idle();
        Some(Announced {
            child: child_id,
            title: child.title.clone(),
            name: child.name(),
            summary: child.summary(),
            state_changed,
            cancelled,
        })
    }

    pub(super) fn effective_cwd(
        &self,
        id: &SessionId,
        root: &SessionId,
        root_cwd: &Path,
    ) -> Option<PathBuf> {
        if id == root || !self.entries.contains_key(id) {
            return None;
        }
        let mut current = id.clone();
        loop {
            if current == *root {
                return Some(root_cwd.to_path_buf());
            }
            let Some(child) = self.entries.get(&current) else {
                return Some(root_cwd.to_path_buf());
            };
            if let Some(cwd) = &child.cwd {
                return Some(cwd.clone());
            }
            current = child.parent.clone();
        }
    }

    pub(super) fn drop_historical(&mut self) {
        for child in self.entries.values_mut() {
            child.state = None;
            child.cancel = false;
        }
    }

    pub(super) fn all_rows(&self) -> Vec<(SessionId, String, String)> {
        self.entries
            .iter()
            .map(|(id, child)| (id.clone(), child.name(), child.summary()))
            .collect()
    }

    pub(super) fn active_ids(&self) -> Vec<SessionId> {
        self.entries
            .iter()
            .filter(|(_, child)| child.active())
            .map(|(id, _)| id.clone())
            .collect()
    }

    pub(super) fn mark_unknown(&mut self, id: &SessionId) {
        let Some(child) = self.entries.get_mut(id) else {
            return;
        };
        if !child.active() {
            return;
        }
        child.state = Some(StateUpdate {
            state: SubagentState::Unknown,
            stop_reason: None,
            error: None,
        });
    }

    pub(super) fn row_text(&self, id: &SessionId) -> Option<(String, String)> {
        self.entries
            .get(id)
            .map(|child| (child.name(), child.summary()))
    }
}

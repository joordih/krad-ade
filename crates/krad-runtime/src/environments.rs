use krad_domain::{
    BudgetStatus, Edited, EnvironmentChange, EnvironmentData, EnvironmentEdit, EnvironmentName,
    Host, Layout, NodeEdit, NodeField, ResumeId, RuntimeState, SpendSettings, TerminalId,
    TerminalMeta, UsageReport,
};
use krad_protocol::{
    AgentRef, EnvironmentCommand, ErrorCode, EventKind, Problem, ProblemScope, Reply, RequestId,
    SpendingCrossed,
};
use krad_store::{config_dir, LayoutFile, LayoutOpening, LayoutWriter, OpenedLayout};
use std::path::PathBuf;
use std::sync::mpsc::SyncSender;

use crate::input::Input;
use crate::runtime::refused;

mod variants;

pub(crate) const UNKNOWN_ENVIRONMENT: &str = "this runtime has no environment of that name";

#[must_use]
pub fn layout_opening_state(
    OpenedLayout { layout, opening }: OpenedLayout,
    state_file: Option<PathBuf>,
) -> (Layout, EnvironmentsSetup, Vec<Problem>) {
    let readonly = matches!(
        opening,
        LayoutOpening::StateUnreadable { .. } | LayoutOpening::SingleFileFromNewerApp { .. }
    );
    let file = if readonly { None } else { state_file };
    let mut problems = Vec::new();
    match &opening {
        LayoutOpening::Empty | LayoutOpening::Read => {}
        LayoutOpening::Migrated { from, .. } => {
            tracing::info!(
                from,
                "split the layout into state and view files, kept the old one"
            );
        }
        LayoutOpening::MigratedUnsaved { from, error } => {
            tracing::warn!(from, %error, "could not save the split layout; the old file stays");
            problems.push(Problem {
                scope: ProblemScope::Runtime,
                code: ErrorCode::Unavailable,
                message: format!("Could not save the migrated layout from version {from}: {error}"),
            });
        }
        LayoutOpening::SingleFileFromNewerApp { version } => {
            tracing::warn!(version, "the layout is from a newer app; left untouched");
            problems.push(Problem {
                scope: ProblemScope::Runtime,
                code: ErrorCode::Invalid,
                message: format!(
                    "The state file came from a newer version ({version}); opened read-only without overwriting it."
                ),
            });
        }
        LayoutOpening::StateSetAside { .. } => {
            tracing::warn!("the state file could not be read; kept it aside and started empty");
            problems.push(Problem {
                scope: ProblemScope::Runtime,
                code: ErrorCode::Invalid,
                message: "The previous state file was unreadable; set it aside and started empty."
                    .to_owned(),
            });
        }
        LayoutOpening::StateUnreadable { error } => {
            tracing::error!(%error, "could not read the state file; it will not be written");
            problems.push(Problem {
                scope: ProblemScope::Runtime,
                code: ErrorCode::Unavailable,
                message: format!(
                    "Could not read the state file ({error}); opened read-only without saving changes."
                ),
            });
        }
    }
    let setup = EnvironmentsSetup {
        state: layout.state.clone(),
        file,
    };
    (layout, setup, problems)
}

#[derive(Clone, Debug, Default)]
pub struct EnvironmentsSetup {
    pub state: RuntimeState,
    pub file: Option<PathBuf>,
}

impl EnvironmentsSetup {
    #[must_use]
    pub fn in_config_folder(state: RuntimeState) -> Self {
        Self {
            state,
            file: config_dir().map(|dir| LayoutFile::State.path_in(&dir)),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Saving {
    Always,
    AfterClientEdits { armed: bool },
}

impl From<bool> for Saving {
    fn from(after_client_edits: bool) -> Self {
        if after_client_edits {
            Self::AfterClientEdits { armed: false }
        } else {
            Self::Always
        }
    }
}

impl Saving {
    fn arm(&mut self) {
        if let Self::AfterClientEdits { armed } = self {
            *armed = true;
        }
    }

    fn take_permission(&mut self) -> bool {
        match self {
            Self::Always => true,
            Self::AfterClientEdits { armed } => std::mem::take(armed),
        }
    }
}

#[derive(Debug)]
pub(crate) struct Environments {
    state: RuntimeState,
    writer: Option<LayoutWriter>,
    dirty: bool,
    saving: Saving,
}

pub(crate) struct UsageRecord {
    pub(crate) chat: TerminalId,
    pub(crate) report: UsageReport,
    pub(crate) spending: SpendSettings,
}

impl Environments {
    pub(crate) fn start(
        mut setup: EnvironmentsSetup,
        save_after_client_edits: bool,
        inbox: &SyncSender<Input>,
    ) -> Self {
        for environment in &mut setup.state.environments {
            environment.restart();
        }
        if !setup.state.unreadable.is_empty() {
            tracing::warn!(
                count = setup.state.unreadable.len(),
                "kept environments this version cannot read; they stay in the state file"
            );
        }
        let inbox = inbox.clone();
        let writer = setup.file.and_then(|file| {
            LayoutWriter::spawn_reporting(file, move |error| {
                if inbox
                    .send(Input::LayoutNotSaved(error.to_string()))
                    .is_err()
                {
                    tracing::trace!("the layout failed to save after the runtime stopped");
                }
            })
        });
        Self {
            state: setup.state,
            writer,
            dirty: false,
            saving: Saving::from(save_after_client_edits),
        }
    }

    pub(crate) fn execute(
        &mut self,
        command: EnvironmentCommand,
        request: RequestId,
        outbox: &mut Vec<EventKind>,
    ) -> Option<Reply> {
        let dirty_before = std::mem::take(&mut self.dirty);
        let reply = self.execute_command(command, request, outbox);
        if self.dirty {
            self.saving.arm();
        }
        self.dirty |= dirty_before;
        reply
    }

    fn execute_command(
        &mut self,
        command: EnvironmentCommand,
        request: RequestId,
        outbox: &mut Vec<EventKind>,
    ) -> Option<Reply> {
        let reply = match command {
            EnvironmentCommand::Open { environment } => {
                self.open(*environment, outbox);
                Reply::Accepted
            }
            EnvironmentCommand::Close { environment } => self.close(environment, outbox),
            EnvironmentCommand::Order { order } => {
                self.order(&order, outbox);
                Reply::Accepted
            }
            EnvironmentCommand::Change {
                environment,
                changes,
            } => self.change(environment, changes, outbox),
            EnvironmentCommand::RecordUsage {
                environment,
                chat,
                report,
                spending,
            } => self.record_usage(
                environment,
                &UsageRecord {
                    chat,
                    report,
                    spending,
                },
                Some(request),
                outbox,
            ),
            EnvironmentCommand::Unknown => return None,
        };
        Some(reply)
    }

    pub(crate) fn edit(
        &mut self,
        environment: EnvironmentName,
        edit: &EnvironmentEdit,
        answers: Option<RequestId>,
        outbox: &mut Vec<EventKind>,
    ) -> Option<Edited> {
        let Some(kept) = self.find_mut(&environment) else {
            if answers.is_some() {
                outbox.push(EventKind::EnvironmentChanged {
                    environment,
                    changes: Vec::new(),
                    answers,
                });
            }
            return None;
        };
        let (edited, changes) = kept.edit_with_changes(edit);
        if !changes.is_empty() {
            self.dirty = true;
            if answers.is_some() {
                self.saving.arm();
            }
        }
        if !changes.is_empty() || answers.is_some() {
            outbox.push(EventKind::EnvironmentChanged {
                environment,
                changes,
                answers,
            });
        }
        Some(edited)
    }

    pub(crate) fn keep_handoff(
        &mut self,
        chat: &AgentRef,
        target: krad_domain::AgentPreset,
        choice: krad_domain::ChatChoice,
        outbox: &mut Vec<EventKind>,
    ) {
        for field in [
            NodeField::Resume(None),
            NodeField::Harness(Some(target)),
            NodeField::Choice(choice),
            NodeField::Checkpoints(krad_domain::ChatCheckpoints::default()),
        ] {
            let edit = NodeEdit::Set {
                terminal: chat.terminal,
                field,
            };
            self.edit(chat.environment.clone(), &edit.into(), None, outbox);
        }
        self.saving.arm();
    }

    pub(crate) fn keep_chat_resume(
        &mut self,
        chat: &AgentRef,
        resume: &ResumeId,
        prompted: bool,
        outbox: &mut Vec<EventKind>,
    ) {
        if !prompted && self.saving != Saving::Always {
            return;
        }
        let Some(node) = self
            .data(&chat.environment)
            .and_then(|data| data.nodes.iter().find(|node| node.id == chat.terminal))
        else {
            return;
        };
        if node.resume.as_ref() == Some(resume) {
            return;
        }
        let kept = NodeEdit::Set {
            terminal: chat.terminal,
            field: NodeField::Resume(Some(resume.clone())),
        };
        self.edit(chat.environment.clone(), &kept.into(), None, outbox);
        self.saving.arm();
    }

    pub(crate) fn flush(&mut self) {
        if !self.dirty || !self.saving.take_permission() {
            return;
        }
        self.dirty = false;
        if let Some(writer) = &self.writer {
            writer.persist(&self.state);
        }
    }

    pub(crate) fn settle(&mut self, settled: impl FnOnce() + Send + 'static) {
        self.flush();
        match &self.writer {
            Some(writer) => writer.then(settled),
            None => settled(),
        }
    }

    pub(crate) fn snapshot(&self) -> Vec<EnvironmentData> {
        let mut environments = self.state.environments.clone();
        for environment in &mut environments {
            for meta in environment.meta.values_mut() {
                meta.scrollback.clear();
            }
        }
        environments
    }

    pub(crate) fn iter(&self) -> impl Iterator<Item = &EnvironmentData> {
        self.state.environments.iter()
    }

    pub(crate) fn knows(&self, name: &EnvironmentName) -> bool {
        self.state
            .environments
            .iter()
            .any(|environment| environment.name == *name)
    }

    pub(crate) fn host_of(&self, name: &EnvironmentName) -> Option<Host> {
        self.data(name).map(|environment| environment.host.clone())
    }

    pub(crate) fn data(&self, name: &EnvironmentName) -> Option<&EnvironmentData> {
        self.state
            .environments
            .iter()
            .find(|environment| environment.name == *name)
    }

    pub(crate) fn node_title(&self, node: &AgentRef) -> Option<String> {
        self.state
            .environments
            .iter()
            .find(|environment| environment.name == node.environment)?
            .nodes
            .iter()
            .find(|kept| kept.id == node.terminal)
            .map(|kept| kept.title.clone())
    }

    pub(crate) fn uses_host(&self, host: &Host) -> bool {
        self.state
            .environments
            .iter()
            .any(|environment| environment.host == *host)
    }

    fn find_mut(&mut self, name: &EnvironmentName) -> Option<&mut EnvironmentData> {
        self.state
            .environments
            .iter_mut()
            .find(|environment| environment.name == *name)
    }

    fn open(&mut self, environment: EnvironmentData, outbox: &mut Vec<EventKind>) {
        let heard = Box::new(environment.clone());
        match self.find_mut(&environment.name) {
            Some(kept) => *kept = environment,
            None => self.state.environments.push(environment),
        }
        self.dirty = true;
        outbox.push(EventKind::EnvironmentOpened { environment: heard });
    }

    fn close(&mut self, environment: EnvironmentName, outbox: &mut Vec<EventKind>) -> Reply {
        let before = self.state.environments.len();
        self.state
            .environments
            .retain(|kept| kept.name != environment);
        if self.state.environments.len() == before {
            return refused(ErrorCode::NotFound, UNKNOWN_ENVIRONMENT);
        }
        self.dirty = true;
        outbox.push(EventKind::EnvironmentClosed { environment });
        Reply::Accepted
    }

    fn order(&mut self, order: &[EnvironmentName], outbox: &mut Vec<EventKind>) {
        let rank = |name: &EnvironmentName| {
            order
                .iter()
                .position(|wanted| wanted == name)
                .unwrap_or(order.len())
        };
        let before: Vec<EnvironmentName> = self.names();
        self.state
            .environments
            .sort_by_key(|environment| rank(&environment.name));
        let after = self.names();
        if after == before {
            return;
        }
        self.dirty = true;
        outbox.push(EventKind::EnvironmentsOrdered { order: after });
    }

    fn names(&self) -> Vec<EnvironmentName> {
        self.state
            .environments
            .iter()
            .map(|environment| environment.name.clone())
            .collect()
    }

    fn change(
        &mut self,
        environment: EnvironmentName,
        changes: Vec<EnvironmentChange>,
        outbox: &mut Vec<EventKind>,
    ) -> Reply {
        let Some(kept) = self.find_mut(&environment) else {
            return refused(ErrorCode::NotFound, UNKNOWN_ENVIRONMENT);
        };
        let (owned, changes): (Vec<_>, Vec<_>) = changes
            .into_iter()
            .partition(EnvironmentChange::is_runtime_owned);
        if !owned.is_empty() {
            tracing::debug!(
                count = owned.len(),
                "a client changed fields the runtime owns; ignored"
            );
        }
        for change in &changes {
            kept.apply(change.clone());
        }
        if changes.is_empty() {
            return Reply::Accepted;
        }
        self.dirty = true;
        outbox.push(EventKind::EnvironmentChanged {
            environment,
            changes,
            answers: None,
        });
        Reply::Accepted
    }

    pub(crate) fn put_meta(
        &mut self,
        terminal: AgentRef,
        meta: TerminalMeta,
        outbox: &mut Vec<EventKind>,
    ) {
        let Some(kept) = self.find_mut(&terminal.environment) else {
            return;
        };
        if kept.meta.get(&terminal.terminal) == Some(&meta) {
            return;
        }
        kept.meta.insert(terminal.terminal, meta.clone());
        self.dirty = true;
        outbox.push(EventKind::EnvironmentChanged {
            environment: terminal.environment,
            changes: vec![EnvironmentChange::Meta {
                terminal: terminal.terminal,
                meta,
            }],
            answers: None,
        });
    }

    pub(crate) fn record_usage(
        &mut self,
        environment: EnvironmentName,
        record: &UsageRecord,
        request: Option<RequestId>,
        outbox: &mut Vec<EventKind>,
    ) -> Reply {
        let Some(kept) = self.find_mut(&environment) else {
            if request.is_some() {
                outbox.push(EventKind::EnvironmentChanged {
                    environment,
                    changes: Vec::new(),
                    answers: request,
                });
            }
            return Reply::refused(ErrorCode::NotFound, UNKNOWN_ENVIRONMENT);
        };
        let group = kept.group_of_chat(record.chat);
        let before = kept.group_spend(group).cost;
        let runs_before = kept.variant_runs.clone();
        kept.record_usage(record.chat, &record.report, &record.spending.model_prices());
        let runs = (kept.variant_runs != runs_before).then(|| EnvironmentChange::VariantRuns {
            runs: kept.variant_runs.clone(),
        });
        let after = kept.group_spend(group).cost;
        let Some((index, node)) = kept
            .nodes
            .iter()
            .enumerate()
            .find(|(_, node)| node.id == record.chat)
        else {
            if request.is_some() {
                outbox.push(EventKind::EnvironmentChanged {
                    environment,
                    changes: Vec::new(),
                    answers: request,
                });
            }
            return Reply::Accepted;
        };
        let changes = std::iter::once(EnvironmentChange::Node {
            index,
            node: node.clone(),
        })
        .chain(runs)
        .collect();
        self.dirty = true;
        let spending = &record.spending;
        let crossed = spending
            .status(before)
            .zip(spending.status(after))
            .and_then(|(before, after)| BudgetStatus::crossed(before, after))
            .zip(spending.group_budget);
        outbox.push(EventKind::EnvironmentChanged {
            environment: environment.clone(),
            changes,
            answers: request,
        });
        if let Some((status, budget)) = crossed {
            outbox.push(EventKind::SpendingCrossed(SpendingCrossed {
                environment,
                group,
                status,
                spent: after,
                budget,
            }));
        }
        Reply::Accepted
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn layout_opening_state_disables_writing_and_reports_problems_on_unreadable_or_newer_state() {
        let path = Some(PathBuf::from("/tmp/state.json"));
        let (_, newer_setup, newer_problems) = layout_opening_state(
            OpenedLayout {
                layout: Layout::default(),
                opening: LayoutOpening::SingleFileFromNewerApp { version: 99 },
            },
            path.clone(),
        );
        assert_eq!(newer_setup.file, None);
        assert_eq!(newer_problems.len(), 1);
        assert_eq!(newer_problems[0].code, ErrorCode::Invalid);

        let (_, unreadable_setup, unreadable_problems) = layout_opening_state(
            OpenedLayout {
                layout: Layout::default(),
                opening: LayoutOpening::StateUnreadable {
                    error: std::io::Error::new(
                        std::io::ErrorKind::PermissionDenied,
                        "permission denied",
                    ),
                },
            },
            path.clone(),
        );
        assert_eq!(unreadable_setup.file, None);
        assert_eq!(unreadable_problems.len(), 1);
        assert_eq!(unreadable_problems[0].code, ErrorCode::Unavailable);

        let (_, read_setup, read_problems) = layout_opening_state(
            OpenedLayout {
                layout: Layout::default(),
                opening: LayoutOpening::Read,
            },
            path.clone(),
        );
        assert_eq!(read_setup.file, path);
        assert_eq!(read_problems, []);
    }
}

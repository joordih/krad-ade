use super::adapter::{Mirror, Request, Target, Ticket, Update};
use crate::runtime::profile::Environment;
use krad_domain::{
    AgentPreset, EnvironmentName, GroupId, Variant, VariantId, VariantRun, VariantRunId,
    VariantRuns, VariantSpec, VariantStatus, VariantsOrder, WinnerOutcome, MAX_VARIANTS,
    MIN_VARIANTS,
};
use krad_protocol::{VariantAct, VariantCommand};
use rune::TextEdit;
use std::{
    path::PathBuf,
    time::{Duration, Instant},
};

pub(crate) const CONFIRM_TIMEOUT: Duration = Duration::from_mins(2);
const CONNECTING: &str = "Connecting to the runtime…";
const NOT_OPEN: &str = "This workspace is not open in the runtime";
const DISCONNECTED: &str = "The runtime disconnected before confirming the request.";
const PICK_UNCONFIRMED: &str =
    "The runtime has not recorded the winner. Check the base worktree before picking again.";
const RETEST_UNCONFIRMED: &str = "The runtime has not reported a new result for this variant.";
const PICK_ABANDONED: &str =
    "The runtime could not merge the winner into the group. Nothing was picked.";
const NO_GROUP: &str = "Choose the project the variants start from.";
pub(super) const PICK_OUTCOME: WinnerOutcome = WinnerOutcome::ApplyOntoBase;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Link {
    Connecting,
    Ready,
    ReadOnly(String),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Stage {
    Sending(Ticket),
    Confirming(Instant),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Intent {
    Start,
    Undo(VariantRunId),
    Finalize(VariantRunId),
    Pick {
        run: VariantRunId,
        winner: VariantId,
    },
    Retest {
        run: VariantRunId,
        variant: VariantId,
        before: Box<Variant>,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Busy {
    pub(super) environment: String,
    pub(super) intent: Intent,
    pub(super) stage: Stage,
    pub(super) underway: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Notice {
    Finalize(String, VariantRunId),
    Picked {
        environment: String,
        run: VariantRunId,
    },
    Failed(String),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct OpenChanges {
    pub(crate) terminal: Option<krad_domain::TerminalId>,
    pub(crate) environment: String,
    pub(crate) group: GroupId,
    pub(crate) root: PathBuf,
}

pub(crate) struct Model {
    pub(super) selected: Option<(String, VariantRunId)>,
    pub(super) focus: Option<VariantId>,
    pub(super) staged: Option<VariantId>,
    pub(super) draft: TextEdit,
    pub(super) attempts: Vec<super::models::Attempt>,
    pub(super) picker: Option<usize>,
    next_id: usize,
    pub(super) group: Option<GroupId>,
    pub(super) launching: bool,
    pub(super) link: Link,
    pub(super) mirrors: Vec<Mirror>,
    removed: Vec<(String, Target)>,
    pub(super) busy: Option<Busy>,
    pub(super) notice: Option<Notice>,
    request: Option<Request>,
    open: Option<OpenChanges>,
    pub(super) pending_diff: Option<(OpenChanges, super::diff::Selection)>,
    pub(crate) diff: Option<super::diff::Diff>,
    pub(super) tasks: super::tasks::Tasks,
    pub(super) tickets: u64,
}

impl Default for Model {
    fn default() -> Self {
        Self {
            selected: None,
            focus: None,
            staged: None,
            draft: TextEdit::new(""),
            attempts: vec![
                super::models::Attempt::new(0, AgentPreset::ClaudeCode),
                super::models::Attempt::new(1, AgentPreset::Codex),
            ],
            next_id: 2,
            picker: None,
            group: None,
            launching: false,
            link: Link::Connecting,
            mirrors: Vec::new(),
            removed: Vec::new(),
            busy: None,
            notice: None,
            request: None,
            open: None,
            pending_diff: None,
            diff: None,
            tasks: super::tasks::Tasks::default(),
            tickets: 0,
        }
    }
}

impl Model {
    pub(crate) fn take_request(&mut self) -> Option<Request> {
        self.request.take()
    }

    pub(crate) fn take_open(&mut self) -> Option<OpenChanges> {
        self.open.take()
    }

    pub(crate) fn select_environment(&mut self) {
        self.selected = None;
        self.focus = None;
        self.staged = None;
        self.group = None;
        self.close_diff();
        self.tasks.clear();
        self.launching = false;
        self.picker = None;
    }

    pub(crate) fn set_read_only(&mut self, reason: impl Into<String>) {
        if self
            .busy
            .as_ref()
            .is_some_and(|busy| matches!(busy.stage, Stage::Sending(_)))
        {
            self.notice = Some(Notice::Failed(DISCONNECTED.to_owned()));
        }
        self.close_diff();
        self.tasks.clear();
        self.link = Link::ReadOnly(reason.into());
        self.busy = None;
        self.request = None;
        self.staged = None;
    }

    pub(crate) fn reconnect(&mut self) {
        if matches!(self.link, Link::ReadOnly(_)) {
            self.link = Link::Connecting;
        }
    }

    pub(crate) fn apply(&mut self, update: Update, now: Instant) {
        match update {
            Update::Loaded(mirrors) => {
                self.mirrors = mirrors;
                self.link = Link::Ready;
            }
            Update::Opened(mirror) => {
                self.mirrors
                    .retain(|kept| kept.environment != mirror.environment);
                self.mirrors.push(*mirror);
            }
            Update::Closed(environment) => {
                self.mirrors.retain(|kept| kept.environment != environment);
            }
            Update::Changed {
                environment,
                changes,
            } => {
                if let Some(mirror) = self
                    .mirrors
                    .iter_mut()
                    .find(|kept| kept.environment == environment)
                {
                    for change in changes {
                        if let Some(group) = mirror.change(change) {
                            self.removed.push((environment.clone(), group));
                        }
                    }
                }
            }
            Update::Tasks { ticket, result } => self.tasks.receive(ticket, result),
            Update::Answered { ticket, result } => self.answered(ticket, result, now),
        }
        self.tasks.check(&self.mirrors);
        self.follow();
        self.settle();
    }

    pub(crate) fn expire(&mut self, now: Instant) {
        let Some(Busy {
            intent,
            stage: Stage::Confirming(since),
            ..
        }) = &self.busy
        else {
            return;
        };
        if now.saturating_duration_since(*since) < CONFIRM_TIMEOUT {
            return;
        }
        let message = match intent {
            Intent::Pick { .. } => PICK_UNCONFIRMED,
            Intent::Undo(_) | Intent::Finalize(_) => {
                "The runtime has not confirmed the change. Check the run before retrying."
            }
            Intent::Start | Intent::Retest { .. } => RETEST_UNCONFIRMED,
        };
        self.notice = Some(Notice::Failed(message.to_owned()));
        self.busy = None;
    }

    pub(super) fn mirror(&self, environment: &str) -> Option<&Mirror> {
        self.mirrors
            .iter()
            .find(|mirror| mirror.environment == environment)
    }

    pub(crate) fn take_removed(&mut self) -> Vec<(String, Target)> {
        std::mem::take(&mut self.removed)
    }

    pub(crate) fn runs<'a>(&'a self, env: &'a Environment) -> &'a VariantRuns {
        self.mirror(&env.id)
            .map_or(&env.variants, |mirror| &mirror.runs)
    }

    pub(super) fn blocked(&self, environment: &str) -> Option<&str> {
        match &self.link {
            Link::Connecting => Some(CONNECTING),
            Link::ReadOnly(reason) => Some(reason),
            Link::Ready if self.mirror(environment).is_none() => Some(NOT_OPEN),
            Link::Ready => None,
        }
    }

    pub(super) fn can_act(&self, environment: &str) -> bool {
        self.busy.is_none() && self.blocked(environment).is_none()
    }

    pub(super) fn busy_on(&self, environment: &str) -> Option<&Intent> {
        self.busy
            .as_ref()
            .filter(|busy| busy.environment == environment)
            .map(|busy| &busy.intent)
    }

    pub(super) fn current<'a>(
        &self,
        env: &'a Environment,
        runs: &'a VariantRuns,
    ) -> Option<(&'a VariantRun, Option<VariantId>, Option<VariantId>)> {
        if let Some(run) = self
            .selected
            .as_ref()
            .filter(|(id, _)| id == &env.id)
            .and_then(|(_, run)| runs.run(*run))
        {
            let focus = self.focus.filter(|id| run.variant(*id).is_some());
            let staged = self
                .staged
                .filter(|id| run.decision.is_none() && run.variant(*id).is_some());
            return Some((run, focus, staged));
        }
        Some((runs.all().last()?, None, None))
    }

    pub(super) fn targets<'a>(&'a self, env: &Environment) -> &'a [Target] {
        self.mirror(&env.id)
            .map_or(&[], |mirror| mirror.groups.as_slice())
    }

    pub(super) fn chosen_group<'a>(&'a self, env: &Environment) -> Option<&'a Target> {
        let targets = self.targets(env);
        let shown = env.groups.get(env.selected_group).map(|group| &group.root);
        self.group
            .and_then(|id| targets.iter().find(|target| target.id == id))
            .or_else(|| targets.iter().find(|target| Some(&target.root) == shown))
            .or_else(|| targets.first())
    }

    pub(super) fn can_start(&self) -> bool {
        !self.draft.text.trim().is_empty()
            && (MIN_VARIANTS..=MAX_VARIANTS).contains(&self.attempts.len())
            && self.attempts.iter().all(|item| item.model().is_ok())
    }

    pub(super) fn add_attempt(&mut self, harness: AgentPreset) {
        if self.attempts.len() < MAX_VARIANTS {
            self.picker = None;
            self.attempts
                .push(super::models::Attempt::new(self.next_id, harness));
            self.next_id += 1;
        }
    }

    pub(super) fn remove_attempt(&mut self, id: usize) {
        self.picker = None;
        self.attempts.retain(|item| item.id != id);
    }

    pub(super) fn reset(&mut self) {
        if self.busy.is_some() {
            return;
        }
        self.staged = None;
        self.focus = None;
        self.notice = None;
    }

    pub(super) fn select_run(&mut self, environment: String, run: VariantRunId) {
        self.selected = Some((environment, run));
        self.focus = None;
        self.staged = None;
    }

    pub(super) fn stage(&mut self, environment: String, run: VariantRunId, winner: VariantId) {
        if !self.can_act(&environment) {
            return;
        }
        self.selected = Some((environment, run));
        self.staged = Some(winner);
        self.notice = None;
    }

    pub(super) fn pick(&mut self, environment: &str, run: VariantRunId, winner: VariantId) {
        if !self.can_act(environment) {
            return;
        }
        let decided = self
            .mirror(environment)
            .and_then(|mirror| mirror.runs.run(run))
            .is_none_or(|found| found.decision.is_some());
        if decided {
            return;
        }
        self.selected = Some((environment.to_owned(), run));
        self.staged = Some(winner);
        let act = VariantAct::Apply { run, winner };
        self.queue(environment, act, Intent::Pick { run, winner });
    }

    pub(super) fn recover(
        &mut self,
        env: &str,
        run: VariantRunId,
        winner: VariantId,
        finalize: bool,
    ) {
        if finalize {
            self.queue(
                env,
                VariantAct::Finalize { run, winner },
                Intent::Finalize(run),
            );
        } else {
            self.queue(env, VariantAct::Undo { run, winner }, Intent::Undo(run));
        }
    }

    pub(super) fn retest(&mut self, environment: &str, run: VariantRunId, variant: VariantId) {
        let Some(before) = self
            .mirror(environment)
            .and_then(|mirror| mirror.runs.run(run))
            .and_then(|found| found.variant(variant))
            .cloned()
        else {
            return;
        };
        let intent = Intent::Retest {
            run,
            variant,
            before: Box::new(before),
        };
        self.queue(environment, VariantAct::Retest { run, variant }, intent);
    }

    pub(super) fn start(&mut self, environment: &str, group: Option<GroupId>) {
        if !self.can_act(environment) {
            return;
        }
        let Some(group) = group else {
            self.notice = Some(Notice::Failed(NO_GROUP.to_owned()));
            return;
        };
        let Ok(specs) = self
            .attempts
            .iter()
            .map(|item| {
                item.model().map(|model| {
                    VariantSpec::new(item.harness, model, Some(&item.instruction.text))
                })
            })
            .collect::<Result<Vec<_>, _>>()
        else {
            return;
        };
        let Ok(test) = self.tasks.selection(environment, group) else {
            self.notice = Some(Notice::Failed(
                "Check the project task before starting.".into(),
            ));
            return;
        };
        match VariantsOrder::new(&self.draft.text, specs, test) {
            Ok(order) => {
                let act = VariantAct::Run {
                    group,
                    order: Box::new(order),
                };
                self.queue(environment, act, Intent::Start);
            }
            Err(error) => self.notice = Some(Notice::Failed(error.to_string())),
        }
    }

    pub(crate) fn close_diff(&mut self) -> bool {
        self.open = None;
        self.pending_diff = None;
        self.diff.take().is_some()
    }

    pub(super) fn open_changes(&mut self, target: OpenChanges) {
        self.open = Some(target);
    }

    fn queue(&mut self, environment: &str, act: VariantAct, intent: Intent) {
        if !self.can_act(environment) {
            return;
        }
        self.tickets += 1;
        let ticket = Ticket(self.tickets);
        self.request = Some(Request {
            ticket,
            command: VariantCommand {
                environment: EnvironmentName::new(environment.to_owned()),
                act,
            },
        });
        self.busy = Some(Busy {
            environment: environment.to_owned(),
            intent,
            stage: Stage::Sending(ticket),
            underway: false,
        });
        self.notice = None;
    }

    fn answered(&mut self, ticket: Ticket, result: Result<(), String>, now: Instant) {
        let Some(Busy {
            environment,
            intent,
            stage,
            underway,
        }) = self.busy.take()
        else {
            return;
        };
        if stage != Stage::Sending(ticket) {
            self.busy = Some(Busy {
                environment,
                intent,
                stage,
                underway,
            });
            return;
        }
        match (result, intent) {
            (Err(message), intent) => {
                if matches!(intent, Intent::Pick { .. }) {
                    self.staged = None;
                }
                self.notice = Some(Notice::Failed(message));
            }
            (Ok(()), Intent::Start) => {
                self.close_diff();
                self.tasks.clear();
                self.draft = TextEdit::new("");
                for item in &mut self.attempts {
                    item.instruction = TextEdit::new("");
                }
                self.launching = false;
                self.picker = None;
                self.selected = None;
                self.focus = None;
                self.staged = None;
            }
            (Ok(()), intent) => {
                self.busy = Some(Busy {
                    environment,
                    intent,
                    stage: Stage::Confirming(now),
                    underway,
                });
            }
        }
    }

    fn follow(&mut self) {
        let Some(busy) = &self.busy else {
            return;
        };
        let find = |id| {
            self.mirror(&busy.environment)
                .and_then(|mirror| mirror.runs.run(id))
        };
        let picking = match busy.intent {
            Intent::Pick { run, .. } => find(run).is_some_and(VariantRun::is_picking),
            Intent::Undo(run) => find(run)
                .and_then(|r| r.recovery.as_ref())
                .is_some_and(|r| r.undoing),
            _ => return,
        };
        if let Some(busy) = self.busy.as_mut().filter(|_| picking) {
            busy.underway = true;
        }
    }

    fn settle(&mut self) {
        let Some(Busy {
            environment,
            intent,
            stage: Stage::Confirming(_),
            underway,
        }) = &self.busy
        else {
            return;
        };
        let run_of = |id| {
            self.mirror(environment)
                .and_then(|mirror| mirror.runs.run(id))
        };
        let abandoned = matches!(intent, Intent::Pick { run, .. }
            if *underway && run_of(*run).is_some_and(|found| found.decision.is_none() && !found.is_picking()));
        if abandoned {
            self.busy = None;
            self.staged = None;
            self.notice = Some(Notice::Failed(PICK_ABANDONED.to_owned()));
            return;
        }
        if matches!(intent,Intent::Undo(run) if *underway && run_of(*run).and_then(|r|r.recovery.as_ref()).is_some_and(|r|!r.undoing))
        {
            self.busy = None;
            self.notice = Some(Notice::Failed(
                "Could not undo. Check the attempt folders and branches, and any changes to the base.".into(),
            ));
            return;
        }
        let done = match intent {
            Intent::Undo(run) => run_of(*run).is_none_or(|r| r.decision.is_none()),
            Intent::Finalize(run) => run_of(*run).is_none_or(|r| r.recovery.is_none()),
            Intent::Start => true,
            Intent::Pick { run, .. } => run_of(*run).is_none_or(|found| found.decision.is_some()),
            Intent::Retest {
                run,
                variant,
                before,
            } => run_of(*run)
                .and_then(|found| found.variant(*variant))
                .is_none_or(|now| now != before.as_ref()),
        };
        if !done {
            return;
        }
        if let Some(Busy {
            environment,
            intent: Intent::Pick { run, .. },
            ..
        }) = self.busy.take()
        {
            self.staged = None;
            self.notice = Some(Notice::Picked { environment, run });
        }
    }
}

pub(super) fn can_win(variant: &Variant) -> bool {
    variant.status.can_win() && variant.worktree.is_some()
}

pub(super) fn changes_of(
    environment: &str,
    run: &VariantRun,
    variant: &Variant,
) -> Option<OpenChanges> {
    let applied = run
        .decision
        .is_some_and(|decision| decision.winner == variant.id && decision.outcome == PICK_OUTCOME);
    if applied {
        return Some(OpenChanges {
            terminal: None,
            environment: environment.to_owned(),
            group: run.group,
            root: run.base_root.clone(),
        });
    }
    if matches!(variant.status, VariantStatus::Discarded) {
        return None;
    }
    variant.worktree.as_ref().map(|worktree| OpenChanges {
        terminal: variant.terminal,
        environment: environment.to_owned(),
        group: worktree.group,
        root: worktree.path.clone(),
    })
}

use crate::runtime::{refused, Runtime};
use crate::{jobs::JobDone, variants::VariantJob};
use krad_domain::{
    AppEvent, CleanupPlan, EnvironmentName, VariantId, VariantRecovery, VariantRemoval, VariantRun,
    VariantRunId, WinnerOutcome,
};
use krad_protocol::{ErrorCode, Reply};
use krad_repo::VariantApplication;

const STALE: &str = "The variant or its worktrees have changed. Check the run again.";
const BUSY: &str = "Wait for all attempts to finish before applying a reversible winner.";
const UNAVAILABLE: &str = "Could not start the Git operation";

fn report_cleanup(error: &krad_repo::RepoError) {
    tracing::warn!(%error, "could not remove temporary variant patch");
}

fn stale() -> Reply {
    refused(ErrorCode::Invalid, STALE)
}

fn restore(run: &mut VariantRun, winner: VariantId) -> bool {
    if !run
        .decision
        .is_some_and(|d| d.winner == winner && d.outcome == WinnerOutcome::ApplyOntoBase)
    {
        return false;
    }
    let Some(recovery) = &run.recovery else {
        return false;
    };
    if recovery.statuses.len() != run.variants.len()
        || !run
            .variants
            .iter()
            .zip(&recovery.statuses)
            .all(|(v, (id, status))| v.id == *id && status.is_settled())
    {
        return false;
    }
    for (v, (_, status)) in run.variants.iter_mut().zip(&recovery.statuses) {
        v.status = status.clone();
    }
    run.decision = None;
    run.recovery = None;
    true
}

fn check_attempts(run: &VariantRun) -> Result<(), String> {
    let listed = krad_repo::list_worktrees(&krad_host::HostLink::Local, &run.base_root)
        .map_err(|error| error.to_string())?;
    for tree in run.variants.iter().filter_map(|v| v.worktree.as_ref()) {
        if !tree.path.join(".git").is_file()
            || !listed.iter().any(|entry| {
                entry.branch.as_deref() == Some(tree.branch.as_str()) && entry.path == tree.path
            })
        {
            return Err(STALE.to_owned());
        }
    }
    Ok(())
}

impl Runtime {
    fn recoverable_run(
        &self,
        env: &EnvironmentName,
        id: VariantRunId,
    ) -> Result<&VariantRun, Reply> {
        let data = self.environments.data(env).ok_or_else(stale)?;
        let run = data.variant_runs.run(id).ok_or_else(stale)?;
        if !data.host.is_local()
            || !run.base_root.is_absolute()
            || krad_domain::parse_wsl_path(&run.base_root).is_some()
            || !data
                .group(run.group)
                .is_some_and(|base| base.root.starts_with(&run.base_root))
        {
            return Err(stale());
        }
        for v in &run.variants {
            if !v.status.is_settled() || v.terminal.is_some_and(|id| self.is_busy(env, id)) {
                return Err(refused(ErrorCode::Busy, BUSY));
            }
            if let Some(tree) = &v.worktree {
                if tree.group == run.group
                    || !tree.path.is_absolute()
                    || krad_domain::parse_wsl_path(&tree.path).is_some()
                    || data.group(tree.group).is_none_or(|g| g.root != tree.path)
                {
                    return Err(stale());
                }
            }
        }
        Ok(run)
    }

    pub(super) fn apply_with_recovery(
        &mut self,
        env: &EnvironmentName,
        id: VariantRunId,
        winner: VariantId,
    ) -> Result<(), Reply> {
        let run = self.recoverable_run(env, id)?;
        let outcome = WinnerOutcome::ApplyOntoBase;
        let plan = run
            .plan_pick(winner, outcome)
            .map_err(|e| refused(ErrorCode::Invalid, &e.to_string()))?;
        let step = plan.apply.clone().ok_or_else(stale)?;
        let environment = env.clone();
        self.jobs
            .run(move || {
                let result = VariantApplication::apply(
                    &krad_host::HostLink::Local,
                    &step.onto,
                    &step.from,
                    |error| report_cleanup(&error),
                )
                .map_err(|e| e.to_string());
                JobDone::Variant(VariantJob::Recoverable {
                    environment,
                    plan,
                    result,
                })
            })
            .map_err(|_| refused(ErrorCode::Unavailable, UNAVAILABLE))?;
        self.environments.variant_runs(
            env,
            |runs| {
                runs.run_mut(id)
                    .is_some_and(|found| found.begin_pick(winner, outcome).is_ok())
            },
            &mut self.outbox,
        );
        Ok(())
    }

    pub(super) fn record_recoverable(
        &mut self,
        env: &EnvironmentName,
        plan: &CleanupPlan,
        result: Result<VariantApplication, String>,
    ) {
        let applied = match result {
            Ok(value) => value,
            Err(error) => {
                tracing::warn!(%error, "variant application failed");
                self.environments.variant_runs(
                    env,
                    |runs| {
                        let Some(run) = runs.run_mut(plan.run).filter(|r| r.is_picking()) else {
                            return false;
                        };
                        run.abandon_pick();
                        true
                    },
                    &mut self.outbox,
                );
                return;
            }
        };
        let mut group = None;
        self.environments.edit_variant_runs(
            env,
            |runs| {
                let Some(run) = runs.run_mut(plan.run).filter(|r| r.is_picking()) else {
                    return false;
                };
                run.recovery = Some(VariantRecovery {
                    head: applied.head,
                    tree: applied.expected,
                    statuses: run
                        .variants
                        .iter()
                        .map(|v| (v.id, v.status.clone()))
                        .collect(),
                    undoing: false,
                });
                run.record_pick(plan);
                group = Some(run.group);
                true
            },
            &mut self.outbox,
        );
        if let Some(group) = group {
            self.events.publish_own(
                env,
                Some(group),
                &AppEvent::VariantWinnerChosen {
                    run: plan.run,
                    variant: plan.winner,
                    outcome: plan.outcome,
                },
                &mut self.outbox,
            );
        }
    }

    pub(super) fn recover_variant(
        &mut self,
        env: &EnvironmentName,
        id: VariantRunId,
        winner: VariantId,
        finalize: bool,
    ) -> Result<(), Reply> {
        let run = self.recoverable_run(env, id)?;
        let recovery = run
            .recovery
            .as_ref()
            .filter(|r| !r.undoing)
            .ok_or_else(stale)?;
        let mut restored = run.clone();
        if !restore(&mut restored, winner) {
            return Err(stale());
        }
        if finalize {
            let data = self.environments.data(env).ok_or_else(stale)?;
            for v in &run.variants {
                if let Some(tree) = &v.worktree {
                    if data
                        .nodes
                        .iter()
                        .any(|node| node.group == Some(tree.group) && Some(node.id) != v.terminal)
                        || !data.archive.sessions_of(tree.group).is_empty()
                        || !data.archive.chats_of(tree.group).is_empty()
                        || v.terminal
                            .is_some_and(|id| data.group_of(id).is_some_and(|g| g.id != tree.group))
                    {
                        return Err(refused(ErrorCode::Busy,"These attempts contain other sessions or archived work. Keep them to avoid losing work."));
                    }
                } else if v.terminal.is_some() {
                    return Err(stale());
                }
            }
            let plan = restored
                .plan_pick(winner, WinnerOutcome::ApplyOntoBase)
                .map_err(|_| stale())?;
            self.environments.edit_variant_runs(
                env,
                |runs| runs.run_mut(id).and_then(|r| r.recovery.take()).is_some(),
                &mut self.outbox,
            );
            self.clean_attempts(
                env,
                &plan,
                restored.base_root,
                VariantRemoval::OnlyIfSettled,
            );
            return Ok(());
        }
        let receipt = VariantApplication::from_recovery(run.base_root.clone(), recovery);
        let environment = env.clone();
        self.jobs
            .run(move || {
                let result = check_attempts(&restored).and_then(|()| {
                    receipt
                        .undo(&krad_host::HostLink::Local, |error| report_cleanup(&error))
                        .map_err(|e| e.to_string())
                });
                JobDone::Variant(VariantJob::Undone {
                    environment,
                    run: id,
                    winner,
                    result,
                })
            })
            .map_err(|_| refused(ErrorCode::Unavailable, UNAVAILABLE))?;
        self.environments.variant_runs(
            env,
            |runs| {
                let Some(recovery) = runs.run_mut(id).and_then(|r| r.recovery.as_mut()) else {
                    return false;
                };
                recovery.undoing = true;
                true
            },
            &mut self.outbox,
        );
        Ok(())
    }

    pub(super) fn record_undo(
        &mut self,
        env: &EnvironmentName,
        id: VariantRunId,
        winner: VariantId,
        result: Result<(), String>,
    ) {
        if let Err(error) = result {
            tracing::warn!(%error, "variant undo failed");
            self.environments.variant_runs(
                env,
                |runs| {
                    let Some(recovery) = runs.run_mut(id).and_then(|r| r.recovery.as_mut()) else {
                        return false;
                    };
                    std::mem::take(&mut recovery.undoing)
                },
                &mut self.outbox,
            );
            return;
        }
        self.environments.edit_variant_runs(
            env,
            |runs| {
                runs.run_mut(id).is_some_and(|run| {
                    run.recovery.as_ref().is_some_and(|r| r.undoing) && restore(run, winner)
                })
            },
            &mut self.outbox,
        );
    }
}

use futures::channel::oneshot;
use krad_agents::{ApiError, Closed, ErrorCode, Response, WorktreeOutcome};
use krad_domain::{AppEvent, ClosePlan, ClosingCloud, EnvironmentData, EnvironmentName, GroupId};

use crate::jobs::JobDone;
use crate::repo::git::GitJob;
use crate::runtime::workers::working::reply_with;
use crate::runtime::workers::worktrees::RUNNER_AWAY;
use crate::runtime::Runtime;
use crate::workers::{
    removal_outcome, remove_settled, LeadRemovals, Removal, RemovalPlace, WORKTREE_IN_USE,
};

impl Runtime {
    pub(in crate::runtime) fn close_removing(
        &mut self,
        environment: &EnvironmentName,
        plans: &[ClosePlan],
        reply: oneshot::Sender<Response>,
    ) {
        let mut closed: Vec<Closed> = plans
            .iter()
            .map(|plan| self.close_planned(environment, plan))
            .collect();
        let mut removals: Vec<Removal> = Vec::new();
        let Some(data) = self.environments.data(environment) else {
            reply_with(reply, Response::Closed(closed));
            return;
        };
        for (entry, plan) in closed.iter_mut().zip(plans) {
            let Some(left) = entry.worktree.as_mut() else {
                continue;
            };
            let removal = match &plan.cloud {
                Some(cloud) => Some(self.runner_removal(data, cloud)),
                None => self.group_removal(data, plan.worktree),
            };
            match removal {
                Some(Ok(removal)) => {
                    if removals.iter().all(|known| known.path != removal.path) {
                        removals.push(removal);
                    }
                }
                Some(Err(refusal)) => left.outcome = WorktreeOutcome::Refused(refusal),
                None => {}
            }
        }
        if removals.is_empty() {
            reply_with(reply, Response::Closed(closed));
            return;
        }
        let environment = environment.clone();
        let started = self.jobs.run(move || {
            let removed = remove_settled(removals);
            JobDone::Git(GitJob::Removals(LeadRemovals {
                environment,
                closed,
                removed,
                reply,
            }))
        });
        if let Err(error) = started {
            tracing::warn!(%error, "could not start removing the worktree");
        }
    }

    fn group_removal(
        &self,
        data: &EnvironmentData,
        group: Option<GroupId>,
    ) -> Option<Result<Removal, ApiError>> {
        let group = data.group(group?)?;
        let origin = group.worktree.as_ref()?;
        if data.nodes.iter().any(|node| node.group == Some(group.id)) {
            return Some(Err(ApiError::new(ErrorCode::Busy, WORKTREE_IN_USE)));
        }
        Some(Ok(Removal {
            place: RemovalPlace::Group(group.id),
            link: self.hosts.link(&data.host),
            repo_root: origin.repo_root.clone(),
            path: group.root.clone(),
        }))
    }

    fn runner_removal(
        &self,
        data: &EnvironmentData,
        cloud: &ClosingCloud,
    ) -> Result<Removal, ApiError> {
        let placement = &cloud.placement;
        let in_use = data
            .sessions
            .iter()
            .filter_map(|session| session.cloud.as_ref())
            .any(|other| other.runner == placement.runner && other.worktree == placement.worktree);
        if in_use {
            return Err(ApiError::new(ErrorCode::Busy, WORKTREE_IN_USE));
        }
        let Some(ready) = self.runners.directory.get(placement.runner) else {
            return Err(ApiError::new(ErrorCode::Failed, RUNNER_AWAY));
        };
        Ok(Removal {
            place: RemovalPlace::Runner,
            link: ready.link,
            repo_root: cloud.base.clone(),
            path: placement.worktree.clone(),
        })
    }

    pub(in crate::runtime) fn removals_done(&mut self, done: LeadRemovals) {
        let LeadRemovals {
            environment,
            mut closed,
            removed,
            reply,
        } = done;
        for (removal, result) in removed {
            let outcome = removal_outcome(result);
            if let (WorktreeOutcome::Removed, RemovalPlace::Group(group)) =
                (&outcome, removal.place)
            {
                self.events.publish_own(
                    &environment,
                    Some(group),
                    &AppEvent::WorktreeRemoved,
                    &mut self.outbox,
                );
                self.remove_group(&environment, group);
            }
            for left in closed
                .iter_mut()
                .filter_map(|entry| entry.worktree.as_mut())
                .filter(|left| left.path == removal.path)
            {
                left.outcome = outcome.clone();
            }
        }
        self.git.refresh(&environment);
        reply_with(reply, Response::Closed(closed));
    }
}

use krad_agents::{
    CloseOrder, CloseTarget, Closed, LeadHandle, WorktreeFate, WorktreeLeft, WorktreeOutcome,
};
use krad_domain::{
    ClosePlan, CloseRefusal, CloseSubject, EnvironmentName, NodeEdit, SessionEdit, SessionId,
    TerminalId,
};
use krad_protocol::AgentRef;

use super::working::agent;
use crate::runtime::Runtime;
use crate::workers::closed_target;

pub(super) enum LeadClose {
    Removing(Vec<ClosePlan>),
    Refused(CloseRefusal),
    Closed(Vec<Closed>),
}

impl Runtime {
    pub(in crate::runtime) fn stop_worker(&mut self, worker: &AgentRef) {
        self.workers.closed(worker);
        self.chats.close(worker, &mut self.outbox);
        self.terminals.close(worker);
        self.stop_cloud_node(worker);
    }

    pub(in crate::runtime) fn close_worker(&mut self, worker: &AgentRef, forget: bool) {
        self.stop_worker(worker);
        let environment = worker.environment.clone();
        if forget {
            let forgotten = NodeEdit::ForgetWorker {
                terminal: worker.terminal,
            };
            self.environments.edit(
                environment.clone(),
                &forgotten.into(),
                None,
                &mut self.outbox,
            );
        }
        let closed = NodeEdit::Close {
            terminal: worker.terminal,
        };
        self.environments
            .edit(environment, &closed.into(), None, &mut self.outbox);
    }

    fn close_plans(
        &self,
        environment: &EnvironmentName,
        lead: SessionId,
        order: CloseOrder,
    ) -> Result<Vec<ClosePlan>, CloseRefusal> {
        let data = self
            .environments
            .data(environment)
            .ok_or(CloseRefusal::Unknown)?;
        let busy = |terminal| self.is_busy(environment, terminal);
        let subjects = match order.target {
            CloseTarget::Agent(terminal) => vec![CloseSubject::Worker(TerminalId(terminal))],
            CloseTarget::Session(session) => vec![CloseSubject::Session(SessionId(session))],
            CloseTarget::AllIdle => data
                .idle_workers(lead, busy)
                .into_iter()
                .map(CloseSubject::Worker)
                .collect(),
        };
        subjects
            .into_iter()
            .map(|subject| data.plan_close(lead, subject, order.when_working, busy))
            .collect()
    }

    pub(super) fn close_as_lead(&mut self, lead: &LeadHandle, order: CloseOrder) -> LeadClose {
        let environment = EnvironmentName::new(lead.environment.clone());
        let plans = match self.close_plans(&environment, SessionId(lead.session), order) {
            Ok(plans) => plans,
            Err(refusal) => return LeadClose::Refused(refusal),
        };
        let removes = order.worktree == WorktreeFate::Remove
            && plans
                .iter()
                .any(|plan| plan.worktree.is_some() || plan.cloud.is_some());
        if removes {
            return LeadClose::Removing(plans);
        }
        LeadClose::Closed(
            plans
                .iter()
                .map(|plan| self.close_planned(&environment, plan))
                .collect(),
        )
    }

    pub(in crate::runtime) fn close_planned(
        &mut self,
        environment: &EnvironmentName,
        plan: &ClosePlan,
    ) -> Closed {
        tracing::info!(subject = ?plan.subject, "lead closes in the runtime");
        let local = plan.worktree.and_then(|group| {
            let data = self.environments.data(environment)?;
            Some(data.group(group)?.root.clone())
        });
        let on_runner = plan
            .cloud
            .as_ref()
            .map(|cloud| cloud.placement.worktree.clone());
        let worktree = on_runner.or(local).map(|path| WorktreeLeft {
            path,
            outcome: WorktreeOutcome::Kept,
        });
        if let CloseSubject::Session(session) = plan.subject {
            let archived = if self.settings.current.archive_retention.keeps() {
                SessionEdit::Archive {
                    session,
                    at: self.clock.wall(),
                }
            } else {
                SessionEdit::Leave { session }
            };
            self.environments.edit(
                environment.clone(),
                &archived.into(),
                None,
                &mut self.outbox,
            );
        }
        for terminal in &plan.cancel {
            self.chats
                .stop_turn(&agent(environment, *terminal), &mut self.outbox);
        }
        for terminal in &plan.terminals {
            self.report_collected(&agent(environment, *terminal));
            self.close_worker(&agent(environment, *terminal), false);
        }
        if let CloseSubject::Session(session) = plan.subject {
            self.environments.edit(
                environment.clone(),
                &SessionEdit::Close { session }.into(),
                None,
                &mut self.outbox,
            );
        }
        Closed {
            target: closed_target(plan.subject),
            worktree,
        }
    }
}

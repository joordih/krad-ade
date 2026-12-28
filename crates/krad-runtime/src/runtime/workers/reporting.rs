use krad_agents::{Caller, TerminalState};
use krad_domain::{
    final_reply, model_label, AgentState, AwayWorker, EnvironmentEdit, EnvironmentName, NodeEdit,
    Prompt, SessionEdit, SessionId, TerminalId, WorkerOutcome, WorkerReport,
};
use krad_protocol::AgentRef;

use super::working::agent;
use crate::runtime::Runtime;
use crate::workers::{lead_terminal, OwedReport, OwedSince};

const RAN_ON_GAP: &str = " · ";
const CLOSED_EARLY: &str = "It was closed before it finished.";
const STOPPED: &str = "It was stopped before it finished. Do not start it again unless the user \
                       asks: its conversation is kept, so send it a message to have it go on.";
const CUT_OFF: &str = "Krad was closed before its result arrived. Its conversation is kept: send \
                       it a message to have it go on or repeat its result.";

#[derive(Clone, Copy, PartialEq, Eq)]
enum Owing {
    Owed,
    Settled,
}

impl Runtime {
    pub(super) fn owe_report(&mut self, worker: &AgentRef, to: AgentRef, task: &str) {
        self.note_owed(worker, &to, Owing::Owed);
        self.workers.owe(OwedReport {
            worker: worker.clone(),
            to,
            task: task.to_owned(),
            ran_on: self.ran_on(worker),
            origin: OwedSince::ThisRun,
        });
    }

    fn note_owed(&mut self, worker: &AgentRef, to: &AgentRef, owing: Owing) {
        let is_owed = owing == Owing::Owed;
        let noted: EnvironmentEdit = if worker.environment == to.environment {
            NodeEdit::OweReport {
                terminal: worker.terminal,
                to: is_owed.then_some(to.terminal),
            }
            .into()
        } else {
            let known = self.environments.data(&to.environment).and_then(|data| {
                let (lead, away) = data.away_worker(&worker.environment, worker.terminal)?;
                Some((data.session_led_by(lead)?, away.clone()))
            });
            let Some((session, away)) = known else {
                return;
            };
            let worker = AwayWorker {
                owes_report: is_owed,
                ..away
            };
            SessionEdit::NoteAway { session, worker }.into()
        };
        self.environments
            .edit(to.environment.clone(), &noted, None, &mut self.outbox);
    }

    pub(super) fn report_collected(&mut self, worker: &AgentRef) {
        if let Some(owed) = self.workers.forget_owed(worker) {
            self.note_owed(worker, &owed.to, Owing::Settled);
        }
    }

    pub(in crate::runtime) fn owe_reports_of_earlier_runs(&mut self) {
        let owed: Vec<OwedReport> = self
            .environments
            .iter()
            .flat_map(|data| {
                let here = data
                    .owed_reports()
                    .map(|(worker, to)| (agent(&data.name, worker.terminal), to, &worker.task));
                let leads = data
                    .sessions
                    .iter()
                    .filter_map(|session| session.lead.as_ref());
                let away = leads.flat_map(|lead| {
                    lead.away
                        .iter()
                        .filter(|away| away.owes_report)
                        .filter_map(|away| {
                            let to = lead.chat_of(away.led_by)?;
                            Some((agent(&away.environment, away.terminal), to, &away.task))
                        })
                });
                here.chain(away).map(|(worker, to, task)| OwedReport {
                    worker,
                    to: agent(&data.name, to),
                    task: task.clone(),
                    ran_on: String::new(),
                    origin: OwedSince::EarlierRun,
                })
            })
            .collect();
        for mut report in owed {
            report.ran_on = self.ran_on(&report.worker);
            self.workers.owe(report);
        }
    }

    fn lead_may_return(&self, owed: &OwedReport) -> bool {
        owed.origin == OwedSince::EarlierRun
            && self
                .environments
                .data(&owed.to.environment)
                .is_some_and(|data| data.nodes.iter().any(|node| node.id == owed.to.terminal))
    }

    fn runs_on_a_runner(&self, worker: &AgentRef) -> bool {
        self.environments
            .data(&worker.environment)
            .and_then(|data| data.nodes.iter().find(|node| node.id == worker.terminal))
            .is_some_and(|node| node.cloud.is_some())
    }

    fn ran_on(&self, worker: &AgentRef) -> String {
        let shown = self.chats.shown(worker);
        let harness = self
            .environments
            .data(&worker.environment)
            .and_then(|data| data.nodes.iter().find(|node| node.id == worker.terminal))
            .and_then(|node| node.harness)
            .map(|harness| self.settings.current.acp.harness_name(harness));
        harness
            .into_iter()
            .chain(
                shown
                    .and_then(|chat| chat.model)
                    .map(|model| model_label(&model).into()),
            )
            .collect::<Vec<_>>()
            .join(RAN_ON_GAP)
    }

    fn placed(owed: &OwedReport, ran_on: String) -> String {
        if owed.worker.environment == owed.to.environment {
            return ran_on;
        }
        [ran_on, owed.worker.environment.as_str().to_owned()].join(RAN_ON_GAP)
    }

    pub(super) fn is_reader(&self, caller: &Caller, worker: &AgentRef) -> bool {
        let reader = self.asking_agent(caller);
        self.workers
            .owed()
            .iter()
            .any(|owed| owed.worker == *worker && Some(&owed.to) == reader.as_ref())
    }

    pub(in crate::runtime) fn asking_agent(&self, caller: &Caller) -> Option<AgentRef> {
        match caller {
            Caller::Terminal(terminal) => Some(agent(
                &EnvironmentName::new(terminal.environment.clone()),
                TerminalId(terminal.terminal),
            )),
            Caller::Lead(lead) => {
                let environment = EnvironmentName::new(lead.environment.clone());
                let data = self.environments.data(&environment)?;
                let terminal = lead
                    .chat
                    .map(TerminalId)
                    .or_else(|| lead_terminal(data, SessionId(lead.session)))?;
                Some(agent(&environment, terminal))
            }
            Caller::Git(_) | Caller::Client => None,
        }
    }

    fn report(&self, owed: &OwedReport) -> Option<WorkerReport> {
        let worker = &owed.worker;
        let told = |outcome, ran_on, reply: &str| {
            let ran_on = Self::placed(owed, ran_on);
            WorkerReport::new(worker.terminal, &owed.task, ran_on, outcome, reply)
        };
        if owed.origin == OwedSince::EarlierRun {
            if !self.runs_on_a_runner(worker) {
                return Some(told(WorkerOutcome::Closed, owed.ran_on.clone(), CUT_OFF));
            }
            if !self.chats.is_open(worker) {
                return None;
            }
        }
        let Some(messages) = self.chats.tail(worker) else {
            let ran_on = owed.ran_on.clone();
            return Some(told(WorkerOutcome::Closed, ran_on, CLOSED_EARLY));
        };
        let is_settled = matches!(
            self.settled_state(worker),
            Some(TerminalState::Running(AgentState::Idle | AgentState::Done))
        );
        if !is_settled {
            return None;
        }
        let ran_on = self.ran_on(worker);
        if self.chats.was_stopped(worker) {
            return Some(told(WorkerOutcome::Stopped, ran_on, STOPPED));
        }
        if let Some(error) = messages.last().and_then(|message| message.error.as_deref()) {
            return Some(told(WorkerOutcome::Failed, ran_on, error));
        }
        if let Some(reply) = final_reply(messages) {
            return Some(told(WorkerOutcome::Finished, ran_on, &reply));
        }
        let problem = self.chats.shown(worker).and_then(|chat| chat.problem);
        Some(match problem {
            Some(problem) => told(WorkerOutcome::Failed, ran_on, &problem),
            None => told(WorkerOutcome::Finished, ran_on, ""),
        })
    }

    pub(in crate::runtime) fn report_workers(&mut self) {
        let mut notices: Vec<(AgentRef, Vec<WorkerReport>)> = Vec::new();
        let mut settled = Vec::new();
        for owed in self.workers.owed() {
            let lead = owed.to.clone();
            if !self.chats.is_open(&lead) {
                if self.lead_may_return(owed) {
                    continue;
                }
                settled.push(owed.worker.clone());
                continue;
            }
            if !self.chats.is_idle(&lead) {
                continue;
            }
            let Some(report) = self.report(owed) else {
                continue;
            };
            settled.push(owed.worker.clone());
            match notices.iter_mut().find(|(to, _)| *to == lead) {
                Some((_, reports)) => reports.push(report),
                None => notices.push((lead, vec![report])),
            }
        }
        for worker in settled {
            self.report_collected(&worker);
        }
        for (lead, reports) in notices {
            tracing::info!(
                lead = lead.terminal.as_u64(),
                workers = reports.len(),
                "a chat is told its subagents ended"
            );
            let prompt = Prompt::from(WorkerReport::notice(&reports));
            self.with_chat_work(|chats, work| chats.send_prompt(&lead, prompt, work));
        }
    }
}

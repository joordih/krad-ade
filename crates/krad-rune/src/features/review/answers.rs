use super::{Action, Model};
use krad_domain::review::{JobId, MergeRequestIid};
use krad_protocol::{
    Fetched, FixOutcome, ListedRequests, RequestDetailRead, RequestRef, ReviewAnswer,
    ReviewConnection, ReviewWrite, RowFacts,
};

impl Model {
    pub(crate) fn apply_answer(&mut self, answer: ReviewAnswer) {
        if !matches!(
            answer,
            ReviewAnswer::Facts { .. } | ReviewAnswer::Fixed { .. }
        ) {
            self.confirmation = None;
        }
        match answer {
            ReviewAnswer::Probed { host } => {
                self.host = host;
                self.busy = None;
            }
            ReviewAnswer::Connected { connection } => self.apply_connected(connection),
            ReviewAnswer::Listed { listed } => self.apply_listed(listed),
            ReviewAnswer::Facts { iid, facts } => {
                if let Fetched::Ready(row_facts) = facts {
                    self.facts.insert(iid, row_facts);
                }
            }
            ReviewAnswer::Detail { detail } => self.apply_detail(detail),
            ReviewAnswer::Written { failure } => self.apply_written(failure),
            ReviewAnswer::Fixed { job, fix } => self.apply_fixed(job, fix),
            ReviewAnswer::Issues { .. } | ReviewAnswer::Unknown => {}
        }
    }

    fn apply_connected(&mut self, connection: ReviewConnection) {
        self.busy = None;
        match &connection {
            ReviewConnection::Ready { host, .. } => {
                self.host = Some(*host);
                self.error = None;
                self.notice = None;
                self.push(Action::RefreshList);
            }
            ReviewConnection::Failed { message } => {
                self.error = Some(message.clone());
            }
            ReviewConnection::SignedOut { .. } => {
                self.error = None;
            }
        }
        self.connection = Some(connection);
    }

    fn apply_listed(&mut self, listed: Fetched<ListedRequests>) {
        self.busy = None;
        match listed {
            Fetched::Ready(ListedRequests { project, requests }) => {
                let project_changed = self.project.as_ref().is_some_and(|old| old != &project);
                if project_changed {
                    self.draft = super::drafts::Draft::default();
                    self.drafts.clear();
                    self.expanded_threads.clear();
                    self.facts.clear();
                    self.selected_iid = None;
                }
                self.project = Some(project.clone());
                self.error = None;
                let kept = self
                    .selected_iid
                    .filter(|iid| requests.iter().any(|mr| mr.iid == *iid));
                let next = kept.or_else(|| requests.first().map(|mr| mr.iid));
                let changed = project_changed || next != self.selected_iid;
                self.switch_request(next);
                if changed {
                    self.detail = None;
                    self.selected_file = 0;
                    self.resolved_local.clear();
                    self.approved_local = None;
                }
                if let Some(iid) = next {
                    self.detail = None;
                    self.push(Action::LoadDetail(RequestRef {
                        project: project.clone(),
                        iid,
                    }));
                }
                let iids: Vec<MergeRequestIid> = requests
                    .iter()
                    .map(|mr| mr.iid)
                    .filter(|iid| !self.facts.contains_key(iid))
                    .collect();
                if !iids.is_empty() {
                    self.push(Action::Facts { project, iids });
                }
                self.requests = requests;
            }
            Fetched::Failed(message) => {
                self.error = Some(message);
            }
        }
    }

    fn apply_detail(&mut self, detail: Box<RequestDetailRead>) {
        if let Fetched::Ready(ref fresh) = detail.request {
            if let Some(slot) = self.requests.iter_mut().find(|mr| mr.iid == fresh.iid) {
                *slot = fresh.clone();
            }
        }
        if let Fetched::Ready(ref approvals) = detail.approvals {
            self.facts
                .entry(detail.iid)
                .and_modify(|facts| facts.approvals = approvals.clone())
                .or_insert_with(|| RowFacts {
                    pipeline: None,
                    approvals: approvals.clone(),
                });
        }
        if self.selected_iid.is_some_and(|iid| iid != detail.iid) {
            return;
        }
        self.busy = None;
        if let Fetched::Failed(ref message) = detail.request {
            self.error = Some(message.clone());
        }
        if matches!(detail.approvals, Fetched::Ready(_)) {
            self.approved_local = None;
        }
        if let Fetched::Ready(ref changes) = detail.changes {
            if self.selected_file >= changes.len() {
                self.selected_file = 0;
            }
        }
        self.resolved_local.clear();
        self.switch_request(Some(detail.iid));
        self.detail = Some(detail);
    }

    fn apply_written(&mut self, failure: Option<String>) {
        let Some((request, write)) = self.writing.take() else {
            return;
        };
        if self.project.as_ref() != Some(&request.project) {
            return;
        }
        let current = self.is_current(&request);
        if current {
            self.busy = None;
        }
        if let Some(message) = failure {
            if current {
                self.error = Some(message);
                self.undo_write(Some(&write));
            } else {
                self.error = Some(format!("#{} · {message}", request.iid));
            }
            return;
        }
        self.confirm_draft(&request, &write);
        if current {
            self.error = None;
            if matches!(write, ReviewWrite::Approve | ReviewWrite::Revoke) {
                self.approved_local = Some(matches!(write, ReviewWrite::Approve));
                self.busy = Some("Refreshing approvals…".into());
            }
        }
        if matches!(write, ReviewWrite::Merge { .. }) {
            if current {
                self.detail = None;
                self.notice = Some("Merged.".to_owned());
            }
            self.push(Action::RefreshList);
        } else if current {
            self.push(Action::LoadDetail(request));
        }
    }

    pub(super) fn undo_write(&mut self, write: Option<&ReviewWrite>) {
        match write {
            Some(ReviewWrite::Approve | ReviewWrite::Revoke) => self.approved_local = None,
            Some(ReviewWrite::Resolve { discussion }) => {
                self.resolved_local.remove(&discussion.0);
            }
            Some(_) => {}
            None => {
                self.approved_local = None;
                self.resolved_local.clear();
            }
        }
    }

    fn apply_fixed(&mut self, job: JobId, fix: FixOutcome) {
        let Some((request, expected)) = &self.fixing else {
            return;
        };
        if *expected != job {
            return;
        }
        let current = self.is_current(request);
        self.fixing = None;
        if !current {
            return;
        }
        self.busy = None;
        match fix {
            FixOutcome::Sent { branch } => {
                self.error = None;
                self.notice = Some(format!("Sent job #{job} failure to chat on {branch}."));
            }
            FixOutcome::Started { branch } => {
                self.error = None;
                self.notice = Some(format!("Started agent fix for job #{job} on {branch}."));
            }
            FixOutcome::InFork { fork } => {
                self.error = Some(fork.map_or_else(
                    || "Cannot fix a fork branch locally.".to_owned(),
                    |path| format!("Branch lives in fork {path}."),
                ));
            }
            FixOutcome::NoRepository => {
                self.error = Some("No local repository is attached to this project.".to_owned());
            }
            FixOutcome::NoBranch { branch } => {
                self.error = Some(format!(
                    "Fetch {branch} first. No local or remote branch was found."
                ));
            }
            FixOutcome::NoChat => {
                self.error = Some("No agent chat is available to fix this job.".to_owned());
            }
            FixOutcome::Failed { message } => {
                self.error = Some(message);
            }
            FixOutcome::Unknown => {
                self.error = Some("The runtime returned an unknown CI fix result.".into());
            }
        }
    }
}

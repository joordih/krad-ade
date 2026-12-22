use super::drafts::Draft;
use super::{format::host_label, operation::Target};
use krad_domain::{
    review::{CiStatus, Discussion, JobId, MergeRequest, MergeRequestIid, ProjectPath},
    CodeHost,
};
use krad_protocol::{
    Fetched, RequestDetailRead, RequestRef, ReviewConnection, ReviewWrite, RowFacts, SignInWith,
};
use std::collections::{HashMap, HashSet, VecDeque};

#[derive(Default, Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Tab {
    #[default]
    Overview,
    Changes,
    Pipeline,
    Commits,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) enum Action {
    Probe,
    Connect,
    RefreshList,
    Facts {
        project: ProjectPath,
        iids: Vec<MergeRequestIid>,
    },
    LoadDetail(RequestRef),
    Write {
        request: RequestRef,
        write: ReviewWrite,
    },
    FixJob {
        request: RequestRef,
        job: JobId,
    },
    SignIn(SignInWith),
}

pub(crate) struct Model {
    pub(super) show_requests: bool,
    pub(super) file_size: crate::ui::split::Size,
    pub(super) list_size: crate::ui::split::Size,
    pub(super) offline: bool,
    pub(crate) host: Option<CodeHost>,
    pub(crate) connection: Option<ReviewConnection>,
    pub(crate) project: Option<ProjectPath>,
    pub(crate) requests: Vec<MergeRequest>,
    pub(crate) facts: HashMap<MergeRequestIid, RowFacts>,
    pub(crate) selected_iid: Option<MergeRequestIid>,
    pub(crate) detail: Option<Box<RequestDetailRead>>,
    pub(crate) tab: Tab,
    pub(crate) selected_file: usize,
    pub(super) expanded_threads: HashSet<String>,
    pub(crate) resolved_local: HashSet<String>,
    pub(super) confirmation: Option<super::merge::Confirmation>,
    pub(crate) approved_local: Option<bool>,
    pub(crate) busy: Option<String>,
    pub(crate) error: Option<String>,
    pub(super) pending: VecDeque<Action>,
    pub(super) fixing: Option<(RequestRef, JobId)>,
    pub(super) writing: Option<(RequestRef, ReviewWrite)>,
    pub(super) target: Option<Target>,
    pub(super) draft: Draft,
    pub(super) drafts: HashMap<MergeRequestIid, Draft>,
    pub(super) local_selected: usize,
    pub(super) local_folded: HashSet<usize>,
    pub(super) notice: Option<String>,
}

impl Default for Model {
    fn default() -> Self {
        Self {
            show_requests: false,
            file_size: crate::ui::split::Size::default(),
            list_size: crate::ui::split::Size::default(),
            offline: false,
            host: None,
            connection: None,
            project: None,
            requests: Vec::new(),
            facts: HashMap::new(),
            selected_iid: None,
            detail: None,
            tab: Tab::Overview,
            selected_file: 0,
            expanded_threads: HashSet::new(),
            resolved_local: HashSet::new(),
            confirmation: None,
            approved_local: None,
            busy: None,
            error: None,
            pending: VecDeque::new(),
            fixing: None,
            writing: None,
            target: None,
            draft: Draft::default(),
            drafts: HashMap::new(),
            local_selected: 0,
            local_folded: HashSet::new(),
            notice: None,
        }
    }
}

fn action_status(action: &Action) -> String {
    match action {
        Action::Probe => "Looking for the code host…".to_owned(),
        Action::Connect => "Connecting code host…".to_owned(),
        Action::RefreshList => "Refreshing merge requests…".to_owned(),
        Action::Facts { project, .. } => format!("Reading CI and approvals in {project}…"),
        Action::LoadDetail(request) => {
            format!("Loading #{} in {}…", request.iid, request.project)
        }
        Action::Write { request, write } => {
            let verb = match write {
                ReviewWrite::Approve => "Approving",
                ReviewWrite::Revoke => "Revoking approval on",
                ReviewWrite::Merge { .. } => "Merging",
                ReviewWrite::Comment { .. } => "Commenting on",
                ReviewWrite::Reply { .. } => "Replying on",
                ReviewWrite::Resolve { .. } => "Resolving thread on",
                ReviewWrite::Unknown => "Updating",
            };
            format!("{verb} #{} ({})…", request.iid, request.project)
        }
        Action::FixJob { request, job } => {
            format!(
                "Starting agent fix for job #{job} on #{} ({})…",
                request.iid, request.project
            )
        }
        Action::SignIn(with) => format!("Signing in to {}…", host_label(Some(with.host()))),
    }
}

impl Model {
    pub(crate) fn take_action(&mut self) -> Option<Action> {
        let action = self.pending.pop_front()?;
        if let Action::FixJob { request, job } = &action {
            self.fixing = Some((request.clone(), *job));
        }
        if let Action::Write { request, write } = &action {
            self.writing = Some((request.clone(), write.clone()));
        }
        Some(action)
    }

    pub(super) fn push(&mut self, action: Action) {
        if !self.offline && !self.pending.contains(&action) {
            self.pending.push_back(action);
        }
    }

    pub(super) fn queue(&mut self, action: Action) {
        if self.offline {
            return;
        }
        self.error = None;
        self.notice = None;
        self.busy = Some(action_status(&action));
        self.push(action);
    }

    pub(super) fn select_local(&mut self, index: usize) {
        self.show_requests = false;
        self.local_selected = index;
        self.selected_file = 0;
        self.local_folded.clear();
    }

    pub(super) fn select_remote(&mut self, iid: MergeRequestIid) {
        self.show_requests = false;
        if self.selected_iid == Some(iid) {
            return;
        }
        self.confirmation = None;
        self.switch_request(Some(iid));
        self.selected_file = 0;
        self.resolved_local.clear();
        self.approved_local = None;
        self.notice = None;
        self.error = None;
        let matches_loaded = self.detail.as_ref().is_some_and(|d| d.iid == iid);
        if !matches_loaded {
            self.detail = None;
            if let Some(request) = self.request_ref_for(iid) {
                self.queue(Action::LoadDetail(request));
            }
        }
    }

    pub(super) fn request_ref_for(&self, iid: MergeRequestIid) -> Option<RequestRef> {
        Some(RequestRef {
            project: self.project.clone()?,
            iid,
        })
    }

    pub(super) fn active_detail(&self) -> Option<&RequestDetailRead> {
        let iid = self.selected_iid?;
        self.detail.as_deref().filter(|detail| detail.iid == iid)
    }

    pub(super) fn pipeline_status(&self, mr: &MergeRequest) -> Option<CiStatus> {
        self.facts
            .get(&mr.iid)
            .and_then(|facts| facts.pipeline)
            .or_else(|| mr.head_pipeline.as_ref().map(|pipe| pipe.status))
            .or_else(|| {
                self.active_detail()
                    .and_then(|detail| match &detail.pipelines {
                        Fetched::Ready(pipes) => pipes.first().map(|pipe| pipe.status),
                        Fetched::Failed(_) => None,
                    })
            })
    }

    pub(super) fn approval_counts(&self, iid: MergeRequestIid) -> (u32, u32) {
        let server = self
            .active_detail()
            .and_then(|d| match &d.approvals {
                Fetched::Ready(approvals) => Some(approvals),
                Fetched::Failed(_) => None,
            })
            .or_else(|| self.facts.get(&iid).map(|f| &f.approvals));
        let Some(approvals) = server else {
            return (u32::from(self.approved_local.unwrap_or(false)), 0);
        };
        let base_count = u32::try_from(approvals.approved_by.len())
            .unwrap_or(u32::MAX)
            .max(u32::from(approvals.approved));
        let mine = self.my_approval(approvals);
        let count = match self.approved_local {
            Some(true) if !mine => base_count.saturating_add(1),
            Some(false) if mine => base_count.saturating_sub(1),
            _ => base_count,
        };
        (count, approvals.approvals_required)
    }

    pub(super) fn is_discussion_shut(&self, discussion: &Discussion) -> bool {
        discussion.is_resolved() || self.resolved_local.contains(&discussion.id.0)
    }

    pub(super) fn open_thread_count(&self) -> usize {
        let Some(Fetched::Ready(discussions)) = self.active_detail().map(|d| &d.discussions) else {
            return 0;
        };
        discussions
            .iter()
            .filter(|discussion| {
                discussion.notes.iter().any(|note| !note.system)
                    && !self.is_discussion_shut(discussion)
            })
            .count()
    }

    pub(super) fn selected_remote(&self) -> Option<(usize, &MergeRequest)> {
        let index = self
            .selected_iid
            .and_then(|iid| self.requests.iter().position(|mr| mr.iid == iid))
            .unwrap_or(0);
        let listed = self.requests.get(index)?;
        let fresh = self
            .detail
            .as_deref()
            .filter(|detail| detail.iid == listed.iid)
            .and_then(|detail| match &detail.request {
                Fetched::Ready(mr) => Some(mr),
                Fetched::Failed(_) => None,
            });
        Some((index, fresh.unwrap_or(listed)))
    }
}

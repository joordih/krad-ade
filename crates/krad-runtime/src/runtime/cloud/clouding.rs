use krad_domain::{AgentPreset, CloudRunnerId, EnvironmentName, GroupId, SessionEdit, SessionId};
use krad_host::HostLink;
use krad_protocol::{
    CloudCommand, CloudDraftId, CloudNews, CloudOpened, CloudReach, ErrorCode, EventKind,
    FirstChat, PatchAnswer, Reply, SentPrompt,
};
use krad_repo::{
    resolved_remote_url, unpushed_commits, working_patch_with_untracked, ORIGIN_REMOTE,
};

use crate::cloud::{
    carried_chats, carry_chats, cloud_chat_harness, cloud_session_name, draft_nonce, first_start,
    fresh_start, holds_cloud_work, offered_patch, prepare_workspace, reached_limit, session_slug,
    upstream_branch, upstream_remote, with_sent_prompt, CarriedChat, CarrySource, CloudDone,
    CloudDraft, Commits, DraftFacts, MovedChat, PreparedWorkspace, WorkspaceError,
    WorkspaceRequest,
};
use crate::jobs::JobDone;
use crate::runtime::workers::working::agent;
use crate::runtime::{refused, Runtime, UNSUPPORTED_COMMAND};
use krad_protocol::CloudChatStart;

const NOT_STARTED: &str = "could not start";

impl From<CloudDone> for JobDone {
    fn from(done: CloudDone) -> Self {
        Self::Cloud(Box::new(done))
    }
}

impl Runtime {
    pub(in crate::runtime) fn execute_cloud(
        &mut self,
        request: krad_protocol::RequestId,
        command: CloudCommand,
    ) -> Reply {
        match command {
            CloudCommand::Create {
                environment,
                group,
                runner,
                reach,
                first,
            } => self.new_cloud_session(request, (environment, group, runner), reach, first),
            CloudCommand::Send {
                environment,
                session,
                runner,
                prompt,
            } => self.send_to_cloud(Some(request), (environment, session), runner, prompt, None),
            CloudCommand::Host { session } => return self.host_cloud_session(*session),
            CloudCommand::AnswerPatch { draft, answer } => self.answer_patch(draft, answer),
            CloudCommand::Push {
                environment,
                session,
            } => self.push_cloud_branch(&environment, session),
            CloudCommand::OpenRequest {
                environment,
                session,
            } => self.open_cloud_request(&environment, session),
            CloudCommand::BringHome {
                environment,
                session,
            } => self.bring_cloud_home(request, &environment, session),
            CloudCommand::Unknown => return refused(ErrorCode::Unsupported, UNSUPPORTED_COMMAND),
        }
        Reply::Accepted
    }

    pub(super) fn cloud_news(&mut self, news: CloudNews) {
        self.tell_failed_move(&news);
        self.outbox.push(EventKind::CloudNews(news));
    }

    pub(in crate::runtime) fn run_cloud_job(
        &mut self,
        work: impl FnOnce() -> CloudDone + Send + 'static,
    ) {
        if let Err(error) = self.jobs.run(move || work().into()) {
            tracing::warn!(%error, "a cloud session job could not start");
            let error = format!("{NOT_STARTED}: {error}");
            self.cloud_news(CloudNews::ResultFailed { error });
        }
    }

    fn running_cloud_sessions(&self) -> usize {
        self.environments
            .iter()
            .flat_map(|data| {
                data.sessions
                    .iter()
                    .filter(|session| holds_cloud_work(session, &data.nodes))
            })
            .count()
    }

    fn new_cloud_session(
        &mut self,
        client: krad_protocol::RequestId,
        place: (EnvironmentName, GroupId, CloudRunnerId),
        reach: CloudReach,
        first: Option<FirstChat>,
    ) {
        let candidates = AgentPreset::chat_harnesses(&self.settings.current.acp.all_agents());
        let starts = first
            .map(|first| first_start(first, &candidates))
            .into_iter()
            .collect();
        self.create_cloud_session(Some(client), place, reach, None, (Vec::new(), starts));
    }

    pub(super) fn send_to_cloud(
        &mut self,
        client: Option<krad_protocol::RequestId>,
        (environment, session): (EnvironmentName, SessionId),
        runner: CloudRunnerId,
        prompt: Option<SentPrompt>,
        patch: Option<PatchAnswer>,
    ) {
        let Some(data) = self.environments.data(&environment) else {
            return self.cloud_news(CloudNews::NoSession);
        };
        let Some(found) = data.session(session) else {
            return self.cloud_news(CloudNews::NoSession);
        };
        if found.cloud.is_some() {
            return self.cloud_news(CloudNews::AlreadyCloud);
        }
        let Some(group) = found.group else {
            return self.cloud_news(CloudNews::NoGroup);
        };
        let chats = &self.chats;
        let messages = |terminal| chats.messages(&agent(&environment, terminal));
        let source = CarrySource {
            data,
            link: self.hosts.link(&data.host),
            acp: &self.settings.current.acp,
            messages: &messages,
        };
        let mut carried = carried_chats(&source, session);
        if let Some(sent) = prompt {
            with_sent_prompt(&mut carried, sent);
        }
        tracing::info!(%runner, chats = carried.len(), "moving a session to the cloud");
        let reach = CloudReach::ProcessWire;
        let chats = (carried, Vec::new());
        self.create_cloud_session(
            client,
            (environment, group, runner),
            reach,
            Some((session, patch)),
            chats,
        );
    }

    #[tracing::instrument(skip_all, fields(%runner))]
    fn create_cloud_session(
        &mut self,
        client: Option<krad_protocol::RequestId>,
        (environment, group, runner): (EnvironmentName, GroupId, CloudRunnerId),
        reach: CloudReach,
        moving: Option<(SessionId, Option<PatchAnswer>)>,
        (carried, starts): (Vec<CarriedChat>, Vec<CloudChatStart>),
    ) {
        let max = self.settings.current.cloud.max_sessions;
        if reached_limit(self.running_cloud_sessions(), max) {
            return self.cloud_news(CloudNews::AtLimit);
        }
        let Some(data) = self.environments.data(&environment) else {
            return;
        };
        let Some(found) = data.group(group) else {
            return;
        };
        let upstream = self
            .git
            .at(&data.host, &found.root)
            .and_then(|git| git.status.upstream.clone());
        let link = self.hosts.link(&data.host);
        let remote = upstream_remote(upstream.as_deref())
            .unwrap_or(ORIGIN_REMOTE)
            .to_owned();
        let root = found.root.clone();
        let name = moving
            .and_then(|(session, _)| data.session(session))
            .map(|session| session.name.clone());
        let facts = Box::new(DraftFacts {
            client,
            environment,
            group,
            runner,
            group_name: found.name.clone(),
            name,
            upstream,
            carried,
            starts,
            reach,
            moving: moving.map(|(session, _)| session),
            patch: moving.and_then(|(_, patch)| patch),
        });
        self.run_cloud_job(move || {
            let home = std::env::home_dir();
            let url = resolved_remote_url(&link, &root, &remote, home.as_deref());
            let diff = working_patch_with_untracked(&link, &root).unwrap_or_else(|error| {
                tracing::debug!(%error, "no uncommitted changes to offer");
                String::new()
            });
            let commits = unpushed_commits(&link, &root, &remote);
            CloudDone::RemoteRead {
                facts,
                url,
                diff,
                commits,
            }
        });
    }

    pub(in crate::runtime) fn cloud_done(&mut self, done: CloudDone) {
        match done {
            CloudDone::RemoteRead {
                facts,
                url,
                diff,
                commits,
            } => self.remote_read(*facts, url, diff, commits),
            CloudDone::Prepared { draft, prepared } => self.cloud_prepared(*draft, prepared),
            CloudDone::WorkerWorktree {
                environment,
                group,
                pending,
                made,
            } => self.cloud_worktree_made(&environment, group, *pending, made),
            CloudDone::HandedOver {
                runner,
                slug,
                handed,
            } => self.cloud_handed_over((runner, slug), handed),
            results => self.cloud_result(results),
        }
    }

    fn remote_read(
        &mut self,
        facts: DraftFacts,
        url: Result<Option<String>, krad_repo::RepoError>,
        diff: String,
        commits: Result<Option<Vec<u8>>, krad_repo::RepoError>,
    ) {
        let remote_url = match url {
            Ok(Some(url)) => url,
            Ok(None) => return self.cloud_news(CloudNews::NoRemote),
            Err(error) => {
                let error = error.to_string();
                return self.cloud_news(CloudNews::RemoteUnread { error });
            }
        };
        let commits = match commits {
            Ok(commits) => commits.map(Commits),
            Err(error) => {
                let error = error.to_string();
                return self.cloud_news(CloudNews::NotPrepared { error });
            }
        };
        let ordinal = self
            .environments
            .data(&facts.environment)
            .map_or(0, |data| {
                data.sessions_of(Some(facts.group))
                    .filter(|session| session.cloud.is_some())
                    .count()
            })
            + 1;
        let mut draft = CloudDraft {
            client: facts.client,
            name: facts
                .name
                .unwrap_or_else(|| cloud_session_name(&facts.group_name, ordinal)),
            request: WorkspaceRequest {
                runner: facts.runner,
                remote_url,
                upstream_branch: upstream_branch(facts.upstream.as_deref()).map(str::to_owned),
                session_slug: session_slug(&facts.group_name, &draft_nonce()),
                patch: None,
                commits,
            },
            environment: facts.environment,
            group: facts.group,
            carried: facts.carried,
            starts: facts.starts,
            reach: facts.reach,
            origin: None,
            moving: facts.moving,
        };
        match (offered_patch(diff), facts.patch) {
            (Some(patch), Some(PatchAnswer::Bring)) => {
                draft.request.patch = Some(patch);
                self.queue_cloud_session(draft);
            }
            (Some(patch), None) => {
                let draft = self.cloud.ask(draft, patch);
                self.outbox.push(EventKind::CloudPatchOffered { draft });
            }
            _ => self.queue_cloud_session(draft),
        }
    }

    fn answer_patch(&mut self, draft: CloudDraftId, answer: PatchAnswer) {
        let Some((mut draft, patch)) = self.cloud.answered(draft) else {
            return;
        };
        match answer {
            PatchAnswer::Cancel => return,
            PatchAnswer::Bring => draft.request.patch = Some(patch),
            PatchAnswer::Leave => {}
        }
        self.queue_cloud_session(draft);
    }

    pub(super) fn queue_cloud_session(&mut self, draft: CloudDraft) {
        let runner = draft.request.runner;
        self.cloud_news(CloudNews::Preparing { runner });
        self.cloud.wait(draft);
        if self.runners.directory.get(runner).is_some() {
            self.start_waiting_cloud_sessions(runner);
        } else {
            self.ensure_cloud_runner(runner);
        }
    }

    fn ensure_cloud_runner(&mut self, runner: CloudRunnerId) {
        if let Reply::Refused { message, .. } = self.ensure_runner(runner) {
            self.fail_waiting_cloud_sessions(runner, &message);
        }
    }

    pub(super) fn start_waiting_cloud_sessions(&mut self, runner: CloudRunnerId) {
        let Some(ready) = self.runners.directory.get(runner) else {
            return;
        };
        for draft in self.cloud.take_waiting(runner) {
            if draft.reach == CloudReach::Runtime {
                self.hand_over_cloud_session(&ready, draft);
                continue;
            }
            self.prepare_on_the_wire(&ready.link, draft);
        }
    }

    fn prepare_on_the_wire(&mut self, link: &HostLink, mut draft: CloudDraft) {
        let link = link.clone();
        let request = draft.request.clone();
        let carried = std::mem::take(&mut draft.carried);
        let draft = Box::new(draft);
        self.run_cloud_job(move || {
            let prepared = prepare_workspace(&link, &request).map(|prepared| {
                let moved = carry_chats(&link, &prepared.placement.worktree, carried);
                (prepared, moved)
            });
            CloudDone::Prepared { draft, prepared }
        });
    }

    pub(super) fn fail_waiting_cloud_sessions(&mut self, runner: CloudRunnerId, reason: &str) {
        if self.cloud.take_waiting(runner).is_empty() {
            return;
        }
        let reason = reason.to_owned();
        self.cloud_news(CloudNews::RunnerFailed { runner, reason });
    }

    fn cloud_prepared(
        &mut self,
        draft: CloudDraft,
        prepared: Result<(PreparedWorkspace, Vec<MovedChat>), WorkspaceError>,
    ) {
        let (mut prepared, moved) = match prepared {
            Ok(prepared) => prepared,
            Err(error) => {
                tracing::warn!(%error, "the cloud session's workspace could not be prepared");
                return self.cloud_not_prepared(&draft, error.to_string());
            }
        };
        prepared.placement.origin = draft.origin;
        if let Some(problem) = prepared.patch_problem {
            self.cloud_news(CloudNews::PatchProblem { problem });
        }
        if let Some(session) = draft.moving {
            let environment = draft.environment;
            return self.cloud_moved(
                draft.client,
                (environment, session),
                prepared.placement,
                moved,
            );
        }
        let CloudDraft {
            client,
            environment,
            group,
            name,
            starts: ready_starts,
            ..
        } = draft;
        let mut starts: Vec<CloudChatStart> = moved.into_iter().map(|moved| moved.start).collect();
        starts.extend(ready_starts);
        let Some(session) = self
            .environments
            .data(&environment)
            .filter(|data| data.group(group).is_some())
            .map(krad_domain::EnvironmentData::next_session_id)
        else {
            return;
        };
        let runner = prepared.placement.runner;
        let cloud = Some(prepared.placement);
        for edit in [
            SessionEdit::Open {
                session,
                group: Some(group),
                name,
                shown: true,
            },
            SessionEdit::SetCloud { session, cloud },
        ] {
            let answer = if matches!(edit, SessionEdit::SetCloud { .. }) {
                client
            } else {
                None
            };
            self.environments
                .edit(environment.clone(), &edit.into(), answer, &mut self.outbox);
        }
        tracing::info!(%runner, session = session.as_u64(), "cloud session opened");
        let starts = if starts.is_empty() {
            vec![fresh_start(self.default_cloud_harness(), None)]
        } else {
            starts
        };
        self.open_carried_chats((&environment, session, group), &starts);
        self.outbox.push(EventKind::CloudSessionOpened(CloudOpened {
            environment,
            session,
            group,
            starts,
        }));
    }

    pub(super) fn default_cloud_harness(&self) -> AgentPreset {
        let settings = &self.settings.current;
        let candidates = AgentPreset::chat_harnesses(&settings.acp.all_agents());
        cloud_chat_harness(settings.default_harness, &candidates)
    }
}

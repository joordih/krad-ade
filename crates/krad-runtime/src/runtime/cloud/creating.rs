use krad_domain::{AgentPreset, CloudRunnerId, EnvironmentName, GroupId, SessionId};
use krad_protocol::{CloudChatStart, CloudNews, CloudReach, FirstChat, PatchAnswer};
use krad_repo::{
    resolved_remote_url, unpushed_commits, working_patch_with_untracked, ORIGIN_REMOTE,
};

use crate::cloud::{
    first_start, reached_limit, upstream_remote, CarriedChat, CloudDone, CloudDraft, DraftFacts,
};
use crate::runtime::Runtime;

impl Runtime {
    pub(super) fn new_cloud_session(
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

    #[tracing::instrument(skip_all, fields(%runner))]
    pub(super) fn create_cloud_session(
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

    pub(super) fn fail_waiting_cloud_sessions(&mut self, runner: CloudRunnerId, reason: &str) {
        if self.cloud.take_waiting(runner).is_empty() {
            return;
        }
        let reason = reason.to_owned();
        self.cloud_news(CloudNews::RunnerFailed { runner, reason });
    }
}
